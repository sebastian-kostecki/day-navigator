//! The `open_issue_note` command: resolve the issue by its reference, find or
//! create its note, open it in Obsidian. The only file in `issue_notes` that
//! imports `tauri`.
//!
//! The UI sends only the reference. The iid and the project come from the
//! reference itself; the title, labels, milestone and web URL come from the kept
//! GitLab list, then from the closed section. An issue the lists do not know comes
//! from the "To do" store: its note is opened if it exists, never created, unless
//! the entry was added by link (change `any-gitlab-issue`); then a missing note is
//! created from the stored title and URL (no labels, no milestone). Settings are
//! read on every click. Failures are logged by variant only.

use serde::Serialize;
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

use super::rules::{NoteFields, StubFields, parse_issue_reference};
use super::{EnsureError, NoteOpener, OpenRefused, ensure_note, open_in_obsidian};
use crate::gitlab::GitlabItem;
use crate::gitlab_refresh::GitlabRefreshState;
use crate::settings::{IssueNotesInvalid, IssueNotesSettings, load_issue_notes};
use crate::settings_file::settings_path;
use crate::store::StoreHandle;
use crate::todo::TodoIssueNote;
use crate::{BackgroundFailed, blocking, todo};

/// Why a note could not be opened. No variant carries a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "detail")]
pub enum IssueNoteError {
    #[error("issue notes are not configured")]
    NotConfigured,
    #[error("the issueNotes block is invalid")]
    InvalidSettings,
    #[error("the notes folder does not exist")]
    FolderMissing,
    #[error("the GitLab list is not loaded yet")]
    ListUnavailable,
    #[error("the issue is not on the current GitLab list")]
    NotInList,
    #[error("the pattern gives no usable file name")]
    InvalidName,
    #[error("no single note can be chosen for the issue")]
    AmbiguousNote,
    #[error("the note could not be created")]
    CreateFailed,
    #[error("Obsidian could not be launched")]
    OpenFailed,
}

impl From<BackgroundFailed> for IssueNoteError {
    fn from(_: BackgroundFailed) -> Self {
        IssueNoteError::OpenFailed
    }
}

/// Opens `obsidian://` URIs through the opener plugin. From Rust the plugin
/// does no scope check, so the webview capability stays `https://*` only.
struct TauriOpener(AppHandle);

impl NoteOpener for TauriOpener {
    fn open(&self, uri: &str) -> Result<(), OpenRefused> {
        self.0
            .opener()
            .open_url(uri, None::<&str>)
            .map_err(|_| OpenRefused)
    }
}

/// The error of an issue the lists do not know: not loaded yet, or not on them.
fn unknown_issue(list_known: bool) -> IssueNoteError {
    if list_known {
        IssueNoteError::NotInList
    } else {
        IssueNoteError::ListUnavailable
    }
}

/// The whole flow with its inputs injected. `todo_note` runs only when the
/// GitLab lists do not know the issue.
pub(crate) fn open_note(
    settings: Result<Option<IssueNotesSettings>, IssueNotesInvalid>,
    reference: &str,
    gitlab: &GitlabRefreshState,
    todo_note: impl FnOnce() -> Option<TodoIssueNote>,
    opener: &dyn NoteOpener,
) -> Result<(), IssueNoteError> {
    let settings = settings
        .map_err(|_| IssueNoteError::InvalidSettings)?
        .ok_or(IssueNoteError::NotConfigured)?;
    // A merge request or a malformed reference never reaches the disk.
    let (iid, project) = parse_issue_reference(reference).ok_or(IssueNoteError::NotInList)?;
    let list_known = gitlab.has_kept_list();
    let item: Option<GitlabItem> = gitlab.issue_note_item(reference);
    let from_todo = if item.is_none() {
        Some(todo_note().ok_or_else(|| unknown_issue(list_known))?)
    } else {
        None
    };
    let title = item
        .as_ref()
        .map(|i| i.title.as_str())
        .or(from_todo.as_ref().map(|n| n.title.as_str()))
        .ok_or_else(|| unknown_issue(list_known))?;
    let fields = NoteFields {
        iid,
        project: &project,
        title,
    };
    let stub = match (&item, &from_todo) {
        (Some(item), _) => Some(StubFields {
            title: &item.title,
            web_url: item.web_url.as_deref(),
            labels: item.label_names().collect(),
            milestone: item.milestone.as_deref(),
        }),
        // Added by link: the lists never know it, so the stored title and URL
        // make the stub. Any other "To do" entry only opens an existing note.
        (None, Some(note)) if note.linked => Some(StubFields {
            title: &note.title,
            web_url: note.web_url.as_deref(),
            labels: vec![],
            milestone: None,
        }),
        _ => None,
    };
    // Other projects' issues with this iid: their notes must not be taken.
    let sharing: Vec<(String, GitlabItem)> = gitlab
        .issues_sharing_iid(reference, iid)
        .into_iter()
        .filter_map(|i| parse_issue_reference(&i.reference).map(|(_, project)| (project, i)))
        .collect();
    let others: Vec<NoteFields<'_>> = sharing
        .iter()
        .map(|(project, other)| NoteFields {
            iid,
            project,
            title: &other.title,
        })
        .collect();
    let (path, _created) =
        ensure_note(&settings, fields, &others, stub.as_ref()).map_err(|e| match e {
            EnsureError::FolderMissing => IssueNoteError::FolderMissing,
            EnsureError::InvalidName => IssueNoteError::InvalidName,
            EnsureError::NoteMissing => unknown_issue(list_known),
            EnsureError::AmbiguousNote => IssueNoteError::AmbiguousNote,
            EnsureError::CreateFailed => IssueNoteError::CreateFailed,
        })?;
    open_in_obsidian(&path, opener).map_err(|_| IssueNoteError::OpenFailed)
}

/// Opens the note of a GitLab issue in Obsidian, creating a stub first when the
/// note is missing and the issue is on the current GitLab lists.
#[tauri::command]
pub async fn open_issue_note(app: AppHandle, reference: String) -> Result<(), IssueNoteError> {
    let result = blocking(move || {
        let settings = match settings_path(&app) {
            Some(path) => load_issue_notes(&path),
            None => Ok(None),
        };
        let today = chrono::Local::now().date_naive();
        let todo_note = || {
            let found = app
                .state::<StoreHandle>()
                .with_store(today, |s| todo::gitlab_issue_note(s, &reference));
            match found {
                Ok(note) => note,
                Err(e) => {
                    log::warn!("issue notes: to do lookup failed: {}", e.kind());
                    None
                }
            }
        };
        open_note(
            settings,
            &reference,
            &app.state::<GitlabRefreshState>(),
            todo_note,
            &TauriOpener(app.clone()),
        )
    })
    .await;
    if let Err(e) = &result {
        log::warn!("issue notes: open failed: {e}");
    }
    result
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;
    use std::sync::Mutex;

    use chrono::NaiveDate;

    use super::*;
    use crate::gitlab::{AssignedItems, ClosedItem, ClosedSection, GitlabLabel, ItemKind};
    use crate::store::{Store, schema};

    struct Fake(Mutex<Vec<String>>);

    impl Fake {
        fn new() -> Self {
            Fake(Mutex::new(Vec::new()))
        }
        fn count(&self) -> usize {
            self.0.lock().unwrap().len()
        }
    }

    impl NoteOpener for Fake {
        fn open(&self, uri: &str) -> Result<(), OpenRefused> {
            self.0.lock().unwrap().push(uri.to_string());
            Ok(())
        }
    }

    fn item(iid: u64, kind: ItemKind, reference: &str, title: &str) -> GitlabItem {
        GitlabItem {
            kind,
            id: iid + 1000,
            project_id: 1,
            iid,
            reference: reference.into(),
            title: title.into(),
            web_url: Some(format!(
                "https://gitlab.example.invalid/shop/-/issues/{iid}"
            )),
            updated_at: "2026-11-20T10:00:00+01:00".into(),
            labels: vec![GitlabLabel {
                name: "bug".into(),
                color: None,
                text_color: None,
            }],
            draft: false,
            changed: None,
            milestone: Some("Sprint 4".into()),
            is_new: false,
            hidden_at_ms: None,
            review_requested: false,
        }
    }

    fn issue(iid: u64, title: &str) -> GitlabItem {
        item(iid, ItemKind::Issue, &format!("acme/shop#{iid}"), title)
    }

    fn state_with(issues: Vec<GitlabItem>, merge_requests: Vec<GitlabItem>) -> GitlabRefreshState {
        GitlabRefreshState::seeded(
            Some(AssignedItems {
                merge_requests,
                issues,
                ..AssignedItems::default()
            }),
            None,
        )
    }

    fn configured(dir: &Path) -> Result<Option<IssueNotesSettings>, IssueNotesInvalid> {
        Ok(Some(IssueNotesSettings {
            folder: dir.to_path_buf(),
            file_name: "{iid} {title}".into(),
        }))
    }

    fn day() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 24).unwrap()
    }

    #[test]
    fn an_unknown_reference_is_not_in_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let state = state_with(vec![issue(1, "A")], vec![]);
        let opener = Fake::new();
        let out = open_note(
            configured(tmp.path()),
            "acme/shop#99",
            &state,
            || None,
            &opener,
        );
        assert_eq!(out, Err(IssueNoteError::NotInList));
        assert_eq!(opener.count(), 0);
        assert!(fs::read_dir(tmp.path()).unwrap().next().is_none());
    }

    #[test]
    fn a_merge_request_never_reaches_the_disk() {
        let tmp = tempfile::tempdir().unwrap();
        let mr = item(5, ItemKind::MergeRequest, "acme/shop!5", "M");
        let state = state_with(vec![], vec![mr]);
        let opener = Fake::new();
        let out = open_note(
            configured(tmp.path()),
            "acme/shop!5",
            &state,
            || panic!("no to do lookup for a merge request"),
            &opener,
        );
        assert_eq!(out, Err(IssueNoteError::NotInList));
        assert_eq!(opener.count(), 0);
    }

    #[test]
    fn a_listed_issue_creates_its_note_with_the_stub() {
        let tmp = tempfile::tempdir().unwrap();
        let state = state_with(vec![issue(12, "Fix login: timeout")], vec![]);
        let opener = Fake::new();
        open_note(
            configured(tmp.path()),
            "acme/shop#12",
            &state,
            || panic!("the list knows the issue"),
            &opener,
        )
        .unwrap();
        let note = tmp.path().join("12 Fix login timeout.md");
        let text = fs::read_to_string(&note).unwrap();
        assert!(text.contains("Milestone: \"Sprint 4\"\n"));
        assert!(text.contains("  - \"bug\"\n"));
        assert!(text.contains("# Fix login: timeout\n"));
        assert_eq!(opener.count(), 1);
    }

    #[test]
    fn an_issue_only_in_the_closed_section_creates_its_note() {
        let tmp = tempfile::tempdir().unwrap();
        let closed = ClosedSection {
            days: 7,
            items: vec![ClosedItem {
                item: issue(30, "Old thing"),
                closed_at: "2026-11-22T10:00:00+01:00".into(),
            }],
            filtered_out: 0,
            error: None,
        };
        let state = GitlabRefreshState::seeded(Some(AssignedItems::default()), Some(closed));
        let opener = Fake::new();
        open_note(
            configured(tmp.path()),
            "acme/shop#30",
            &state,
            || None,
            &opener,
        )
        .unwrap();
        assert!(tmp.path().join("30 Old thing.md").is_file());
        assert_eq!(opener.count(), 1);
    }

    #[test]
    fn without_a_kept_list_a_to_do_entry_opens_an_existing_note_only() {
        let tmp = tempfile::tempdir().unwrap();
        let data = tempfile::tempdir().unwrap();
        let mut store = Store::open(&data.path().join("data"), schema::MIGRATIONS, day()).unwrap();
        let entry = issue(40, "From to do");
        let now = day().and_hms_opt(9, 0, 0).unwrap();
        todo::add_gitlab(&mut store, "account-a", &entry, day(), now, Ok(5)).unwrap();
        let found = todo::gitlab_issue_note(&mut store, "acme/shop#40").unwrap();
        assert_eq!(
            found.map(|n| (n.title, n.linked)),
            Some(("From to do".to_string(), false))
        );
        assert_eq!(
            todo::gitlab_issue_note(&mut store, "acme/shop#41").unwrap(),
            None
        );

        let state = GitlabRefreshState::seeded(None, None);
        let title = |store: &mut Store| todo::gitlab_issue_note(store, "acme/shop#40").unwrap();
        let opener = Fake::new();

        // No note yet: nothing is created.
        let out = open_note(
            configured(tmp.path()),
            "acme/shop#40",
            &state,
            || title(&mut store),
            &opener,
        );
        assert_eq!(out, Err(IssueNoteError::ListUnavailable));
        assert_eq!(opener.count(), 0);
        assert!(fs::read_dir(tmp.path()).unwrap().next().is_none());

        // The note exists: it opens, untouched.
        let note = tmp.path().join("40 From to do.md");
        fs::write(&note, "mine").unwrap();
        open_note(
            configured(tmp.path()),
            "acme/shop#40",
            &state,
            || title(&mut store),
            &opener,
        )
        .unwrap();
        assert_eq!(opener.count(), 1);
        assert_eq!(fs::read_to_string(&note).unwrap(), "mine");
    }

    #[test]
    fn a_to_do_entry_off_a_known_list_without_a_note_is_not_in_the_list() {
        let tmp = tempfile::tempdir().unwrap();
        let state = state_with(vec![], vec![]);
        let opener = Fake::new();
        let out = open_note(
            configured(tmp.path()),
            "acme/shop#40",
            &state,
            || Some(todo_note("From to do", false)),
            &opener,
        );
        assert_eq!(out, Err(IssueNoteError::NotInList));
        assert_eq!(opener.count(), 0);
        assert!(fs::read_dir(tmp.path()).unwrap().next().is_none());
    }

    fn todo_note(title: &str, linked: bool) -> TodoIssueNote {
        TodoIssueNote {
            title: title.into(),
            web_url: Some("https://gitlab.example.invalid/acme/shop/-/issues/50".into()),
            linked,
        }
    }

    #[test]
    fn a_linked_entry_off_the_lists_creates_its_note_from_the_stored_fields() {
        let tmp = tempfile::tempdir().unwrap();
        let state = state_with(vec![], vec![]);
        let opener = Fake::new();
        open_note(
            configured(tmp.path()),
            "acme/shop#50",
            &state,
            || Some(todo_note("Linked issue", true)),
            &opener,
        )
        .unwrap();
        let text = fs::read_to_string(tmp.path().join("50 Linked issue.md")).unwrap();
        assert!(text.contains("# Linked issue\n"));
        assert!(text.contains("https://gitlab.example.invalid/acme/shop/-/issues/50"));
        assert!(text.contains("Milestone:\nPriority:\nLabels: []\n"));
        assert_eq!(opener.count(), 1);

        // The note exists now: a second click opens it, untouched.
        fs::write(tmp.path().join("50 Linked issue.md"), "mine").unwrap();
        open_note(
            configured(tmp.path()),
            "acme/shop#50",
            &state,
            || Some(todo_note("Linked issue", true)),
            &opener,
        )
        .unwrap();
        assert_eq!(opener.count(), 2);
        assert_eq!(
            fs::read_to_string(tmp.path().join("50 Linked issue.md")).unwrap(),
            "mine"
        );
    }

    #[test]
    fn a_linked_entry_without_a_kept_list_still_creates_its_note() {
        let tmp = tempfile::tempdir().unwrap();
        let state = GitlabRefreshState::seeded(None, None);
        let opener = Fake::new();
        open_note(
            configured(tmp.path()),
            "acme/shop#50",
            &state,
            || Some(todo_note("Linked issue", true)),
            &opener,
        )
        .unwrap();
        assert!(tmp.path().join("50 Linked issue.md").is_file());
    }

    #[test]
    fn no_kept_list_and_no_to_do_entry_is_list_unavailable() {
        let tmp = tempfile::tempdir().unwrap();
        let state = GitlabRefreshState::seeded(None, None);
        let opener = Fake::new();
        let out = open_note(
            configured(tmp.path()),
            "acme/shop#40",
            &state,
            || None,
            &opener,
        );
        assert_eq!(out, Err(IssueNoteError::ListUnavailable));
    }

    #[test]
    fn settings_problems_come_first() {
        let state = state_with(vec![issue(1, "A")], vec![]);
        let opener = Fake::new();
        assert_eq!(
            open_note(Ok(None), "acme/shop#1", &state, || None, &opener),
            Err(IssueNoteError::NotConfigured)
        );
        assert_eq!(
            open_note(
                Err(IssueNotesInvalid),
                "acme/shop#1",
                &state,
                || None,
                &opener
            ),
            Err(IssueNoteError::InvalidSettings)
        );
        assert_eq!(opener.count(), 0);
    }

    #[test]
    fn a_missing_folder_is_reported_and_not_created() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("gone");
        let state = state_with(vec![issue(1, "A")], vec![]);
        let opener = Fake::new();
        let out = open_note(configured(&folder), "acme/shop#1", &state, || None, &opener);
        assert_eq!(out, Err(IssueNoteError::FolderMissing));
        assert!(!folder.exists());
        assert_eq!(opener.count(), 0);
    }

    #[test]
    fn another_listed_projects_note_is_never_opened() {
        let tmp = tempfile::tempdir().unwrap();
        // Same iid, other projects: one on the open list, one only closed.
        let blog = item(12, ItemKind::Issue, "acme/blog#12", "Their title");
        let wiki = item(12, ItemKind::Issue, "acme/wiki#12", "Closed title");
        let state = GitlabRefreshState::seeded(
            Some(AssignedItems {
                issues: vec![issue(12, "Fix"), blog],
                ..AssignedItems::default()
            }),
            Some(ClosedSection {
                days: 7,
                items: vec![ClosedItem {
                    item: wiki,
                    closed_at: "2026-11-22T10:00:00+01:00".into(),
                }],
                filtered_out: 0,
                error: None,
            }),
        );
        assert_eq!(state.issues_sharing_iid("acme/shop#12", 12).len(), 2);
        for name in ["12 Their title.md", "12 Closed title.md"] {
            fs::write(tmp.path().join(name), "theirs").unwrap();
        }
        let opener = Fake::new();
        let open = || {
            open_note(
                configured(tmp.path()),
                "acme/shop#12",
                &state,
                || panic!("the list knows the issue"),
                &opener,
            )
        };

        // Their exact notes are skipped: mine is created.
        assert_eq!(open(), Ok(()));
        let mine = tmp.path().join("12 Fix.md");
        assert!(mine.is_file());
        assert_eq!(opener.count(), 1);

        // A name that is nobody's exact one cannot be told apart.
        fs::remove_file(&mine).unwrap();
        fs::write(tmp.path().join("12 Older title.md"), "whose").unwrap();
        assert_eq!(open(), Err(IssueNoteError::AmbiguousNote));
        assert!(!mine.exists());
        assert_eq!(opener.count(), 1);
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(), 3);
    }

    #[test]
    fn errors_serialize_as_a_tagged_kind_without_detail() {
        let v = serde_json::to_value(IssueNoteError::NotInList).unwrap();
        assert_eq!(v["kind"], "NotInList");
    }
}
