//! Rules of the day report on invented days and data.

use std::collections::{BTreeSet, HashMap};
use std::fs;

use chrono::{NaiveDate, NaiveDateTime};

use super::*;
use crate::events::ItemSource;
use crate::gitlab::ItemKind;
use crate::own_tasks::OwnTaskInput;
use crate::settings::SmtpSecurity;
use crate::space::Space;
use crate::store::schema;
use crate::todo::{TodoItem, TodoList};

fn day() -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, 3).unwrap()
}

fn at(h: u32) -> NaiveDateTime {
    day().and_hms_opt(h, 0, 0).unwrap()
}

fn item(id: i64, ticked: bool, entry: TodoEntry) -> TodoItem {
    TodoItem {
        id,
        picked_on: "2026-11-03".into(),
        carried_over: false,
        ticked,
        picked_at: "2026-11-03T08:00:00".into(),
        entry,
    }
}

fn own_entry(task_id: i64, space: Space, title: &str) -> TodoEntry {
    TodoEntry::Own {
        task_id,
        space,
        title: title.into(),
    }
}

fn gitlab_entry(reference: &str, title: &str, url: &str, closed: bool) -> TodoEntry {
    TodoEntry::Gitlab {
        item_kind: ItemKind::Issue,
        reference: reference.into(),
        title: title.into(),
        web_url: Some(url.into()),
        closed_in_source: closed,
        linked: false,
    }
}

fn github_entry(reference: &str, title: &str, url: &str) -> TodoEntry {
    TodoEntry::Github {
        reference: reference.into(),
        title: title.into(),
        web_url: Some(url.into()),
        closed_in_source: false,
    }
}

fn list_of(items: Vec<TodoItem>) -> TodoList {
    TodoList {
        day: "2026-11-03".into(),
        limit: Some(5),
        limit_error: None,
        open_count: items.iter().filter(|i| !i.ticked).count() as u32,
        items,
    }
}

fn row(todo_id: i64, title: &str, status: RowStatus) -> ReportRow {
    ReportRow {
        todo_id,
        source: ItemSource::Own,
        reference: None,
        title: title.into(),
        web_url: None,
        note: None,
        status,
    }
}

fn report_settings() -> ReportSettings {
    ReportSettings {
        mailbox_host: "imap.example.test".into(),
        mailbox_username: "anna@example.test".into(),
        smtp_host: "smtp.example.test".into(),
        smtp_port: 587,
        security: SmtpSecurity::Starttls,
        from: None,
        recipients: vec!["lead@example.test".into()],
        subject: "Raport: {date}".into(),
        footer: "Anna\nZespół".into(),
    }
}

fn ids(ids: &[i64]) -> BTreeSet<i64> {
    ids.iter().copied().collect()
}

/// The part of the HTML under one section heading, up to the next one.
fn section<'a>(html: &'a str, heading: &str) -> &'a str {
    let start = html.find(&format!(">{heading}</h2>")).unwrap();
    let rest = &html[start..];
    &rest[..rest.find("<h2 ").unwrap_or(rest.len())]
}

#[test]
fn private_own_tasks_are_dropped_and_list_order_is_kept() {
    let list = list_of(vec![
        item(
            3,
            false,
            github_entry("octo-test/alpha#1", "Trzecia", "https://example.test/1"),
        ),
        item(1, false, own_entry(10, Space::Private, "Prywatna")),
        item(2, true, own_entry(11, Space::Work, "Druga")),
    ]);
    let notes = HashMap::from([(10, "tajne".to_string())]);
    let rows = candidates(&list, &notes);
    assert_eq!(
        rows.iter().map(|r| r.todo_id).collect::<Vec<_>>(),
        vec![3, 2]
    );
    assert!(
        rows.iter()
            .all(|r| r.title != "Prywatna" && r.note.is_none())
    );
}

#[test]
fn status_follows_the_tick_and_who_ticked() {
    let url = "https://example.test/1";
    let list = list_of(vec![
        item(1, false, gitlab_entry("g/p#1", "a", url, false)),
        item(2, true, gitlab_entry("g/p#2", "b", url, false)),
        item(3, true, gitlab_entry("g/p#3", "c", url, true)),
    ]);
    let statuses: Vec<_> = candidates(&list, &HashMap::new())
        .iter()
        .map(|r| r.status)
        .collect();
    assert_eq!(
        statuses,
        vec![RowStatus::Open, RowStatus::Done, RowStatus::ClosedInSource]
    );
}

#[test]
fn a_note_only_for_own_tasks_and_a_blank_note_is_omitted() {
    let list = list_of(vec![
        item(1, false, own_entry(7, Space::Work, "z notatką")),
        item(2, false, own_entry(8, Space::Work, "pusta")),
        // The todo id equals an own task id that has a note.
        item(
            7,
            false,
            gitlab_entry("g/p#1", "x", "https://example.test/1", false),
        ),
    ]);
    let notes = HashMap::from([(7, "linia 1\nlinia 2".to_string()), (8, " \n ".to_string())]);
    let rows = candidates(&list, &notes);
    assert_eq!(rows[0].note.as_deref(), Some("linia 1\nlinia 2"));
    assert_eq!(rows[1].note, None);
    assert_eq!(rows[2].note, None);
}

#[test]
fn today_follows_the_selection_and_next_holds_every_open_row() {
    let rows = vec![
        row(1, "otwarta-zaznaczona", RowStatus::Open),
        row(2, "otwarta-pominieta", RowStatus::Open),
        row(3, "zrobiona", RowStatus::Done),
        row(4, "zrodlo", RowStatus::ClosedInSource),
    ];
    let mail = compose(day(), &rows, &ids(&[1, 3, 4]), &report_settings()).unwrap();
    let today = section(&mail.html, "Dziś");
    let next = section(&mail.html, "Dalej");
    for title in ["otwarta-zaznaczona", "zrobiona", "zrodlo"] {
        assert!(today.contains(title), "{title}");
    }
    assert!(!today.contains("otwarta-pominieta"));
    assert!(today.contains("W toku"));
    // Closed in the source reads as done, in both parts of the mail.
    assert_eq!(today.matches("Zrobione").count(), 2);
    assert!(!mail.html.contains("Zamknięte") && !mail.text.contains("Zamknięte"));
    assert!(next.contains("otwarta-zaznaczona") && next.contains("otwarta-pominieta"));
    assert!(!next.contains("zrobiona") && !next.contains("zrodlo"));
    assert_eq!((mail.done_count, mail.next_count), (2, 2));
}

#[test]
fn the_summary_and_the_section_counts_add_up() {
    let rows = vec![
        row(1, "otwarta-zaznaczona", RowStatus::Open),
        row(2, "otwarta-pominieta", RowStatus::Open),
        row(3, "zrobiona", RowStatus::Done),
        row(4, "zrodlo", RowStatus::ClosedInSource),
    ];
    let mail = compose(day(), &rows, &ids(&[1, 3, 4]), &report_settings()).unwrap();
    assert!(mail.html.contains(">2 zrobione</b> · "));
    assert!(mail.html.contains(">1 w toku</b> · 2 dalej</p>"));
    assert!(section(&mail.html, "Dziś").contains(">3 pozycje</td>"));
    assert!(section(&mail.html, "Dalej").contains(">2 pozycje</td>"));
    // Status is told by a marker too, not by colour alone.
    assert!(section(&mail.html, "Dziś").contains("●</span> Zrobione"));
    assert!(section(&mail.html, "Dziś").contains("○</span> W toku"));
}

#[test]
fn section_counts_use_the_polish_plural() {
    for (count, expected) in [
        (1, "1 pozycja"),
        (3, "3 pozycje"),
        (5, "5 pozycji"),
        (12, "12 pozycji"),
        (22, "22 pozycje"),
    ] {
        let rows: Vec<ReportRow> = (1..=count)
            .map(|id| row(id, "t", RowStatus::Done))
            .collect();
        let selected: Vec<i64> = (1..=count).collect();
        let mail = compose(day(), &rows, &ids(&selected), &report_settings()).unwrap();
        assert!(
            section(&mail.html, "Dziś").contains(&format!(">{expected}</td>")),
            "{expected}"
        );
    }
}

#[test]
fn an_empty_section_says_so() {
    let rows = vec![row(1, "zrobiona", RowStatus::Done)];
    let mail = compose(day(), &rows, &ids(&[1]), &report_settings()).unwrap();
    assert!(section(&mail.html, "Dalej").contains("Brak pozycji."));
    assert!(mail.text.contains("Dalej\nBrak pozycji.\n"));
}

#[test]
fn an_unknown_id_is_stale_and_two_empty_sections_are_empty() {
    let rows = vec![row(1, "zrobiona", RowStatus::Done)];
    assert!(matches!(
        compose(day(), &rows, &ids(&[1, 99]), &report_settings()),
        Err(ReportError::StaleSelection)
    ));
    assert!(matches!(
        compose(day(), &rows, &ids(&[]), &report_settings()),
        Err(ReportError::Empty)
    ));
    assert!(matches!(
        compose(day(), &[], &ids(&[]), &report_settings()),
        Err(ReportError::Empty)
    ));
}

#[test]
fn html_escapes_title_reference_note_url_and_footer() {
    let rows = vec![ReportRow {
        reference: Some("<ref>&".into()),
        web_url: Some("https://example.test/?a=\"b\"".into()),
        note: Some("<script>\n'x'".into()),
        ..row(1, "<b>t</b>", RowStatus::Open)
    }];
    let settings = ReportSettings {
        footer: "<i>stopka</i>\n&".into(),
        ..report_settings()
    };
    let html = compose(day(), &rows, &ids(&[1]), &settings).unwrap().html;
    for raw in ["<ref>", "<b>", "<script>", "<i>", "\"b\""] {
        assert!(!html.contains(raw), "unescaped {raw}");
    }
    assert!(html.contains("&lt;ref&gt;&amp;</span> <a href="));
    assert!(html.contains("href=\"https://example.test/?a=&quot;b&quot;\""));
    assert!(html.contains("&lt;b&gt;t&lt;/b&gt;</a>"));
    assert!(html.contains(">&lt;script&gt;<br>&#39;x&#39;</div>"));
    assert!(html.contains(">&lt;i&gt;stopka&lt;/i&gt;<br>&amp;</p>"));
}

#[test]
fn a_url_that_is_not_https_is_not_linked_or_printed() {
    for url in [
        "http://example.test/1",
        "javascript:alert(1)",
        "obsidian://open",
    ] {
        let rows = vec![ReportRow {
            web_url: Some(url.into()),
            ..row(1, "tytul", RowStatus::Open)
        }];
        let mail = compose(day(), &rows, &ids(&[]), &report_settings()).unwrap();
        assert!(!mail.html.contains("<a "), "{url}");
        assert!(
            !mail.html.contains(url) && !mail.text.contains(url),
            "{url}"
        );
        assert!(mail.html.contains("tytul"));
    }
}

#[test]
fn the_subject_and_heading_carry_the_date() {
    let rows = vec![row(1, "t", RowStatus::Open)];
    let settings = ReportSettings {
        subject: "Dzień {date} ({date})".into(),
        ..report_settings()
    };
    let mail = compose(day(), &rows, &ids(&[]), &settings).unwrap();
    assert_eq!(mail.subject, "Dzień 03.11.2026 (03.11.2026)");
    assert!(mail.html.contains(">Wtorek, 3 listopada 2026</h1>"));
    assert!(mail.text.starts_with("Raport: 03.11.2026\n"));
}

#[test]
fn the_text_part_mirrors_the_html_order() {
    let rows = vec![
        ReportRow {
            reference: Some("g/p#1".into()),
            web_url: Some("https://example.test/1".into()),
            ..row(1, "pierwsza", RowStatus::Open)
        },
        ReportRow {
            note: Some("linia 1\nlinia 2".into()),
            ..row(2, "druga", RowStatus::Done)
        },
    ];
    let mail = compose(day(), &rows, &ids(&[1, 2]), &report_settings()).unwrap();
    assert_eq!(
        mail.text,
        "Raport: 03.11.2026\n\
         \nDziś\n\
         1. g/p#1 pierwsza (W toku)\n   https://example.test/1\n\
         2. druga (Zrobione)\n   linia 1\n   linia 2\n\
         \nDalej\n\
         1. g/p#1 pierwsza\n   https://example.test/1\n\
         \nAnna\nZespół\n"
    );
    let order = [
        "Raport dnia",
        "Dziś",
        "pierwsza",
        "druga",
        "linia 2",
        "Dalej",
        "pierwsza",
        "Anna",
    ];
    let mut from = 0;
    for part in order {
        from += mail.html[from..].find(part).expect(part) + part.len();
    }
}

#[test]
fn preview_reads_the_list_the_notes_and_the_block() {
    let tmp = tempfile::tempdir().unwrap();
    let mut store = Store::open(&tmp.path().join("data"), schema::MIGRATIONS, day()).unwrap();
    for (space, title) in [(Space::Work, "praca"), (Space::Private, "prywatne")] {
        let input = OwnTaskInput {
            space,
            title: title.into(),
            note: "linia 1\nlinia 2".into(),
            due: None,
            priority: None,
        };
        let id = own_tasks::add(&mut store, &input, at(7)).unwrap().id;
        todo::add_own(&mut store, id, day(), at(8), Ok(5)).unwrap();
    }
    let path = tmp.path().join("settings.json");
    assert!(matches!(
        preview(&mut store, Some(&path), at(9)),
        Err(ReportError::NotConfigured)
    ));
    fs::write(&path, r#"{"version":1,"report":{}}"#).unwrap();
    assert!(matches!(
        preview(&mut store, Some(&path), at(9)),
        Err(ReportError::SettingsInvalid)
    ));
    fs::write(
        &path,
        r#"{"version":1,"report":{
            "mailbox":{"host":"imap.example.test","username":"anna@example.test"},
            "smtpHost":"smtp.example.test","smtpPort":587,"security":"starttls",
            "from":null,"recipients":["lead@example.test"],
            "subject":"Raport: {date}","footer":"Anna"}}"#,
    )
    .unwrap();
    let preview = preview(&mut store, Some(&path), at(9)).unwrap();
    assert_eq!(preview.day, "2026-11-03");
    assert_eq!(preview.subject, "Raport: 03.11.2026");
    assert_eq!(preview.recipients_count, 1);
    assert_eq!(preview.footer, "Anna");
    assert_eq!(preview.last_sent_at, None);
    assert_eq!(preview.rows.len(), 1);
    assert_eq!(preview.rows[0].title, "praca");
    assert_eq!(preview.rows[0].note.as_deref(), Some("linia 1\nlinia 2"));
    let json = serde_json::to_value(&preview).unwrap();
    assert_eq!(json["rows"][0]["source"], "own");
    assert_eq!(json["rows"][0]["status"], "open");
    assert!(json["rows"][0]["todoId"].is_i64());
}
