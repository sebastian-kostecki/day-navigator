//! GitLab issue notes: open an issue's Markdown note in Obsidian, creating a
//! Helper App-shaped stub when the note is missing.
//!
//! This is the one narrow exception to "the app never touches a vault": inside
//! the configured `issueNotes.folder` the app lists file names, checks whether a
//! note exists and creates a missing one (create-new, never overwrite). It never
//! reads note text and never changes an existing file. The folder is never
//! created. No `tauri` import here; `commands` holds the Tauri side.
//!
//! Privacy: titles, labels, paths and file names appear only in the note file
//! and the URI, never in an error value or a log line.

pub mod commands;
pub mod rules;

use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};

use crate::settings::IssueNotesSettings;
use rules::{
    NoteFields, StemError, StubFields, file_stem, finds_by_iid, matches_any_title,
    obsidian_open_uri, stub,
};

/// Whether `ensure_note` wrote a new file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Created {
    Yes,
    No,
}

/// Why no note could be found or created. Carries no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnsureError {
    FolderMissing,
    InvalidName,
    /// No note, and the call may not create one (open-only).
    NoteMissing,
    /// No single note in the folder can be told to be this issue's.
    AmbiguousNote,
    CreateFailed,
}

impl From<StemError> for EnsureError {
    fn from(_: StemError) -> Self {
        EnsureError::InvalidName
    }
}

/// Finds the issue's note in `settings.folder`, or creates it from `stub_fields`.
///
/// 1. The exact `<folder>/<stem>.md` exists: it is the note.
/// 2. Otherwise, when the pattern starts with `{iid}`, the regular files
///    directly in the folder are listed by name only. A candidate matches the
///    pattern with any title and is not the exact name of one of `others` (the
///    listed issues of other projects with the same iid). With no `others`, one
///    candidate is the note and several are `AmbiguousNote`; with `others`, any
///    candidate is `AmbiguousNote`.
/// 3. Otherwise a missing note is created with create-new (`AlreadyExists`
///    counts as found), unless `stub_fields` is `None`: then `NoteMissing`.
pub fn ensure_note(
    settings: &IssueNotesSettings,
    fields: NoteFields<'_>,
    others: &[NoteFields<'_>],
    stub_fields: Option<&StubFields<'_>>,
) -> Result<(PathBuf, Created), EnsureError> {
    let folder = settings.folder.as_path();
    if !folder.is_dir() {
        return Err(EnsureError::FolderMissing);
    }
    let stem = file_stem(&settings.file_name, fields)?;
    let path = folder.join(format!("{stem}.md"));
    if path.is_file() {
        return Ok((path, Created::No));
    }
    if finds_by_iid(&settings.file_name) {
        let mut found = find_by_iid(folder, &settings.file_name, fields, others)?;
        match found.len() {
            0 => {}
            1 if others.is_empty() => return Ok((found.remove(0), Created::No)),
            _ => return Err(EnsureError::AmbiguousNote),
        }
    }
    let Some(stub_fields) = stub_fields else {
        return Err(EnsureError::NoteMissing);
    };
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut file) => {
            // One write on the new handle. A half-written stub may stay behind;
            // an overwritten note must never happen.
            file.write_all(stub(stub_fields).as_bytes())
                .map_err(|_| EnsureError::CreateFailed)?;
            Ok((path, Created::Yes))
        }
        // Written between the check and the create (Helper App): it exists.
        Err(e) if e.kind() == ErrorKind::AlreadyExists && path.is_file() => Ok((path, Created::No)),
        Err(_) => Err(EnsureError::CreateFailed),
    }
}

/// The regular files directly in `folder` whose names match the pattern with
/// any title, without the exact names of `others`. File names only: nothing is
/// opened or read.
fn find_by_iid(
    folder: &Path,
    pattern: &str,
    fields: NoteFields<'_>,
    others: &[NoteFields<'_>],
) -> Result<Vec<PathBuf>, EnsureError> {
    let theirs: Vec<String> = others
        .iter()
        .filter_map(|other| file_stem(pattern, *other).ok())
        .map(|stem| format!("{stem}.md").to_lowercase())
        .collect();
    let entries = fs::read_dir(folder).map_err(|_| EnsureError::FolderMissing)?;
    let mut found = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|_| EnsureError::FolderMissing)?;
        let is_file = entry.file_type().is_ok_and(|t| t.is_file());
        if is_file
            && entry.file_name().to_str().is_some_and(|name| {
                matches_any_title(name, pattern, fields.iid, fields.project)
                    && !theirs.contains(&name.to_lowercase())
            })
        {
            found.push(entry.path());
        }
    }
    Ok(found)
}

/// Obsidian could not be launched. Carries no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpenRefused;

/// Hands an `obsidian://` URI to the system. The Tauri implementation lives in
/// `commands`; tests use a fake that records the URIs.
pub trait NoteOpener {
    fn open(&self, uri: &str) -> Result<(), OpenRefused>;
}

/// Opens the note at `path` in Obsidian.
pub fn open_in_obsidian(path: &Path, opener: &dyn NoteOpener) -> Result<(), OpenRefused> {
    opener.open(&obsidian_open_uri(path))
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    struct FakeOpener {
        uris: Mutex<Vec<String>>,
        refuse: bool,
    }

    impl FakeOpener {
        fn new() -> Self {
            FakeOpener {
                uris: Mutex::new(Vec::new()),
                refuse: false,
            }
        }
    }

    impl NoteOpener for FakeOpener {
        fn open(&self, uri: &str) -> Result<(), OpenRefused> {
            self.uris.lock().unwrap().push(uri.to_string());
            if self.refuse {
                Err(OpenRefused)
            } else {
                Ok(())
            }
        }
    }

    fn settings(dir: &Path, pattern: &str) -> IssueNotesSettings {
        IssueNotesSettings {
            folder: dir.to_path_buf(),
            file_name: pattern.to_string(),
        }
    }

    fn fields(iid: u64, title: &str) -> NoteFields<'_> {
        NoteFields {
            iid,
            project: "shop",
            title,
        }
    }

    fn stub_fields() -> StubFields<'static> {
        StubFields {
            title: "Fix login: timeout",
            web_url: None,
            labels: vec!["bug"],
            milestone: None,
        }
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    }

    #[test]
    fn a_missing_folder_is_reported_and_not_created() {
        let tmp = tempfile::tempdir().unwrap();
        let folder = tmp.path().join("nope");
        let out = ensure_note(
            &settings(&folder, "{iid} {title}"),
            fields(123, "Fix"),
            &[],
            Some(&stub_fields()),
        );
        assert_eq!(out, Err(EnsureError::FolderMissing));
        assert!(!folder.exists());
        // A file in place of the folder is missing too.
        let file = tmp.path().join("file");
        fs::write(&file, "x").unwrap();
        let out = ensure_note(&settings(&file, "{iid}"), fields(1, "t"), &[], None);
        assert_eq!(out, Err(EnsureError::FolderMissing));
    }

    #[test]
    fn an_existing_note_is_opened_and_left_alone() {
        let tmp = tempfile::tempdir().unwrap();
        let note = tmp.path().join("123 Fix login timeout.md");
        fs::write(&note, "my own text").unwrap();
        let opener = FakeOpener::new();
        let (path, created) = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(123, "Fix login: timeout"),
            &[],
            Some(&stub_fields()),
        )
        .unwrap();
        assert_eq!((path.as_path(), created), (note.as_path(), Created::No));
        open_in_obsidian(&path, &opener).unwrap();
        assert_eq!(fs::read_to_string(&note).unwrap(), "my own text");
        assert_eq!(names(tmp.path()).len(), 1);
        assert_eq!(opener.uris.lock().unwrap().len(), 1);
    }

    #[test]
    fn a_missing_note_is_created_once() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = settings(tmp.path(), "{iid} {title}");
        let opener = FakeOpener::new();
        let (path, created) = ensure_note(
            &cfg,
            fields(123, "Fix login: timeout"),
            &[],
            Some(&stub_fields()),
        )
        .unwrap();
        assert_eq!(created, Created::Yes);
        assert_eq!(names(tmp.path()), vec!["123 Fix login timeout.md"]);
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.starts_with("---\nStatus: []\n"));
        open_in_obsidian(&path, &opener).unwrap();

        // The user edits it; a second call opens it without rewriting.
        fs::write(&path, "edited").unwrap();
        let (again, created) = ensure_note(
            &cfg,
            fields(123, "Fix login: timeout"),
            &[],
            Some(&stub_fields()),
        )
        .unwrap();
        assert_eq!((again, created), (path.clone(), Created::No));
        open_in_obsidian(&path, &opener).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "edited");
        assert_eq!(opener.uris.lock().unwrap().len(), 2);
    }

    #[test]
    fn a_renamed_issue_finds_its_note_by_iid() {
        let tmp = tempfile::tempdir().unwrap();
        let old = tmp.path().join("123 Old title.md");
        fs::write(&old, "keep").unwrap();
        let (path, created) = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(123, "New title"),
            &[],
            Some(&stub_fields()),
        )
        .unwrap();
        assert_eq!((path, created), (old.clone(), Created::No));
        assert_eq!(fs::read_to_string(&old).unwrap(), "keep");
        assert_eq!(names(tmp.path()), vec!["123 Old title.md"]);
    }

    #[test]
    fn two_notes_for_one_iid_are_ambiguous_and_nothing_is_created() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("123 First.md"), "a").unwrap();
        fs::write(tmp.path().join("123 Second.md"), "b").unwrap();
        let out = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(123, "Third"),
            &[],
            Some(&stub_fields()),
        );
        assert_eq!(out, Err(EnsureError::AmbiguousNote));
        assert_eq!(names(tmp.path()).len(), 2);
    }

    #[test]
    fn a_longer_iid_and_folders_are_not_taken_for_the_iid() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("1230 other.md"), "x").unwrap();
        fs::create_dir(tmp.path().join("123 folder.md")).unwrap();
        let out = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(123, "Fix"),
            &[],
            None,
        );
        assert_eq!(out, Err(EnsureError::NoteMissing));
        assert_eq!(names(tmp.path()).len(), 2);
    }

    #[test]
    fn open_only_on_a_missing_note_creates_nothing() {
        let tmp = tempfile::tempdir().unwrap();
        let out = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(123, "Fix"),
            &[],
            None,
        );
        assert_eq!(out, Err(EnsureError::NoteMissing));
        assert!(names(tmp.path()).is_empty());
    }

    #[test]
    fn an_unusable_name_is_reported() {
        let tmp = tempfile::tempdir().unwrap();
        let out = ensure_note(
            &settings(tmp.path(), "{title}"),
            fields(1, "???"),
            &[],
            None,
        );
        assert_eq!(out, Err(EnsureError::InvalidName));
        assert!(names(tmp.path()).is_empty());
    }

    fn other<'a>(project: &'a str, title: &'a str) -> NoteFields<'a> {
        NoteFields {
            iid: 12,
            project,
            title,
        }
    }

    #[test]
    fn another_projects_note_is_not_taken() {
        for (pattern, theirs, mine) in [
            ("{iid}-{project}", "12-blog.md", "12-shop.md"),
            (
                "{iid} {project} {title}",
                "12 blog Their title.md",
                "12 shop Fix.md",
            ),
        ] {
            let tmp = tempfile::tempdir().unwrap();
            fs::write(tmp.path().join(theirs), "theirs").unwrap();
            let (path, created) = ensure_note(
                &settings(tmp.path(), pattern),
                fields(12, "Fix"),
                &[],
                Some(&stub_fields()),
            )
            .unwrap();
            assert_eq!((path, created), (tmp.path().join(mine), Created::Yes));
            assert_eq!(
                fs::read_to_string(tmp.path().join(theirs)).unwrap(),
                "theirs"
            );
        }
    }

    #[test]
    fn the_exact_note_of_another_issue_with_the_iid_is_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        let theirs = tmp.path().join("12 THEIR title.md");
        fs::write(&theirs, "theirs").unwrap();
        let (path, created) = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(12, "Fix"),
            &[other("blog", "Their title")],
            Some(&stub_fields()),
        )
        .unwrap();
        assert_eq!(
            (path, created),
            (tmp.path().join("12 Fix.md"), Created::Yes)
        );
        assert_eq!(fs::read_to_string(&theirs).unwrap(), "theirs");
    }

    #[test]
    fn an_unclear_candidate_beside_a_shared_iid_is_ambiguous() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("12 Something else.md"), "x").unwrap();
        let out = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(12, "Fix"),
            &[other("blog", "Their title")],
            Some(&stub_fields()),
        );
        assert_eq!(out, Err(EnsureError::AmbiguousNote));
        assert_eq!(names(tmp.path()), vec!["12 Something else.md"]);
    }

    #[test]
    fn the_exact_name_wins_beside_a_shared_iid() {
        let tmp = tempfile::tempdir().unwrap();
        let mine = tmp.path().join("12 Fix.md");
        fs::write(&mine, "mine").unwrap();
        fs::write(tmp.path().join("12 Something else.md"), "x").unwrap();
        let out = ensure_note(
            &settings(tmp.path(), "{iid} {title}"),
            fields(12, "Fix"),
            &[other("blog", "Their title")],
            None,
        );
        assert_eq!(out, Ok((mine, Created::No)));
    }

    #[test]
    fn a_long_title_creates_a_note_and_opens_it_again() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = settings(tmp.path(), "{iid} {title}");
        let title = "a".repeat(255);
        let (path, created) =
            ensure_note(&cfg, fields(12, &title), &[], Some(&stub_fields())).unwrap();
        assert_eq!(created, Created::Yes);
        let again = ensure_note(&cfg, fields(12, &title), &[], None);
        assert_eq!(again, Ok((path, Created::No)));
    }

    #[test]
    fn a_refused_launch_is_reported_with_one_uri() {
        let opener = FakeOpener {
            uris: Mutex::new(Vec::new()),
            refuse: true,
        };
        let out = open_in_obsidian(Path::new("C:\\Notes\\1 a.md"), &opener);
        assert_eq!(out, Err(OpenRefused));
        assert_eq!(opener.uris.lock().unwrap().len(), 1);
    }
}
