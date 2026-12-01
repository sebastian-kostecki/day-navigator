//! Event records against a real store with the production migrations.

mod common;

use chrono::{NaiveDate, NaiveDateTime};
use common::test_store_dir;
use day_navigator_lib::events::{
    EventItem, EventView, ItemSource, NewEvent, Subject, list_today, record,
};
use day_navigator_lib::gitlab::ItemKind;
use day_navigator_lib::health::SourceId;
use day_navigator_lib::store::{Store, StoreError, schema};

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).unwrap()
}

fn at(d: u32, h: u32, m: u32) -> NaiveDateTime {
    day(d).and_hms_opt(h, m, 0).unwrap()
}

fn open(dir: &std::path::Path) -> Store {
    Store::open(dir, schema::MIGRATIONS, day(23)).unwrap()
}

fn assigned() -> NewEvent {
    NewEvent::Assigned {
        item_kind: ItemKind::MergeRequest,
        reference: "acme/web!421".to_string(),
        title: "Wymyślony tytuł".to_string(),
    }
}

fn ticked() -> NewEvent {
    NewEvent::Ticked(Subject {
        source: ItemSource::Github,
        reference: Some("octo/demo#12".to_string()),
        title: "Wymyślony tytuł".to_string(),
    })
}

fn scalar(store: &Store, sql: &'static str) -> i64 {
    store
        .read::<_, StoreError>(|c| Ok(c.query_row(sql, [], |r| r.get(0))?))
        .unwrap()
}

fn count(store: &Store) -> i64 {
    scalar(store, "SELECT count(*) FROM events")
}

fn title_of(item: &EventItem) -> String {
    match &item.event {
        EventView::Assigned { title, .. } => title.clone(),
        EventView::Ticked(s) | EventView::Removed(s) | EventView::ClosedInSource(s) => {
            s.title.clone()
        }
        other => panic!("no title: {other:?}"),
    }
}

#[test]
fn upgrade_from_v9_keeps_rows_and_reaches_latest() {
    let (_tmp, dir) = test_store_dir();
    let before = schema::MIGRATIONS
        .iter()
        .position(|m| m.sql.contains("CREATE TABLE events"))
        .expect("the events migration");
    assert_eq!(before, 9);
    {
        let mut old = Store::open(&dir, &schema::MIGRATIONS[..before], day(23)).unwrap();
        old.write::<_, StoreError>(|tx| {
            tx.execute_batch(
                "INSERT INTO assignment_accounts(account, seeded_at_ms) \
                 VALUES ('invented-account-a', 1000); \
                 INSERT INTO seen_assignments(account, kind, item_id, first_seen_ms, last_seen_ms) \
                 VALUES ('invented-account-a', 'issue', 1, 1000, 1000); \
                 INSERT INTO todo_items(source, gitlab_kind, gitlab_ref, gitlab_title, \
                                        gitlab_url, gitlab_account, picked_on, picked_at) \
                 VALUES ('gitlab', 'issue', 'acme/web#1', 'Wymyślony tytuł', \
                         'https://example.invalid/1', 'invented-account-a', \
                         '2026-11-23', '2026-11-23T08:00:00');",
            )?;
            Ok(())
        })
        .unwrap();
    }
    let store = open(&dir);
    assert_eq!(
        scalar(&store, "PRAGMA user_version"),
        schema::MIGRATIONS.len() as i64
    );
    assert_eq!(scalar(&store, "SELECT count(*) FROM seen_assignments"), 1);
    assert_eq!(scalar(&store, "SELECT count(*) FROM todo_items"), 1);
    assert_eq!(count(&store), 0);
}

#[test]
fn upgrade_to_the_autostart_source_keeps_rows_and_accepts_the_new_source() {
    let (_tmp, dir) = test_store_dir();
    // Found by content, never by number: a renumbering needs no change here.
    let pos = schema::MIGRATIONS
        .iter()
        .position(|m| m.sql.contains("CREATE TABLE events_new"))
        .expect("the events rebuild migration");
    let autostart_error = || NewEvent::SourceError {
        source: SourceId::Autostart,
        label: "Wymyślony autostart".to_string(),
        error_kind: "Busy".to_string(),
    };
    let rows_before = {
        let mut old = Store::open(&dir, &schema::MIGRATIONS[..pos], day(23)).unwrap();
        let events = [
            ticked(),
            NewEvent::SourceError {
                source: SourceId::Reminders,
                label: "Wymyślone przypomnienia".to_string(),
                error_kind: "Busy".to_string(),
            },
        ];
        record(&mut old, day(23), at(23, 8, 0), &events).unwrap();
        assert_eq!(count(&old), 2);
        // The old CHECK refuses the new source.
        assert!(record(&mut old, day(23), at(23, 8, 1), &[autostart_error()]).is_err());
        assert_eq!(count(&old), 2);
        list_today(&old, day(23)).unwrap()
    };
    assert_eq!(rows_before.events.len(), 2);

    let mut store = open(&dir);
    assert_eq!(
        scalar(&store, "PRAGMA user_version"),
        schema::MIGRATIONS.len() as i64
    );
    assert_eq!(count(&store), 2);
    let rows_after = list_today(&store, day(23)).unwrap();
    assert_eq!(rows_after.events.len(), 2);
    for (before, after) in rows_before.events.iter().zip(&rows_after.events) {
        assert_eq!(before.id, after.id);
        assert_eq!(before.at, after.at);
        assert_eq!(before.event, after.event);
    }

    // The new source now records.
    record(&mut store, day(23), at(23, 8, 2), &[autostart_error()]).unwrap();
    assert_eq!(count(&store), 3);

    // The other CHECKs still hold.
    let bad_source = store.write::<_, StoreError>(|tx| {
        tx.execute(
            "INSERT INTO events (at, kind, source_id) \
             VALUES ('2026-11-23T08:03:00', 'sourceError', 'bogus')",
            [],
        )?;
        Ok(())
    });
    assert!(bad_source.is_err());
    let bad_kind = store.write::<_, StoreError>(|tx| {
        tx.execute(
            "INSERT INTO events (at, kind) VALUES ('2026-11-23T08:03:00', 'bogus')",
            [],
        )?;
        Ok(())
    });
    assert!(bad_kind.is_err());
    assert_eq!(count(&store), 3);
}

/// M-3 wave 2: S-02's `days_off.kind` is v12 and S-04's events rebuild is v13;
/// a v11 database runs both, in that order, and keeps its rows.
#[test]
fn a_v11_database_upgrades_through_the_day_off_kind_then_the_events_rebuild() {
    let (_tmp, dir) = test_store_dir();
    let position = |needle: &str| {
        schema::MIGRATIONS
            .iter()
            .position(|m| m.sql.contains(needle))
            .expect(needle)
    };
    let kind = position("ALTER TABLE days_off ADD COLUMN kind");
    let rebuild = position("CREATE TABLE events_new");
    assert_eq!(schema::MIGRATIONS[kind].version, 12);
    assert_eq!(schema::MIGRATIONS[rebuild].version, 13);
    {
        let mut old = Store::open(&dir, &schema::MIGRATIONS[..kind], day(23)).unwrap();
        assert_eq!(scalar(&old, "PRAGMA user_version"), 11);
        old.write::<_, StoreError>(|tx| {
            tx.execute(
                "INSERT INTO days_off(day, created_at_ms) VALUES ('2026-11-12', 1000)",
                [],
            )?;
            Ok(())
        })
        .unwrap();
        record(&mut old, day(23), at(23, 8, 0), &[ticked()]).unwrap();
    }

    let mut store = open(&dir);
    assert_eq!(
        scalar(&store, "PRAGMA user_version"),
        schema::MIGRATIONS.len() as i64
    );
    assert_eq!(
        scalar(&store, "SELECT count(*) FROM days_off WHERE kind = 'full'"),
        1
    );
    assert_eq!(count(&store), 1);
    // Both new values are accepted after the upgrade.
    store
        .write::<_, StoreError>(|tx| {
            tx.execute(
                "INSERT INTO days_off(day, created_at_ms, kind) VALUES ('2026-11-13', 2000, 'half')",
                [],
            )?;
            Ok(())
        })
        .unwrap();
    let autostart_error = NewEvent::SourceError {
        source: SourceId::Autostart,
        label: "Wymyślony autostart".to_string(),
        error_kind: "Busy".to_string(),
    };
    record(&mut store, day(23), at(23, 8, 1), &[autostart_error]).unwrap();
    assert_eq!(count(&store), 2);
}

/// Change `focus-bloker`: v17 rebuilds `events` for the four break kinds and the
/// `breaks` source. A v16 database keeps its rows and accepts both.
#[test]
fn upgrade_to_the_break_events_keeps_rows_and_accepts_the_new_values() {
    let (_tmp, dir) = test_store_dir();
    let pos = schema::MIGRATIONS
        .iter()
        .position(|m| m.sql.contains("CREATE TABLE events_v17"))
        .expect("the break events migration");
    assert_eq!(schema::MIGRATIONS[pos].version, 17);
    let breaks_error = || NewEvent::SourceError {
        source: SourceId::Breaks,
        label: "Wymyślone przerwy".to_string(),
        error_kind: "SettingsInvalid".to_string(),
    };
    let rows_before = {
        let mut old = Store::open(&dir, &schema::MIGRATIONS[..pos], day(23)).unwrap();
        assert_eq!(scalar(&old, "PRAGMA user_version"), 16);
        record(
            &mut old,
            day(23),
            at(23, 8, 0),
            &[ticked(), NewEvent::WorkStarted],
        )
        .unwrap();
        // The old CHECKs refuse both new values.
        assert!(record(&mut old, day(23), at(23, 8, 1), &[breaks_error()]).is_err());
        assert!(record(&mut old, day(23), at(23, 8, 1), &[NewEvent::MicroBreakDone]).is_err());
        assert_eq!(count(&old), 2);
        list_today(&old, day(23)).unwrap()
    };

    let mut store = open(&dir);
    assert_eq!(
        scalar(&store, "PRAGMA user_version"),
        schema::MIGRATIONS.len() as i64
    );
    let rows_after = list_today(&store, day(23)).unwrap();
    assert_eq!(rows_after.events, rows_before.events);

    let breaks = [
        NewEvent::MicroBreakDone,
        NewEvent::LongBreakDone,
        NewEvent::MicroBreakSkipped,
        NewEvent::LongBreakSkipped,
        breaks_error(),
    ];
    record(&mut store, day(23), at(23, 9, 0), &breaks).unwrap();
    assert_eq!(count(&store), 7);
    let log = list_today(&store, day(23)).unwrap();
    let views: Vec<&EventView> = log.events.iter().take(5).map(|e| &e.event).collect();
    assert_eq!(
        views,
        [
            &EventView::SourceError {
                source_id: SourceId::Breaks,
                label: "Wymyślone przerwy".to_string(),
                reason: "nieprawidłowe ustawienia".to_string(),
            },
            &EventView::LongBreakSkipped,
            &EventView::MicroBreakSkipped,
            &EventView::LongBreakDone,
            &EventView::MicroBreakDone,
        ]
    );

    // The other CHECKs still hold.
    let bad_kind = store.write::<_, StoreError>(|tx| {
        tx.execute(
            "INSERT INTO events (at, kind) VALUES ('2026-11-23T08:03:00', 'bogus')",
            [],
        )?;
        Ok(())
    });
    assert!(bad_kind.is_err());
    assert_eq!(count(&store), 7);
}

/// Change `email-management`: v18 rebuilds `events` for the `mail_run` kind and
/// the `mail` source. A v17 database keeps its rows and accepts both.
#[test]
fn store_v18_upgrade_keeps_events_and_reads_a_mail_run_back() {
    let (_tmp, dir) = test_store_dir();
    let pos = schema::MIGRATIONS
        .iter()
        .position(|m| m.sql.contains("CREATE TABLE events_v18"))
        .expect("the mail events migration");
    assert_eq!(schema::MIGRATIONS[pos].version, 18);
    let mail_run = || NewEvent::MailRun {
        trashed: 30,
        moved: 12,
        failed_mailboxes: 1,
    };
    let mail_error = || NewEvent::SourceError {
        source: SourceId::Mail,
        label: "Poczta".to_string(),
        error_kind: "Auth".to_string(),
    };
    let rows_before = {
        let mut old = Store::open(&dir, &schema::MIGRATIONS[..pos], day(23)).unwrap();
        assert_eq!(scalar(&old, "PRAGMA user_version"), 17);
        record(
            &mut old,
            day(23),
            at(23, 8, 0),
            &[assigned(), ticked(), NewEvent::MicroBreakDone],
        )
        .unwrap();
        // The old CHECKs refuse both new values.
        assert!(record(&mut old, day(23), at(23, 8, 1), &[mail_run()]).is_err());
        assert!(record(&mut old, day(23), at(23, 8, 1), &[mail_error()]).is_err());
        assert_eq!(count(&old), 3);
        list_today(&old, day(23)).unwrap()
    };

    let mut store = open(&dir);
    assert_eq!(
        scalar(&store, "PRAGMA user_version"),
        schema::MIGRATIONS.len() as i64
    );
    assert_eq!(
        list_today(&store, day(23)).unwrap().events,
        rows_before.events
    );

    record(
        &mut store,
        day(23),
        at(23, 9, 0),
        &[mail_run(), mail_error()],
    )
    .unwrap();
    let log = list_today(&store, day(23)).unwrap();
    let views: Vec<&EventView> = log.events.iter().take(2).map(|e| &e.event).collect();
    assert_eq!(
        views,
        [
            &EventView::SourceError {
                source_id: SourceId::Mail,
                label: "Poczta".to_string(),
                reason: "odmowa logowania".to_string(),
            },
            &EventView::MailRun {
                label: "Poczta".to_string(),
                title: "do kosza 30, przeniesione 12, błędy 1".to_string(),
            },
        ]
    );
    assert_eq!(
        serde_json::to_value(&log.events[1]).unwrap()["kind"],
        "mailRun"
    );
}

#[test]
fn break_counts_cover_only_todays_break_events() {
    use day_navigator_lib::events::{BreakCounts, break_counts};
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    let counts = |store: &Store, d: u32| {
        store
            .read::<_, StoreError>(|c| break_counts(c, day(d)))
            .unwrap()
    };
    assert_eq!(counts(&store, 23), BreakCounts::default());
    record(
        &mut store,
        day(23),
        at(23, 8, 0),
        &[
            NewEvent::MicroBreakDone,
            NewEvent::MicroBreakDone,
            NewEvent::LongBreakDone,
            NewEvent::MicroBreakSkipped,
            NewEvent::WorkStarted,
        ],
    )
    .unwrap();
    assert_eq!(
        counts(&store, 23),
        BreakCounts {
            done: 3,
            skipped: 1
        }
    );
    // Other days are not counted, even before a write prunes them.
    assert_eq!(counts(&store, 24), BreakCounts::default());
    assert_eq!(counts(&store, 22), BreakCounts::default());
}

#[test]
fn record_then_list_returns_newest_first_with_fields() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    assert_eq!(
        record(&mut store, day(23), at(23, 9, 0), &[assigned()]).unwrap(),
        1
    );
    record(
        &mut store,
        day(23),
        at(23, 9, 5),
        &[ticked(), NewEvent::WorkStarted],
    )
    .unwrap();
    let log = list_today(&store, day(23)).unwrap();
    assert!(!log.truncated);
    assert_eq!(log.events.len(), 3);
    assert_eq!(log.events[0].event, EventView::WorkStarted);
    assert_eq!(log.events[0].at, "2026-11-23T09:05:00");
    assert_eq!(
        log.events[1].event,
        EventView::Ticked(Subject {
            source: ItemSource::Github,
            reference: Some("octo/demo#12".to_string()),
            title: "Wymyślony tytuł".to_string(),
        })
    );
    assert_eq!(
        log.events[2].event,
        EventView::Assigned {
            item_kind: ItemKind::MergeRequest,
            reference: "acme/web!421".to_string(),
            title: "Wymyślony tytuł".to_string(),
        }
    );
    assert!(log.events[0].id > log.events[1].id && log.events[1].id > log.events[2].id);
}

#[test]
fn empty_list_writes_nothing() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    assert_eq!(record(&mut store, day(23), at(23, 9, 0), &[]).unwrap(), 0);
    assert_eq!(count(&store), 0);
}

#[test]
fn a_new_day_removes_yesterdays_events() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    record(&mut store, day(23), at(23, 23, 59), &[assigned()]).unwrap();
    record(&mut store, day(24), at(24, 0, 1), &[ticked()]).unwrap();
    assert_eq!(count(&store), 1);
    let log = list_today(&store, day(24)).unwrap();
    assert_eq!(log.events.len(), 1);
    assert!(matches!(log.events[0].event, EventView::Ticked(_)));
}

#[test]
fn a_clock_set_back_keeps_tomorrows_events_hidden() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    record(&mut store, day(24), at(24, 8, 0), &[assigned()]).unwrap();
    record(&mut store, day(23), at(23, 8, 0), &[ticked()]).unwrap();
    assert_eq!(count(&store), 2);
    let log = list_today(&store, day(23)).unwrap();
    assert_eq!(log.events.len(), 1);
    assert!(matches!(log.events[0].event, EventView::Ticked(_)));
}

#[test]
fn a_stale_writer_keeps_the_newer_days_events() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    record(&mut store, day(24), at(24, 0, 1), &[assigned()]).unwrap();
    record(&mut store, day(23), at(23, 23, 59), &[ticked()]).unwrap();
    let log = list_today(&store, day(24)).unwrap();
    assert_eq!(log.events.len(), 1);
    assert!(matches!(log.events[0].event, EventView::Assigned { .. }));
}

#[test]
fn every_source_id_round_trips() {
    // No wildcard arm: a new `SourceId` variant must be listed here.
    fn expected_key(source: SourceId) -> &'static str {
        match source {
            SourceId::Settings => "settings",
            SourceId::AppData => "app-data",
            SourceId::Gitlab => "gitlab",
            SourceId::Github => "github",
            SourceId::Reminders => "reminders",
            SourceId::Autostart => "autostart",
            SourceId::Breaks => "breaks",
            SourceId::Mail => "mail",
        }
    }
    let sources = [
        SourceId::Settings,
        SourceId::AppData,
        SourceId::Gitlab,
        SourceId::Github,
        SourceId::Reminders,
        SourceId::Autostart,
        SourceId::Breaks,
        SourceId::Mail,
    ];
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    let events: Vec<NewEvent> = sources
        .iter()
        .map(|s| NewEvent::SourceError {
            source: *s,
            label: "Wymyślone źródło".to_string(),
            error_kind: "Busy".to_string(),
        })
        .collect();
    record(&mut store, day(23), at(23, 8, 0), &events).unwrap();
    let log = list_today(&store, day(23)).unwrap();
    assert_eq!(log.events.len(), sources.len());
    for s in sources {
        let found = log.events.iter().any(|e| {
            matches!(&e.event, EventView::SourceError { source_id, .. }
                if *source_id == s && source_id.key() == expected_key(s))
        });
        assert!(found, "no stored event for {}", expected_key(s));
    }
}

#[test]
fn list_ignores_other_days_without_a_write() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    record(&mut store, day(23), at(23, 8, 0), &[assigned()]).unwrap();
    assert!(list_today(&store, day(24)).unwrap().events.is_empty());
    assert_eq!(list_today(&store, day(23)).unwrap().events.len(), 1);
}

#[test]
fn list_is_capped_at_200_and_flags_truncation() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    let batch: Vec<NewEvent> = (0..200).map(|_| NewEvent::WorkStopped).collect();
    record(&mut store, day(23), at(23, 8, 0), &batch).unwrap();
    let log = list_today(&store, day(23)).unwrap();
    assert_eq!(log.events.len(), 200);
    assert!(!log.truncated);
    record(&mut store, day(23), at(23, 8, 1), &[NewEvent::WorkStarted]).unwrap();
    let log = list_today(&store, day(23)).unwrap();
    assert_eq!(log.events.len(), 200);
    assert!(log.truncated);
    assert_eq!(log.events[0].event, EventView::WorkStarted);
}

#[test]
fn long_title_is_stored_as_300_characters() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    let title: String = "żółw".repeat(100);
    let event = NewEvent::Removed(Subject {
        source: ItemSource::Own,
        reference: None,
        title: title.clone(),
    });
    record(&mut store, day(23), at(23, 8, 0), &[event]).unwrap();
    let log = list_today(&store, day(23)).unwrap();
    let stored = title_of(&log.events[0]);
    assert_eq!(stored.chars().count(), 300);
    assert!(title.starts_with(&stored));
}

#[test]
fn source_error_reports_a_fixed_reason_not_the_kind() {
    let (_tmp, dir) = test_store_dir();
    let mut store = open(&dir);
    let events = [
        NewEvent::SourceError {
            source: SourceId::AppData,
            label: "Dane aplikacji".to_string(),
            error_kind: "Busy".to_string(),
        },
        NewEvent::SourceRecovered {
            source: SourceId::Gitlab,
            label: "GitLab".to_string(),
        },
    ];
    record(&mut store, day(23), at(23, 8, 0), &events).unwrap();
    let log = list_today(&store, day(23)).unwrap();
    assert_eq!(
        log.events[1].event,
        EventView::SourceError {
            source_id: SourceId::AppData,
            label: "Dane aplikacji".to_string(),
            reason: "plik danych zajęty".to_string(),
        }
    );
    assert_eq!(
        log.events[0].event,
        EventView::SourceRecovered {
            source_id: SourceId::Gitlab,
            label: "GitLab".to_string(),
        }
    );
}
