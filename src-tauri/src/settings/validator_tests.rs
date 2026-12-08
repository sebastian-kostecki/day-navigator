//! The field errors of every block validator: where they point, that all bad
//! fields are reported, and that none repeats the offending value.

use serde_json::{Value, json};

use super::autostart::validate_autostart;
use super::work_time::validate_work_time;
use super::*;

const MARKER: &str = "LEAK-MARKER-SETTINGS";

/// Field path and list index of every error, sorted. Also checks that no error
/// carries the marker (in any case: filter entries are lowercased).
fn places<T>(result: Result<T, Vec<FieldError>>) -> Vec<(String, Option<usize>)> {
    let Err(errors) = result else {
        panic!("expected field errors");
    };
    for error in &errors {
        assert!(!error.message.is_empty());
        let shown = format!("{error:?} {}", serde_json::to_string(error).unwrap());
        assert!(
            !shown.to_lowercase().contains(&MARKER.to_lowercase()),
            "leak: {shown}"
        );
    }
    let mut out: Vec<_> = errors.into_iter().map(|e| (e.field, e.index)).collect();
    out.sort();
    out
}

fn at(field: &str) -> (String, Option<usize>) {
    (field.to_string(), None)
}

fn entry(field: &str, index: usize) -> (String, Option<usize>) {
    (field.to_string(), Some(index))
}

/// Every validator, run on one block, with only its errors kept.
fn all_validators(block: &Value) -> Vec<(&'static str, Result<(), Vec<FieldError>>)> {
    vec![
        ("gitlab", validate_gitlab(block).map(drop)),
        ("github", validate_github(block).map(drop)),
        (
            "gitlabRefresh",
            validate_refresh(block, "gitlabRefresh").map(drop),
        ),
        (
            "githubRefresh",
            validate_refresh(block, "githubRefresh").map(drop),
        ),
        ("gitlabFilter", validate_gitlab_filter(block).map(drop)),
        ("todo", validate_todo(block).map(drop)),
        ("reminders", validate_reminders(block).map(drop)),
        ("workTime", validate_work_time(block).map(drop)),
        ("autostart", validate_autostart(block).map(drop)),
        ("notices", validate_notices(block).map(drop)),
        ("breaks", validate_breaks(block).map(drop)),
        ("issueNotes", validate_issue_notes(block).map(drop)),
        ("mail", validate_mail(block).map(drop)),
        ("report", validate_report(block).map(drop)),
    ]
}

#[test]
fn a_non_object_block_is_one_error_on_the_block_key() {
    for block in [json!(MARKER), json!([MARKER]), json!(5), json!(true)] {
        for (key, result) in all_validators(&block) {
            assert_eq!(places(result), [at(key)], "{key}");
        }
    }
}

#[test]
fn an_unknown_key_is_one_error_on_the_block_key() {
    let block = json!({ MARKER: MARKER, "other": 1 });
    for (key, result) in all_validators(&block) {
        assert_eq!(places(result), [at(key)], "{key}");
    }
}

#[test]
fn a_null_block_is_valid_everywhere() {
    for (key, result) in all_validators(&Value::Null) {
        assert!(result.is_ok(), "{key}");
    }
}

#[test]
fn gitlab_reports_host_and_user_together() {
    let bad = format!("{MARKER} x");
    let block = json!({"host": bad, "user": bad});
    assert_eq!(
        places(validate_gitlab(&block)),
        [at("gitlab.host"), at("gitlab.user")]
    );
    assert_eq!(places(validate_gitlab(&json!({}))), [at("gitlab.host")]);
}

#[test]
fn github_reports_every_bad_entry_with_its_index() {
    let block = json!({"repos": ["octo-org/alpha", MARKER, 5, "octo-org/beta", "a/b/c"]});
    assert_eq!(
        places(validate_github(&block)),
        [
            entry("github.repos", 1),
            entry("github.repos", 2),
            entry("github.repos", 4)
        ]
    );
    for repos in [json!(MARKER), Value::Null] {
        assert_eq!(
            places(validate_github(&json!({ "repos": repos }))),
            [at("github.repos")]
        );
    }
    let mut many: Vec<String> = (0..51).map(|i| format!("octo-org/r{i}")).collect();
    many.push(MARKER.to_string());
    assert_eq!(
        places(validate_github(&json!({ "repos": many }))),
        [at("github.repos"), entry("github.repos", 51)]
    );
}

#[test]
fn refresh_reports_the_minutes_of_its_own_block() {
    for key in ["gitlabRefresh", "githubRefresh"] {
        assert_eq!(
            places(validate_refresh(&json!({"minutes": MARKER}), key)),
            [at(&format!("{key}.minutes"))]
        );
    }
}

#[test]
fn filter_reports_every_bad_field_and_entry() {
    let long = format!("{MARKER}{}", "a".repeat(300));
    let block = json!({
        "projects": {
            "include": ["acme/backend", "acme/api", "acme/web", format!("/{MARKER}")],
            "exclude": MARKER,
        },
        "labels": {
            "include": [long, "ok", format!("{MARKER}\u{7}")],
            "exclude": ["  ", 7],
        },
        "milestones": MARKER,
        "closedDays": MARKER,
    });
    assert_eq!(
        places(validate_gitlab_filter(&block)),
        [
            at("gitlabFilter.closedDays"),
            entry("gitlabFilter.labels.exclude", 0),
            entry("gitlabFilter.labels.exclude", 1),
            entry("gitlabFilter.labels.include", 0),
            entry("gitlabFilter.labels.include", 2),
            at("gitlabFilter.milestones"),
            at("gitlabFilter.projects.exclude"),
            entry("gitlabFilter.projects.include", 3),
        ]
    );
}

#[test]
fn filter_reports_a_dimension_with_an_unknown_key_and_a_long_list() {
    let block = json!({
        "labels": { MARKER: [] },
        "milestones": {"exclude": vec!["m"; 101]},
    });
    assert_eq!(
        places(validate_gitlab_filter(&block)),
        [
            at("gitlabFilter.labels"),
            at("gitlabFilter.milestones.exclude")
        ]
    );
}

#[test]
fn todo_reports_the_limit() {
    for limit in [json!(MARKER), json!(0), json!(21)] {
        assert_eq!(
            places(validate_todo(&json!({ "limit": limit }))),
            [at("todo.limit")]
        );
    }
}

#[test]
fn reminders_report_both_fields() {
    let block = json!({"longRunningHours": MARKER, "notRunningAfter": MARKER});
    assert_eq!(
        places(validate_reminders(&block)),
        [
            at("reminders.longRunningHours"),
            at("reminders.notRunningAfter")
        ]
    );
}

#[test]
fn work_time_reports_both_fields() {
    let block = json!({"holidays": MARKER, "dailyNormHours": MARKER});
    assert_eq!(
        places(validate_work_time(&block)),
        [at("workTime.dailyNormHours"), at("workTime.holidays")]
    );
}

#[test]
fn autostart_reports_enabled() {
    assert_eq!(
        places(validate_autostart(&json!({"enabled": MARKER}))),
        [at("autostart.enabled")]
    );
}

#[test]
fn breaks_report_every_bad_field() {
    let block = json!({"microEveryMinutes": MARKER, "longEvery": 1, "headsUp": MARKER});
    assert_eq!(
        places(validate_breaks(&block)),
        [
            at("breaks.headsUp"),
            at("breaks.longEvery"),
            at("breaks.microEveryMinutes")
        ]
    );
}

const NOTES_FOLDER: &str = "C:\\Notes\\Issues";

fn notes_block(folder: &str, file_name: &str) -> Value {
    json!({"folder": folder, "fileName": file_name})
}

#[test]
fn issue_notes_accept_a_good_block() {
    for (folder, pattern) in [
        (NOTES_FOLDER, "{iid} {title}"),
        ("C:/Notes/Issues", "{iid}"),
        ("D:\\Notes", "{project}-{iid}"),
        ("\\\\invented-server\\notes", "{title}"),
        (NOTES_FOLDER, "Issue {iid} - {project} ({title})"),
    ] {
        let settings = validate_issue_notes(&notes_block(folder, pattern))
            .unwrap()
            .unwrap();
        assert_eq!(settings.folder, PathBuf::from(folder));
        assert_eq!(settings.file_name, pattern);
    }
    assert_eq!(validate_issue_notes(&Value::Null), Ok(None));
    let shown = format!(
        "{:?}",
        validate_issue_notes(&notes_block(NOTES_FOLDER, "{iid}")).unwrap()
    );
    assert!(!shown.contains("C:") && !shown.contains("{iid}"), "{shown}");
}

#[test]
fn issue_notes_refuse_a_bad_folder() {
    for folder in [
        "Notes\\Issues",
        "..\\Notes",
        "C:Notes",
        "C:",
        "\\Notes",
        "\\\\",
        "\\\\?\\C:\\Notes",
        "",
        "   ",
        "C:\\Notes\u{7}",
    ] {
        let block = notes_block(folder, "{iid}");
        assert_eq!(
            places(validate_issue_notes(&block)),
            [at("issueNotes.folder")],
            "{folder:?}"
        );
    }
    let block = json!({"folder": 5, "fileName": "{iid}"});
    assert_eq!(
        places(validate_issue_notes(&block)),
        [at("issueNotes.folder")]
    );
}

#[test]
fn issue_notes_refuse_a_bad_pattern() {
    let too_long = format!("{{iid}}{}", "a".repeat(120));
    let longest = format!("{{iid}}{}", "a".repeat(115));
    assert_eq!(longest.chars().count(), 120);
    assert!(validate_issue_notes(&notes_block(NOTES_FOLDER, &longest)).is_ok());
    for pattern in [
        "",
        "note",
        "{project}",
        "{iid",
        "{unknown} {iid}",
        "{iid} {Title}",
        "{{iid}}",
        "{iid}}",
        "{iid}\\{title}",
        "{iid}/{title}",
        "{iid}: {title}",
        "{iid}*",
        "{iid}?",
        "{iid}\"",
        "{iid}<",
        "{iid}>",
        "{iid}|",
        "{iid}\u{7}",
        "{iid}.md",
        "{iid} {title}.MD",
        too_long.as_str(),
    ] {
        let block = notes_block(NOTES_FOLDER, pattern);
        assert_eq!(
            places(validate_issue_notes(&block)),
            [at("issueNotes.fileName")],
            "{pattern:?}"
        );
    }
    let block = json!({"folder": NOTES_FOLDER, "fileName": 5});
    assert_eq!(
        places(validate_issue_notes(&block)),
        [at("issueNotes.fileName")]
    );
}

#[test]
fn issue_notes_with_exactly_one_field_missing_or_empty_report_that_field() {
    assert_eq!(
        places(validate_issue_notes(&json!({"folder": NOTES_FOLDER}))),
        [at("issueNotes.fileName")]
    );
    assert_eq!(
        places(validate_issue_notes(&json!({"fileName": "{iid}"}))),
        [at("issueNotes.folder")]
    );
    assert_eq!(
        places(validate_issue_notes(&notes_block("", "{iid}"))),
        [at("issueNotes.folder")]
    );
    assert_eq!(
        places(validate_issue_notes(&notes_block(NOTES_FOLDER, ""))),
        [at("issueNotes.fileName")]
    );
}

#[test]
fn issue_notes_report_both_fields_together_and_never_a_value() {
    let block = notes_block(MARKER, &format!("{MARKER}{{nope}}"));
    assert_eq!(
        places(validate_issue_notes(&block)),
        [at("issueNotes.fileName"), at("issueNotes.folder")]
    );
}

#[test]
fn notices_report_every_field() {
    let block = json!({"newAssignments": MARKER, "sourceProblems": 0, "daySummary": [MARKER]});
    assert_eq!(
        places(validate_notices(&block)),
        [
            at("notices.daySummary"),
            at("notices.newAssignments"),
            at("notices.sourceProblems")
        ]
    );
}

fn report_json() -> Value {
    json!({
        "mailbox": {"host": "imap.example.test", "username": "anna@example.test"},
        "smtpHost": "smtp.example.test",
        "smtpPort": 587,
        "security": "starttls",
        "from": null,
        "recipients": ["lead@example.test"],
        "subject": "Raport: {date}",
        "footer": "Anna\nZespół"
    })
}

/// A valid `report` block with `key` set to `value`.
fn report_with(key: &str, value: Value) -> Value {
    let mut block = report_json();
    block[key] = value;
    block
}

#[test]
fn report_accepts_a_full_block() {
    let settings = validate_report(&report_json()).unwrap().unwrap();
    assert_eq!(settings.mailbox_host, "imap.example.test");
    assert_eq!(settings.mailbox_username, "anna@example.test");
    assert_eq!(settings.smtp_host, "smtp.example.test");
    assert_eq!(settings.smtp_port, 587);
    assert_eq!(settings.security, SmtpSecurity::Starttls);
    assert_eq!(settings.from, None);
    assert_eq!(settings.recipients, ["lead@example.test"]);
    assert_eq!(settings.subject, "Raport: {date}");
    assert_eq!(settings.footer, "Anna\nZespół");
    let shown = format!("{settings:?}");
    assert!(
        !shown.contains("example") && !shown.contains("Anna"),
        "{shown}"
    );
    assert_eq!(validate_report(&Value::Null), Ok(None));
}

#[test]
fn report_accepts_the_edges_of_every_field() {
    // 64 before the `@` and labels of at most 63 after it.
    let domain = |last| format!("{0}.{0}.{1}", "b".repeat(63), "c".repeat(last));
    let longest_address = format!("{}@{}", "a".repeat(64), domain(61));
    assert_eq!(longest_address.chars().count(), 254);
    let twenty: Vec<String> = (0..20).map(|i| format!("r{i}@example.test")).collect();
    for (key, value) in [
        ("smtpPort", json!(1)),
        ("smtpPort", json!(65_535)),
        ("security", json!("tls")),
        ("from", json!("raport@example.test")),
        ("from", json!(longest_address)),
        ("recipients", json!(twenty)),
        ("subject", json!("x")),
        ("subject", json!("ż".repeat(200))),
        ("subject", json!("{date} / {date}")),
        ("footer", json!("ż".repeat(1000))),
        ("footer", json!("")),
        ("footer", Value::Null),
    ] {
        let block = report_with(key, value.clone());
        assert!(validate_report(&block).is_ok(), "{key} {value}");
    }
}

#[test]
fn report_refuses_each_bad_field() {
    let domain = format!("{0}.{0}.{1}", "b".repeat(63), "c".repeat(62));
    let long_address = format!("{}@{domain}", "a".repeat(64));
    assert_eq!(long_address.chars().count(), 255);
    let marked = format!("{MARKER}@example.test");
    for (key, value) in [
        ("mailbox", Value::Null),
        ("mailbox", json!(MARKER)),
        ("mailbox", json!({"host": "imap.example.test"})),
        ("mailbox", json!({"host": "", "username": MARKER})),
        ("mailbox", json!({"host": MARKER, "username": "  "})),
        (
            "mailbox",
            json!({"host": MARKER, "username": "anna", MARKER: 1}),
        ),
        ("smtpHost", Value::Null),
        ("smtpHost", json!("")),
        ("smtpHost", json!(format!("smtp://{MARKER}"))),
        ("smtpHost", json!(format!("{MARKER}:587"))),
        ("smtpPort", Value::Null),
        ("smtpPort", json!(0)),
        ("smtpPort", json!(65_536)),
        ("smtpPort", json!(-1)),
        ("smtpPort", json!(587.5)),
        ("smtpPort", json!("587")),
        ("security", Value::Null),
        ("security", json!("none")),
        ("security", json!("TLS")),
        ("security", json!(MARKER)),
        ("from", json!("")),
        ("from", json!(5)),
        ("from", json!(MARKER)),
        ("from", json!(format!("{marked}\r\nBcc: x@example.test"))),
        ("from", json!(format!("{marked}\n"))),
        ("from", json!(format!("{MARKER}@a@example.test"))),
        ("from", json!(format!("{MARKER} x@example.test"))),
        ("from", json!(long_address)),
        ("from", json!(format!("{marked};"))),
        ("subject", Value::Null),
        ("subject", json!("")),
        ("subject", json!("   ")),
        ("subject", json!(5)),
        ("subject", json!("ż".repeat(201))),
        ("subject", json!(format!("{MARKER}\r\nBcc: x@example.test"))),
        ("subject", json!(format!("{MARKER}\r"))),
        ("subject", json!(format!("{MARKER}\n"))),
        ("subject", json!(format!("{MARKER} {{user}}"))),
        ("subject", json!(format!("{MARKER} {{Date}}"))),
        ("subject", json!(format!("{MARKER} {{date"))),
        ("subject", json!(format!("{MARKER} {{date}}}}"))),
        ("footer", json!(5)),
        ("footer", json!("ż".repeat(1001))),
    ] {
        let block = report_with(key, value.clone());
        assert_eq!(
            places(validate_report(&block)),
            [at(&format!("report.{key}"))],
            "{key} {value}"
        );
    }
}

#[test]
fn report_needs_a_from_when_the_username_is_not_an_address() {
    let mut block = report_with(
        "mailbox",
        json!({"host": "imap.example.test", "username": MARKER}),
    );
    assert_eq!(places(validate_report(&block)), [at("report.from")]);
    block["from"] = json!("raport@example.test");
    assert!(validate_report(&block).is_ok());
}

#[test]
fn report_checks_the_recipient_list() {
    for recipients in [
        Value::Null,
        json!([]),
        json!(MARKER),
        json!(
            (0..21)
                .map(|i| format!("r{i}@example.test"))
                .collect::<Vec<_>>()
        ),
    ] {
        let block = report_with("recipients", recipients.clone());
        assert_eq!(
            places(validate_report(&block)),
            [at("report.recipients")],
            "{recipients}"
        );
    }
    let block = report_with(
        "recipients",
        json!([
            "lead@example.test",
            MARKER,
            "@example.test",
            format!("{MARKER}@"),
            format!("{MARKER} @example.test"),
            5,
            "LEAD@Example.Test",
        ]),
    );
    let bad: Vec<_> = (1..7).map(|i| entry("report.recipients", i)).collect();
    assert_eq!(places(validate_report(&block)), bad);
}

#[test]
fn report_reports_every_bad_field_together() {
    assert_eq!(
        places(validate_report(&json!({}))),
        [
            at("report.mailbox"),
            at("report.recipients"),
            at("report.security"),
            at("report.smtpHost"),
            at("report.smtpPort"),
            at("report.subject"),
        ]
    );
}

#[test]
fn the_report_loader_reads_only_its_block() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    assert_eq!(load_report(&path), Ok(None));
    for text in [r#"{"version":1}"#, r#"{"version":1,"report":null}"#] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(load_report(&path), Ok(None), "{text}");
    }
    let file = json!({"version": 1, "todo": "nope", "report": report_json()});
    let mut bytes = vec![0xEF, 0xBB, 0xBF];
    bytes.extend_from_slice(file.to_string().as_bytes());
    std::fs::write(&path, bytes).unwrap();
    assert!(load_report(&path).unwrap().is_some());
    for text in [
        "{ not json",
        r#"{"report":null}"#,
        r#"{"version":2}"#,
        r#"{"version":1,"report":"nope"}"#,
    ] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(load_report(&path), Err(ReportSettingsInvalid), "{text}");
    }
    // A directory where the file should be: unreadable, not "missing".
    assert_eq!(load_report(dir.path()), Err(ReportSettingsInvalid));
}

#[test]
fn field_error_serializes_in_camel_case() {
    let error = FieldError::at("github.repos", 2, "Zła pozycja.");
    assert_eq!(
        serde_json::to_value(&error).unwrap(),
        json!({"field": "github.repos", "index": 2, "message": "Zła pozycja."})
    );
}
