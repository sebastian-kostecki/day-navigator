//! Reading the view and saving a section, end to end on a temp folder.

use std::fs;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use tempfile::TempDir;

use super::commands::*;
use super::*;

const MARKER: &str = "LEAK-MARKER-SETTINGS";

const FILLED: &str = r#"{
  "spaces": {"old": true},
  "version": 1,
  "gitlab": {"host": "GitLab.Example.com", "user": "Invented.User"},
  "gitlabRefresh": {"minutes": 5},
  "gitlabFilter": {
    "projects": {"include": [" Acme/Backend "], "exclude": ["acme/backend/legacy"]},
    "labels": {"exclude": ["Blocked"]},
    "milestones": {"include": ["Sprint 42"]},
    "closedDays": 7
  },
  "github": {"repos": ["octo-org/alpha", "Octo-Org/Beta"]},
  "githubRefresh": {"minutes": 14},
  "todo": {"limit": 7},
  "workTime": {"holidays": false, "dailyNormHours": 7.5},
  "reminders": {"longRunningHours": false, "notRunningAfter": "08:30"},
  "notices": {"newAssignments": false, "sourceProblems": true, "daySummary": false},
  "autostart": {"enabled": true},
  "breaks": {"microEveryMinutes": 25, "headsUp": false},
  "issueNotes": {"folder": "C:\\Notes\\Issues", "fileName": "{iid} {title}"},
  "report": {
    "mailbox": {"host": "imap.example.test", "username": "anna@example.test"},
    "smtpHost": "smtp.example.test",
    "smtpPort": 587,
    "security": "starttls",
    "from": null,
    "recipients": ["lead@example.test"],
    "subject": "Raport: {date}",
    "footer": "Anna\nZespół"
  },
  "mine": [1, 2]
}"#;

const SECTIONS: [&str; 11] = [
    "gitlab",
    "github",
    "todo",
    "workTime",
    "reminders",
    "notices",
    "autostart",
    "breaks",
    "issueNotes",
    "mail",
    "report",
];

fn setup(text: &str) -> (TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    fs::write(&path, text).unwrap();
    (dir, path)
}

fn on_disk(path: &Path) -> Value {
    serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
}

fn keys(value: &Value) -> Vec<String> {
    value.as_object().unwrap().keys().cloned().collect()
}

/// The unchanged form of a section, with the fingerprints it was loaded with.
fn request(view: &SettingsView, name: &str) -> SaveRequest {
    let s = &view.sections;
    macro_rules! of {
        ($field:ident, $variant:ident) => {
            (
                SectionInput::$variant(s.$field.form.clone()),
                s.$field.fingerprints.clone(),
            )
        };
    }
    let (section, fingerprints) = match name {
        "gitlab" => of!(gitlab, Gitlab),
        "github" => of!(github, Github),
        "todo" => of!(todo, Todo),
        "workTime" => of!(work_time, WorkTime),
        "reminders" => of!(reminders, Reminders),
        "notices" => of!(notices, Notices),
        "autostart" => of!(autostart, Autostart),
        "breaks" => of!(breaks, Breaks),
        "issueNotes" => of!(issue_notes, IssueNotes),
        "mail" => of!(mail, Mail),
        "report" => of!(report, Report),
        other => panic!("unknown section {other}"),
    };
    assert_eq!(section.name(), name);
    SaveRequest {
        section,
        fingerprints,
        replace_invalid: false,
    }
}

fn save(path: &Path, request: &SaveRequest) -> Result<SaveResult, SaveSettingsError> {
    save_section(path, &SettingsWriteLock::default(), request)
}

/// Loads the view, lets `edit` change the section's form and saves it.
fn save_edited(
    path: &Path,
    name: &str,
    edit: impl FnOnce(&mut SectionInput),
) -> Result<SaveResult, SaveSettingsError> {
    let mut request = request(&read_view(path).unwrap(), name);
    edit(&mut request.section);
    save(path, &request)
}

macro_rules! edit {
    ($variant:ident, |$form:ident| $body:block) => {
        |section: &mut SectionInput| {
            let SectionInput::$variant($form) = section else {
                panic!("wrong section");
            };
            $body
        }
    };
}

/// Every loader's result, in a comparable form.
fn everything(path: &Path) -> String {
    let gitlab = load_gitlab_settings(path).map(|config| {
        config.map(|c| {
            let user = c.user.map(|u| u.as_str().to_string());
            (c.host.as_str().to_string(), user)
        })
    });
    let filter = load_gitlab_filter(path).map(|f| {
        (
            (f.projects.include, f.projects.exclude),
            (f.labels.include, f.labels.exclude),
            (f.milestones.include, f.milestones.exclude),
            f.closed_days,
        )
    });
    let github = load_github_settings(path).map(|config| {
        config.map(|c| {
            let repos = c.repos.iter().map(|r| r.as_str().to_string());
            repos.collect::<Vec<_>>()
        })
    });
    let first = (
        gitlab,
        load_gitlab_refresh_minutes(path),
        filter,
        github,
        load_github_refresh_minutes(path),
    );
    let second = (
        load_todo_limit(path),
        load_work_time_settings(path),
        load_reminder_settings(path),
        load_notice_settings(path),
        load_autostart_settings(path),
        load_break_settings(path),
        load_issue_notes(path),
        load_mail(path).map(|m| {
            let of = |b: Mailbox| {
                let delete = b.rules.delete_rules.into_iter();
                let moves = b.rules.move_rules.into_iter();
                (
                    (
                        b.label,
                        b.host,
                        b.port,
                        b.username,
                        b.enabled,
                        b.trash_folder,
                    ),
                    delete
                        .map(|r| (r.from, r.older_than_days))
                        .collect::<Vec<_>>(),
                    moves.map(|r| (r.from, r.folder)).collect::<Vec<_>>(),
                )
            };
            m.mailboxes.into_iter().map(of).collect::<Vec<_>>()
        }),
    );
    let report = load_report(path).map(|settings| {
        settings.map(|r| {
            (
                (r.mailbox_host, r.mailbox_username),
                (r.smtp_host, r.smtp_port, r.security),
                (r.from, r.recipients, r.subject, r.footer),
            )
        })
    });
    format!("{first:?} {second:?} {report:?}")
}

#[test]
fn an_unchanged_form_saves_to_the_same_settings_in_every_section() {
    for text in [FILLED, r#"{"version":1}"#] {
        for name in SECTIONS {
            let (_dir, path) = setup(text);
            let before = everything(&path);
            let result = save_edited(&path, name, |_| {}).unwrap();
            assert_eq!(everything(&path), before, "{name}");
            assert_eq!(result.view.file, FileState::Present);
            assert!(result.autostart.is_none());
            // The returned view is what the next load gives.
            assert_eq!(
                serde_json::to_value(&result.view).unwrap(),
                serde_json::to_value(read_view(&path).unwrap()).unwrap(),
                "{name}"
            );
        }
    }
}

#[test]
fn the_view_shows_normalised_values() {
    let (_dir, path) = setup(FILLED);
    let view = serde_json::to_value(read_view(&path).unwrap()).unwrap();
    assert_eq!(view["file"], "present");
    let sections = &view["sections"];
    assert_eq!(
        sections["gitlab"]["form"],
        json!({
            "host": "gitlab.example.com",
            "user": "Invented.User",
            "refreshMinutes": "5",
            "filter": {
                "projects": {"include": ["acme/backend"], "exclude": ["acme/backend/legacy"]},
                "labels": {"include": [], "exclude": ["blocked"]},
                "milestones": {"include": ["sprint 42"], "exclude": []},
                "closedDays": "7"
            }
        })
    );
    assert_eq!(
        sections["workTime"]["form"],
        json!({"holidays": false, "dailyNormHours": "7.5"})
    );
    assert_eq!(
        sections["reminders"]["form"],
        json!({
            "longRunningOn": false,
            "longRunningHours": "10",
            "notRunningAfterOn": true,
            "notRunningAfter": "08:30"
        })
    );
}

#[test]
fn a_missing_file_shows_the_defaults_and_is_not_created() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let view = serde_json::to_value(read_view(&path).unwrap()).unwrap();
    assert!(!path.exists());
    assert_eq!(view["file"], "missing");
    let sections = &view["sections"];
    let defaults = [
        ("github", json!({"repos": [], "refreshMinutes": "10"})),
        ("todo", json!({"limit": "5"})),
        ("workTime", json!({"holidays": true, "dailyNormHours": "8"})),
        (
            "reminders",
            json!({
                "longRunningOn": true,
                "longRunningHours": "10",
                "notRunningAfterOn": true,
                "notRunningAfter": "09:00"
            }),
        ),
        (
            "notices",
            json!({"newAssignments": true, "sourceProblems": true, "daySummary": true}),
        ),
        ("autostart", json!({"enabled": false})),
        (
            "breaks",
            json!({
                "enabled": true,
                "microEveryMinutes": "20",
                "microSeconds": "20",
                "longEvery": "3",
                "longMinutes": "5",
                "postponeMinutes": "5",
                "headsUp": true
            }),
        ),
        ("issueNotes", json!({"folder": "", "fileName": ""})),
        ("mail", json!({"mailboxes": []})),
        (
            "report",
            json!({
                "mailboxHost": "",
                "mailboxUsername": "",
                "smtpHost": "",
                "smtpPort": "",
                "security": "starttls",
                "from": "",
                "recipients": [],
                "subject": "Raport: {date}",
                "footer": ""
            }),
        ),
    ];
    for (name, form) in defaults {
        assert_eq!(sections[name]["form"], form, "{name}");
        assert_eq!(sections[name]["invalidBlocks"], json!([]), "{name}");
    }
    assert_eq!(
        sections["gitlab"]["fingerprints"],
        json!({"gitlab": "absent", "gitlabRefresh": "absent", "gitlabFilter": "absent"})
    );
}

#[test]
fn a_save_changes_only_its_blocks_and_keeps_the_order() {
    let (_dir, path) = setup(FILLED);
    let before = on_disk(&path);
    let edit = edit!(Todo, |form| {
        form.limit = " 3 ".into();
    });
    save_edited(&path, "todo", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(after["todo"], json!({"limit": 3}));
    assert_eq!(keys(&after), keys(&before));
    for key in keys(&before).iter().filter(|k| *k != "todo") {
        assert_eq!(after[key], before[key], "{key}");
    }
}

#[test]
fn defaults_leave_their_keys_out() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(WorkTime, |form| {
        form.holidays = true;
        form.daily_norm_hours = "7,5".into();
    });
    save_edited(&path, "workTime", edit).unwrap();
    assert_eq!(on_disk(&path)["workTime"], json!({"dailyNormHours": 7.5}));

    let edit = edit!(Reminders, |form| {
        form.long_running_on = true;
        form.long_running_hours = String::new();
        form.not_running_after_on = false;
    });
    save_edited(&path, "reminders", edit).unwrap();
    assert_eq!(
        on_disk(&path)["reminders"],
        json!({"notRunningAfter": false})
    );

    let edit = edit!(Gitlab, |form| {
        form.user = String::new();
        form.refresh_minutes = String::new();
        form.filter = FilterForm::default();
    });
    save_edited(&path, "gitlab", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(after["gitlab"], json!({"host": "gitlab.example.com"}));
    assert!(after.get("gitlabRefresh").is_none());
    assert!(after.get("gitlabFilter").is_none());
}

#[test]
fn an_empty_host_or_empty_repos_removes_the_block() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(Gitlab, |form| {
        form.host = String::new();
    });
    save_edited(&path, "gitlab", edit).unwrap();
    let edit = edit!(Github, |form| {
        form.repos.clear();
    });
    save_edited(&path, "github", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(after["githubRefresh"], json!({"minutes": 14}));
    assert_eq!(
        keys(&after),
        [
            "spaces",
            "version",
            "gitlabRefresh",
            "gitlabFilter",
            "githubRefresh",
            "todo",
            "workTime",
            "reminders",
            "notices",
            "autostart",
            "breaks",
            "issueNotes",
            "report",
            "mine"
        ]
    );
}

#[test]
fn a_changed_block_is_a_conflict_and_nothing_is_written() {
    // Changed, removed and added since the view was loaded.
    for (before, after) in [
        (r#","todo":{"limit":3}"#, r#","todo":{"limit":4}"#),
        (r#","todo":{"limit":3}"#, ""),
        ("", r#","todo":{"limit":4}"#),
    ] {
        let (_dir, path) = setup(&format!(r#"{{"version":1{before}}}"#));
        let request = request(&read_view(&path).unwrap(), "todo");
        let edited = format!(r#"{{"version":1{after}}}"#);
        fs::write(&path, &edited).unwrap();
        assert_eq!(
            save(&path, &request).unwrap_err(),
            SaveSettingsError::Conflict {
                blocks: vec!["todo".to_string()]
            }
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), edited);
    }
}

#[test]
fn a_change_to_another_section_is_not_a_conflict() {
    let (_dir, path) = setup(r#"{"version":1,"todo":{"limit":3}}"#);
    let request = request(&read_view(&path).unwrap(), "todo");
    fs::write(&path, r#"{"version":1,"todo":{"limit":3},"autostart":{}}"#).unwrap();
    save(&path, &request).unwrap();
    assert_eq!(on_disk(&path)["autostart"], json!({}));
}

#[test]
fn bad_fields_are_all_reported_and_nothing_is_written() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(Gitlab, |form| {
        form.host = format!("{MARKER} x");
        form.refresh_minutes = MARKER.into();
        form.filter.closed_days = "31".into();
        form.filter.projects.include = vec!["acme/ok".into(), format!("/{MARKER}")];
    });
    let err = save_edited(&path, "gitlab", edit).unwrap_err();
    let SaveSettingsError::Invalid { fields } = &err else {
        panic!("expected Invalid, got {err:?}");
    };
    let mut places: Vec<(&str, Option<usize>)> =
        fields.iter().map(|f| (f.field.as_str(), f.index)).collect();
    places.sort();
    assert_eq!(
        places,
        [
            ("gitlab.host", None),
            ("gitlabFilter.closedDays", None),
            ("gitlabFilter.projects.include", Some(1)),
            ("gitlabRefresh.minutes", None),
        ]
    );
    assert_no_marker(&err);
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

/// The only field `err` reports.
fn only_field(err: SaveSettingsError) -> String {
    let SaveSettingsError::Invalid { mut fields } = err else {
        panic!("expected Invalid, got {err:?}");
    };
    assert_eq!(fields.len(), 1, "{fields:?}");
    fields.remove(0).field
}

#[test]
fn numbers_that_do_not_parse_or_fit_are_field_errors() {
    let (_dir, path) = setup(FILLED);
    for limit in ["abc", "5,5", "5.5", "NaN", "inf", "0", "21", "-1"] {
        let edit = edit!(Todo, |form| {
            form.limit = limit.into();
        });
        let err = save_edited(&path, "todo", edit).unwrap_err();
        assert_eq!(only_field(err), "todo.limit", "{limit}");
    }
    for hours in ["x", "7.33", "11"] {
        let edit = edit!(WorkTime, |form| {
            form.daily_norm_hours = hours.into();
        });
        let err = save_edited(&path, "workTime", edit).unwrap_err();
        assert_eq!(only_field(err), "workTime.dailyNormHours", "{hours}");
    }
    let edit = edit!(Reminders, |form| {
        form.long_running_on = true;
        form.long_running_hours = "ten".into();
    });
    let err = save_edited(&path, "reminders", edit).unwrap_err();
    assert_eq!(only_field(err), "reminders.longRunningHours");
    let edit = edit!(Github, |form| {
        form.refresh_minutes = "15".into();
    });
    let err = save_edited(&path, "github", edit).unwrap_err();
    assert_eq!(only_field(err), "githubRefresh.minutes");
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

#[test]
fn an_invalid_block_on_disk_needs_a_confirmation() {
    let text = format!(
        r#"{{"version":1,"gitlab":{{"hots":"{MARKER}"}},"gitlabFilter":"{MARKER}","todo":{{"limit":3}}}}"#
    );
    let (_dir, path) = setup(&text);
    let view = read_view(&path).unwrap();
    assert_eq!(
        view.sections.gitlab.invalid_blocks,
        ["gitlab", "gitlabFilter"]
    );
    assert_eq!(view.sections.gitlab.form.host, "");
    assert!(view.sections.todo.invalid_blocks.is_empty());

    let mut request = request(&view, "gitlab");
    let SectionInput::Gitlab(form) = &mut request.section else {
        panic!("wrong section");
    };
    form.host = "gitlab.example.com".into();
    let err = save(&path, &request).unwrap_err();
    assert_eq!(
        err,
        SaveSettingsError::InvalidOnDisk {
            blocks: vec!["gitlab".to_string(), "gitlabFilter".to_string()]
        }
    );
    assert_no_marker(&err);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);

    request.replace_invalid = true;
    let result = save(&path, &request).unwrap();
    assert!(result.view.sections.gitlab.invalid_blocks.is_empty());
    let after = on_disk(&path);
    assert_eq!(after["gitlab"], json!({"host": "gitlab.example.com"}));
    assert!(after.get("gitlabFilter").is_none());
    assert_eq!(after["todo"], json!({"limit": 3}));
}

#[test]
fn a_missing_file_is_created_on_save() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    save_edited(&path, "todo", |_| {}).unwrap();
    assert_eq!(
        fs::read_to_string(&path).unwrap(),
        "{\n  \"version\": 1,\n  \"todo\": {\n    \"limit\": 5\n  }\n}\n"
    );
}

#[test]
fn a_missing_config_dir_creates_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("missing").join("settings.json");
    let err = save_edited(&path, "todo", |_| {}).unwrap_err();
    assert_eq!(err, SaveSettingsError::ConfigDirMissing);
    assert!(!dir.path().join("missing").exists());
}

#[test]
fn a_broken_file_is_never_overwritten() {
    let (_dir, path) = setup(r#"{"version":1}"#);
    let request = request(&read_view(&path).unwrap(), "todo");
    for text in [
        "{ not json".to_string(),
        r#"{"version":2}"#.to_string(),
        r#"{"todo":{}}"#.to_string(),
        format!(r#"["{MARKER}"]"#),
    ] {
        fs::write(&path, &text).unwrap();
        assert_eq!(
            read_view(&path).unwrap_err(),
            SettingsViewError::FileInvalid,
            "{text}"
        );
        assert_eq!(
            save(&path, &request).unwrap_err(),
            SaveSettingsError::FileInvalid,
            "{text}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
    }
}

#[test]
fn a_failed_write_is_io_and_leaves_the_file_alone() {
    let (dir, path) = setup(FILLED);
    // A folder where the temp file should go.
    fs::create_dir(dir.path().join("settings.json.tmp")).unwrap();
    let err = save_edited(&path, "todo", |_| {}).unwrap_err();
    assert_eq!(err, SaveSettingsError::Io);
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

fn assert_no_marker(error: &SaveSettingsError) {
    let json = serde_json::to_string(error).unwrap();
    let shown = format!("{error:?} {error} {json}");
    assert!(
        !shown.to_lowercase().contains(&MARKER.to_lowercase()),
        "leak: {shown}"
    );
}

#[test]
fn errors_serialize_as_kind_and_detail() {
    let blocks = vec!["todo".to_string()];
    for (error, want) in [
        (
            SaveSettingsError::ConfigDirUnresolved,
            json!({"kind": "ConfigDirUnresolved"}),
        ),
        (
            SaveSettingsError::ConfigDirMissing,
            json!({"kind": "ConfigDirMissing"}),
        ),
        (
            SaveSettingsError::FileInvalid,
            json!({"kind": "FileInvalid"}),
        ),
        (
            SaveSettingsError::Conflict {
                blocks: blocks.clone(),
            },
            json!({"kind": "Conflict", "detail": {"blocks": ["todo"]}}),
        ),
        (
            SaveSettingsError::InvalidOnDisk { blocks },
            json!({"kind": "InvalidOnDisk", "detail": {"blocks": ["todo"]}}),
        ),
        (
            SaveSettingsError::Invalid {
                fields: vec![FieldError::new("todo.limit", "Zła wartość.")],
            },
            json!({"kind": "Invalid", "detail": {"fields": [
                {"field": "todo.limit", "index": null, "message": "Zła wartość."}
            ]}}),
        ),
        (SaveSettingsError::Io, json!({"kind": "Io"})),
    ] {
        assert_eq!(serde_json::to_value(&error).unwrap(), want);
    }
    for (error, kind) in [
        (
            SettingsViewError::ConfigDirUnresolved,
            "ConfigDirUnresolved",
        ),
        (SettingsViewError::FileInvalid, "FileInvalid"),
        (SettingsViewError::Io, "Io"),
    ] {
        assert_eq!(serde_json::to_value(&error).unwrap(), json!({"kind": kind}));
    }
}

/// The command logs only `section.name()` and the error kind; a request that is
/// ever formatted still shows no repo or filter value.
#[test]
fn the_request_deserializes_from_the_ui_shape_and_hides_values_in_debug() {
    let request: SaveRequest = serde_json::from_value(json!({
        "section": {"section": "github", "form": {"repos": [MARKER], "refreshMinutes": "5"}},
        "fingerprints": {"github": "absent", "githubRefresh": "absent"},
        "replaceInvalid": true
    }))
    .unwrap();
    assert_eq!(request.section.name(), "github");
    assert!(request.replace_invalid);
    assert!(!format!("{request:?}").contains(MARKER));
}

#[test]
fn the_breaks_section_saves_reads_back_and_keeps_the_rest() {
    let (_dir, path) = setup(FILLED);
    let before = on_disk(&path);
    let edit = edit!(Breaks, |form| {
        assert_eq!(form.micro_every_minutes, "25");
        assert!(!form.heads_up);
        form.micro_every_minutes = " 30 ".into();
        form.micro_seconds = String::new();
        form.long_every = "4".into();
        form.heads_up = true;
        form.enabled = false;
    });
    save_edited(&path, "breaks", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(
        after["breaks"],
        json!({
            "enabled": false,
            "microEveryMinutes": 30,
            "longEvery": 4,
            "longMinutes": 5,
            "postponeMinutes": 5
        })
    );
    assert_eq!(keys(&after), keys(&before));
    for key in keys(&before).iter().filter(|k| *k != "breaks") {
        assert_eq!(after[key], before[key], "{key}");
    }
    let loaded = load_break_settings(&path).unwrap();
    assert!(!loaded.enabled);
    assert_eq!((loaded.micro_every_minutes, loaded.long_every), (30, 4));
}

#[test]
fn all_default_breaks_remove_the_block() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(Breaks, |form| {
        form.micro_every_minutes = String::new();
        form.micro_seconds = String::new();
        form.long_every = String::new();
        form.long_minutes = String::new();
        form.postpone_minutes = String::new();
        form.heads_up = true;
    });
    save_edited(&path, "breaks", edit).unwrap();
    assert!(on_disk(&path).get("breaks").is_none());
}

#[test]
fn breaks_out_of_range_numbers_are_field_errors_and_nothing_is_written() {
    let (_dir, path) = setup(FILLED);
    type Set = fn(&mut BreaksForm);
    let cases: [(Set, &str); 7] = [
        (|f| f.long_every = "1".into(), "breaks.longEvery"),
        (
            |f| f.micro_every_minutes = "121".into(),
            "breaks.microEveryMinutes",
        ),
        (|f| f.micro_seconds = "9".into(), "breaks.microSeconds"),
        (|f| f.long_minutes = "31".into(), "breaks.longMinutes"),
        (
            |f| f.postpone_minutes = "0".into(),
            "breaks.postponeMinutes",
        ),
        (
            |f| f.postpone_minutes = "abc".into(),
            "breaks.postponeMinutes",
        ),
        (|f| f.micro_seconds = "20.5".into(), "breaks.microSeconds"),
    ];
    for (set, field) in cases {
        let err = save_edited(&path, "breaks", |section| {
            let SectionInput::Breaks(form) = section else {
                panic!("wrong section");
            };
            set(form);
        })
        .unwrap_err();
        assert_eq!(only_field(err), field);
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

#[test]
fn a_breaks_block_changed_on_disk_is_a_conflict() {
    let (_dir, path) = setup(FILLED);
    let request = request(&read_view(&path).unwrap(), "breaks");
    let edited = FILLED.replace("\"microEveryMinutes\": 25", "\"microEveryMinutes\": 26");
    assert_ne!(edited, FILLED);
    fs::write(&path, &edited).unwrap();
    assert_eq!(
        save(&path, &request).unwrap_err(),
        SaveSettingsError::Conflict {
            blocks: vec!["breaks".to_string()]
        }
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
}

#[test]
fn an_invalid_breaks_block_on_disk_needs_a_confirmation() {
    let text = r#"{"version":1,"breaks":{"longEvery":1}}"#;
    let (_dir, path) = setup(text);
    let view = read_view(&path).unwrap();
    assert_eq!(view.sections.breaks.invalid_blocks, ["breaks"]);
    assert_eq!(view.sections.breaks.form.long_every, "3");
    let mut request = request(&view, "breaks");
    assert_eq!(
        save(&path, &request).unwrap_err(),
        SaveSettingsError::InvalidOnDisk {
            blocks: vec!["breaks".to_string()]
        }
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    request.replace_invalid = true;
    save(&path, &request).unwrap();
    assert!(on_disk(&path)["breaks"].get("longEvery").is_some());
    assert!(
        read_view(&path)
            .unwrap()
            .sections
            .breaks
            .invalid_blocks
            .is_empty()
    );
}

#[test]
fn the_issue_notes_section_saves_reads_back_and_keeps_the_rest() {
    let (_dir, path) = setup(FILLED);
    let before = on_disk(&path);
    let edit = edit!(IssueNotes, |form| {
        assert_eq!(form.folder, r"C:\Notes\Issues");
        assert_eq!(form.file_name, "{iid} {title}");
        form.folder = r" D:\Invented\Notes ".into();
        form.file_name = " {project}-{iid} ".into();
    });
    save_edited(&path, "issueNotes", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(
        after["issueNotes"],
        json!({"folder": r"D:\Invented\Notes", "fileName": "{project}-{iid}"})
    );
    // Unknown top-level keys and the top-level order stay.
    assert_eq!(keys(&after), keys(&before));
    assert_eq!(after["mine"], json!([1, 2]));
    for key in keys(&before).iter().filter(|k| *k != "issueNotes") {
        assert_eq!(after[key], before[key], "{key}");
    }
    let loaded = load_issue_notes(&path).unwrap().unwrap();
    assert_eq!(loaded.folder, PathBuf::from(r"D:\Invented\Notes"));
    assert_eq!(loaded.file_name, "{project}-{iid}");
}

#[test]
fn both_issue_notes_fields_empty_remove_the_block() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(IssueNotes, |form| {
        form.folder = String::new();
        form.file_name = "   ".into();
    });
    save_edited(&path, "issueNotes", edit).unwrap();
    let after = on_disk(&path);
    assert!(after.get("issueNotes").is_none());
    assert_eq!(load_issue_notes(&path), Ok(None));
    assert_eq!(after["mine"], json!([1, 2]));
}

#[test]
fn exactly_one_empty_issue_notes_field_is_a_field_error_and_nothing_is_written() {
    let (_dir, path) = setup(FILLED);
    type Set = fn(&mut IssueNotesForm);
    let cases: [(Set, &str); 2] = [
        (|f| f.folder = String::new(), "issueNotes.folder"),
        (|f| f.file_name = "  ".into(), "issueNotes.fileName"),
    ];
    for (set, field) in cases {
        let err = save_edited(&path, "issueNotes", |section| {
            let SectionInput::IssueNotes(form) = section else {
                panic!("wrong section");
            };
            set(form);
        })
        .unwrap_err();
        assert_eq!(only_field(err), field);
    }
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

#[test]
fn bad_issue_notes_values_are_field_errors_without_the_value() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(IssueNotes, |form| {
        form.folder = format!(r"relative\{MARKER}");
        form.file_name = format!(r"{MARKER}\{{nope}}");
    });
    let err = save_edited(&path, "issueNotes", edit).unwrap_err();
    assert_no_marker(&err);
    let SaveSettingsError::Invalid { fields } = &err else {
        panic!("expected Invalid, got {err:?}");
    };
    let mut places: Vec<&str> = fields.iter().map(|f| f.field.as_str()).collect();
    places.sort();
    assert_eq!(places, ["issueNotes.fileName", "issueNotes.folder"]);
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

#[test]
fn an_issue_notes_block_changed_on_disk_is_a_conflict() {
    let (_dir, path) = setup(FILLED);
    let request = request(&read_view(&path).unwrap(), "issueNotes");
    let edited = FILLED.replace("{iid} {title}", "{iid}");
    assert_ne!(edited, FILLED);
    fs::write(&path, &edited).unwrap();
    assert_eq!(
        save(&path, &request).unwrap_err(),
        SaveSettingsError::Conflict {
            blocks: vec!["issueNotes".to_string()]
        }
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
}

#[test]
fn an_invalid_issue_notes_block_on_disk_needs_a_confirmation() {
    let text = r#"{"version":1,"issueNotes":{"folder":"relative"}}"#;
    let (_dir, path) = setup(text);
    let view = read_view(&path).unwrap();
    assert_eq!(view.sections.issue_notes.invalid_blocks, ["issueNotes"]);
    assert_eq!(view.sections.issue_notes.form.folder, "");
    assert_eq!(load_issue_notes(&path), Err(IssueNotesInvalid));
    let mut request = request(&view, "issueNotes");
    let SectionInput::IssueNotes(form) = &mut request.section else {
        panic!("wrong section");
    };
    form.folder = r"C:\Notes\Issues".into();
    form.file_name = "{iid}".into();
    assert_eq!(
        save(&path, &request).unwrap_err(),
        SaveSettingsError::InvalidOnDisk {
            blocks: vec!["issueNotes".to_string()]
        }
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    request.replace_invalid = true;
    save(&path, &request).unwrap();
    assert!(
        read_view(&path)
            .unwrap()
            .sections
            .issue_notes
            .invalid_blocks
            .is_empty()
    );
    assert!(load_issue_notes(&path).unwrap().is_some());
}

#[test]
fn a_broken_issue_notes_block_leaves_the_other_loaders_alone() {
    let (_dir, path) = setup(r#"{"version":1,"issueNotes":"nope","todo":{"limit":4}}"#);
    assert_eq!(load_issue_notes(&path), Err(IssueNotesInvalid));
    assert_eq!(load_todo_limit(&path).unwrap(), 4);
}

/// A hand-written file with a mailbox between unknown keys.
const MAIL: &str = r#"{
  "version": 1,
  "mine": [1, 2],
  "mail": {"mailboxes": [{
    "label": "Testowa",
    "host": "mail.example.test",
    "username": "anna@example.test",
    "enabled": true,
    "trashFolder": null,
    "deleteRules": [{"from": "*@shop.example.test", "olderThanDays": 30}],
    "moveRules": [{"from": "jan@example.test", "folder": "Foldery/Testy"}]
  }]},
  "todo": {"limit": 7},
  "other": {"x": true}
}"#;

#[test]
fn the_mail_section_saves_atomically_and_keeps_the_rest() {
    let (dir, path) = setup(MAIL);
    let before = on_disk(&path);
    let edit = edit!(Mail, |form| {
        let first = &mut form.mailboxes[0];
        assert_eq!(first.port, "993");
        assert_eq!(first.trash_folder, "");
        assert_eq!(first.delete_rules[0].older_than_days, "30");
        first.label = "  Praca  ".into();
        first.trash_folder = "Kosz".into();
        first.delete_rules.push(DeleteRuleForm {
            from: " news@example.test ".into(),
            older_than_days: String::new(),
        });
        form.mailboxes.push(MailboxForm {
            label: String::new(),
            host: " imap.example.test ".into(),
            port: " 1993 ".into(),
            username: "jan@example.test".into(),
            enabled: false,
            trash_folder: String::new(),
            delete_rules: Vec::new(),
            move_rules: Vec::new(),
        });
    });
    save_edited(&path, "mail", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(
        after["mail"],
        json!({"mailboxes": [
            {
                "label": "Praca",
                "host": "mail.example.test",
                "port": 993,
                "username": "anna@example.test",
                "enabled": true,
                "trashFolder": "Kosz",
                "deleteRules": [
                    {"from": "*@shop.example.test", "olderThanDays": 30},
                    {"from": "news@example.test"}
                ],
                "moveRules": [{"from": "jan@example.test", "folder": "Foldery/Testy"}]
            },
            {
                "host": "imap.example.test",
                "port": 1993,
                "username": "jan@example.test",
                "enabled": false,
                "deleteRules": [],
                "moveRules": []
            }
        ]})
    );
    // Unknown top-level keys and the top-level order stay.
    assert_eq!(keys(&after), keys(&before));
    for key in keys(&before).iter().filter(|k| *k != "mail") {
        assert_eq!(after[key], before[key], "{key}");
    }
    assert_eq!(load_mail(&path).unwrap().mailboxes.len(), 2);
    // The transient file is gone.
    assert!(!dir.path().join("settings.json.tmp").exists());
}

#[test]
fn an_unchanged_mail_form_saves_to_the_same_settings() {
    let (_dir, path) = setup(MAIL);
    let before = everything(&path);
    save_edited(&path, "mail", |_| {}).unwrap();
    assert_eq!(everything(&path), before);
}

#[test]
fn no_mailboxes_remove_the_mail_block() {
    let (_dir, path) = setup(MAIL);
    let edit = edit!(Mail, |form| {
        form.mailboxes.clear();
    });
    save_edited(&path, "mail", edit).unwrap();
    assert_eq!(keys(&on_disk(&path)), ["version", "mine", "todo", "other"]);
}

#[test]
fn bad_mail_values_are_nested_field_errors_and_nothing_is_written() {
    let (_dir, path) = setup(MAIL);
    let edit = edit!(Mail, |form| {
        let first = &mut form.mailboxes[0];
        first.port = MARKER.into();
        first.delete_rules[0].older_than_days = MARKER.into();
        first.move_rules[0].folder = "inbox".into();
        first.move_rules.push(MoveRuleForm {
            from: String::new(),
            folder: String::new(),
        });
    });
    let err = save_edited(&path, "mail", edit).unwrap_err();
    assert_no_marker(&err);
    let SaveSettingsError::Invalid { fields } = &err else {
        panic!("expected Invalid, got {err:?}");
    };
    let mut places: Vec<(&str, &[usize])> = fields
        .iter()
        .map(|f| (f.field.as_str(), f.path.as_slice()))
        .collect();
    places.sort();
    assert_eq!(
        places,
        [
            ("mail.mailboxes.deleteRules.olderThanDays", &[0, 0][..]),
            ("mail.mailboxes.moveRules.folder", &[0, 0][..]),
            ("mail.mailboxes.moveRules.folder", &[0, 1][..]),
            ("mail.mailboxes.moveRules.from", &[0, 1][..]),
            ("mail.mailboxes.port", &[0][..]),
        ]
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), MAIL);
}

#[test]
fn a_mail_block_changed_on_disk_is_a_conflict() {
    let (_dir, path) = setup(MAIL);
    let request = request(&read_view(&path).unwrap(), "mail");
    let edited = MAIL.replace("Testowa", "Inna");
    assert_ne!(edited, MAIL);
    fs::write(&path, &edited).unwrap();
    assert_eq!(
        save(&path, &request).unwrap_err(),
        SaveSettingsError::Conflict {
            blocks: vec!["mail".to_string()]
        }
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
}

#[test]
fn an_invalid_mail_block_on_disk_needs_a_confirmation() {
    let text = format!(r#"{{"version":1,"mail":{{"mailboxes":"{MARKER}"}},"todo":{{"limit":3}}}}"#);
    let (_dir, path) = setup(&text);
    let view = read_view(&path).unwrap();
    assert_eq!(view.sections.mail.invalid_blocks, ["mail"]);
    assert!(view.sections.mail.form.mailboxes.is_empty());
    let mut request = request(&view, "mail");
    let err = save(&path, &request).unwrap_err();
    assert_eq!(
        err,
        SaveSettingsError::InvalidOnDisk {
            blocks: vec!["mail".to_string()]
        }
    );
    assert_no_marker(&err);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    request.replace_invalid = true;
    save(&path, &request).unwrap();
    let after = on_disk(&path);
    assert!(after.get("mail").is_none());
    assert_eq!(after["todo"], json!({"limit": 3}));
}

#[test]
fn the_mail_request_deserializes_from_the_ui_shape_and_hides_values_in_debug() {
    let request: SaveRequest = serde_json::from_value(json!({
        "section": {"section": "mail", "form": {"mailboxes": [{
            "label": MARKER,
            "host": MARKER,
            "port": "993",
            "username": MARKER,
            "enabled": true,
            "trashFolder": MARKER,
            "deleteRules": [{"from": MARKER, "olderThanDays": ""}],
            "moveRules": [{"from": MARKER, "folder": MARKER}]
        }]}},
        "fingerprints": {"mail": "absent"},
        "replaceInvalid": false
    }))
    .unwrap();
    assert_eq!(request.section.name(), "mail");
    let SectionInput::Mail(form) = &request.section else {
        panic!("wrong section");
    };
    let first = &form.mailboxes[0];
    let shown = format!(
        "{request:?} {first:?} {:?} {:?}",
        first.delete_rules, first.move_rules
    );
    assert!(!shown.contains(MARKER), "{shown}");
}

/// Fills every field of an empty report form.
fn set_report(form: &mut ReportForm) {
    form.mailbox_host = "mail.example.test".into();
    form.mailbox_username = "anna@example.test".into();
    form.smtp_host = " smtp.example.test ".into();
    form.smtp_port = " 465 ".into();
    form.security = "tls".into();
    form.from = " raport@example.test ".into();
    form.recipients = vec![" lead@example.test ".into(), "team@example.test".into()];
    form.subject = "Dzień {date}".into();
    form.footer = "Anna\nZespół".into();
}

#[test]
fn the_report_section_saves_atomically_reads_back_and_keeps_the_rest() {
    let (dir, path) = setup(MAIL);
    let before = on_disk(&path);
    let edit = edit!(Report, |form| {
        set_report(form);
    });
    let result = save_edited(&path, "report", edit).unwrap();
    let after = on_disk(&path);
    assert_eq!(
        after["report"],
        json!({
            "mailbox": {"host": "mail.example.test", "username": "anna@example.test"},
            "smtpHost": "smtp.example.test",
            "smtpPort": 465,
            "security": "tls",
            "from": "raport@example.test",
            "recipients": ["lead@example.test", "team@example.test"],
            "subject": "Dzień {date}",
            "footer": "Anna\nZespół"
        })
    );
    // Unknown top-level keys and the top-level order stay; a new block goes last.
    let mut order = keys(&before);
    order.push("report".to_string());
    assert_eq!(keys(&after), order);
    for key in keys(&before) {
        assert_eq!(after[&key], before[&key], "{key}");
    }
    // The transient file is gone.
    assert!(!dir.path().join("settings.json.tmp").exists());
    assert_eq!(load_report(&path).unwrap().unwrap().smtp_port, 465);
    let report = &result.view.sections.report;
    assert_eq!(report.form.smtp_port, "465");
    assert_eq!(report.form.from, "raport@example.test");
}

#[test]
fn the_report_view_offers_the_saved_mailboxes() {
    let (_dir, path) = setup(MAIL);
    let view = serde_json::to_value(read_view(&path).unwrap()).unwrap();
    assert_eq!(
        view["sections"]["report"]["mailboxOptions"],
        json!([{
            "host": "mail.example.test",
            "username": "anna@example.test",
            "label": "Testowa"
        }])
    );
    // Only the report block counts for a conflict, not the mailboxes.
    assert_eq!(
        view["sections"]["report"]["fingerprints"],
        json!({"report": "absent"})
    );
    for text in [r#"{"version":1}"#, r#"{"version":1,"mail":"nope"}"#] {
        let (_dir, path) = setup(text);
        let view = read_view(&path).unwrap();
        assert!(view.sections.report.mailbox_options.is_empty(), "{text}");
        assert!(view.sections.report.invalid_blocks.is_empty(), "{text}");
    }
}

#[test]
fn an_emptied_report_form_removes_the_block() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(Report, |form| {
        form.mailbox_host = String::new();
        form.mailbox_username = String::new();
        form.smtp_host = String::new();
        form.smtp_port = String::new();
        form.security = "tls".into();
        form.recipients.clear();
        form.footer = String::new();
    });
    save_edited(&path, "report", edit).unwrap();
    let after = on_disk(&path);
    assert!(after.get("report").is_none());
    assert_eq!(after["mine"], json!([1, 2]));
}

#[test]
fn bad_report_values_are_field_errors_and_nothing_is_written() {
    let (_dir, path) = setup(FILLED);
    let edit = edit!(Report, |form| {
        form.smtp_port = MARKER.into();
        form.subject = format!("{MARKER}\r\nBcc: x@example.test");
        form.recipients.push(MARKER.into());
    });
    let err = save_edited(&path, "report", edit).unwrap_err();
    assert_no_marker(&err);
    let SaveSettingsError::Invalid { fields } = &err else {
        panic!("expected Invalid, got {err:?}");
    };
    let mut places: Vec<(&str, Option<usize>)> =
        fields.iter().map(|f| (f.field.as_str(), f.index)).collect();
    places.sort();
    assert_eq!(
        places,
        [
            ("report.recipients", Some(1)),
            ("report.smtpPort", None),
            ("report.subject", None),
        ]
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), FILLED);
}

#[test]
fn a_report_block_changed_on_disk_is_a_conflict() {
    let (_dir, path) = setup(FILLED);
    let request = request(&read_view(&path).unwrap(), "report");
    let edited = FILLED.replace("lead@example.test", "other@example.test");
    assert_ne!(edited, FILLED);
    fs::write(&path, &edited).unwrap();
    assert_eq!(
        save(&path, &request).unwrap_err(),
        SaveSettingsError::Conflict {
            blocks: vec!["report".to_string()]
        }
    );
    assert_eq!(fs::read_to_string(&path).unwrap(), edited);
}

#[test]
fn an_invalid_report_block_on_disk_needs_a_confirmation() {
    let text = format!(r#"{{"version":1,"report":"{MARKER}","todo":{{"limit":3}}}}"#);
    let (_dir, path) = setup(&text);
    let view = read_view(&path).unwrap();
    assert_eq!(view.sections.report.invalid_blocks, ["report"]);
    let mut request = request(&view, "report");
    let SectionInput::Report(form) = &mut request.section else {
        panic!("wrong section");
    };
    set_report(form);
    let err = save(&path, &request).unwrap_err();
    assert_eq!(
        err,
        SaveSettingsError::InvalidOnDisk {
            blocks: vec!["report".to_string()]
        }
    );
    assert_no_marker(&err);
    assert_eq!(fs::read_to_string(&path).unwrap(), text);
    request.replace_invalid = true;
    save(&path, &request).unwrap();
    assert!(load_report(&path).unwrap().is_some());
    assert_eq!(on_disk(&path)["todo"], json!({"limit": 3}));
}

#[test]
fn the_report_request_deserializes_from_the_ui_shape_and_hides_values_in_debug() {
    let request: SaveRequest = serde_json::from_value(json!({
        "section": {"section": "report", "form": {
            "mailboxHost": MARKER,
            "mailboxUsername": MARKER,
            "smtpHost": MARKER,
            "smtpPort": "587",
            "security": "starttls",
            "from": MARKER,
            "recipients": [MARKER],
            "subject": MARKER,
            "footer": MARKER
        }},
        "fingerprints": {"report": "absent"},
        "replaceInvalid": false
    }))
    .unwrap();
    assert_eq!(request.section.name(), "report");
    assert!(!format!("{request:?}").contains(MARKER));
}
