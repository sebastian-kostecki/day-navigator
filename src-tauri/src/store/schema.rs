//! The production migration list and its validator.
//!
//! A shipped migration is never edited, only followed by a new one.

use super::Migration;
use super::error::StoreError;

/// Production migrations, oldest first. Each data slice appends its own.
pub const MIGRATIONS: &[Migration] = &[
    // S-08: work-time entries. Instants are UTC epoch milliseconds; a NULL end
    // is the running entry; removal is soft (`removed_at_ms`).
    Migration {
        version: 1,
        sql: "CREATE TABLE work_entries (
  id            INTEGER PRIMARY KEY,
  start_ms      INTEGER NOT NULL,
  end_ms        INTEGER,
  removed_at_ms INTEGER,
  created_at_ms INTEGER NOT NULL,
  updated_at_ms INTEGER NOT NULL,
  CHECK (end_ms IS NULL OR end_ms > start_ms)
);
CREATE UNIQUE INDEX work_entries_one_running
  ON work_entries ((end_ms IS NULL)) WHERE end_ms IS NULL AND removed_at_ms IS NULL;
CREATE INDEX work_entries_start ON work_entries (start_ms);",
    },
    // S-06: own tasks. `done_at` is the single "done" state S-07 reuses.
    Migration {
        version: 2,
        sql: "CREATE TABLE own_tasks (
  id         INTEGER PRIMARY KEY,
  space      TEXT NOT NULL CHECK (space IN ('work','private')),
  title      TEXT NOT NULL CHECK (length(title) BETWEEN 1 AND 200),
  note       TEXT NOT NULL DEFAULT '' CHECK (length(note) <= 2000),
  due        TEXT,
  priority   TEXT CHECK (priority IN ('high','medium','low')),
  created_at TEXT NOT NULL,
  updated_at TEXT NOT NULL,
  done_at    TEXT
);",
    },
    // S-07: "To do" picks. One row per pick; own entries take their ticked
    // state from `own_tasks.done_at`, GitLab entries keep their own tick and a
    // reference/title snapshot. `closed_at` is the day roll-over, `removed_at`
    // the user's removal; at most one live row per item.
    Migration {
        version: 3,
        sql: "CREATE TABLE todo_items (
  id           INTEGER PRIMARY KEY,
  source       TEXT NOT NULL CHECK (source IN ('own','gitlab')),
  own_task_id  INTEGER REFERENCES own_tasks(id),
  gitlab_kind  TEXT CHECK (gitlab_kind IN ('issue','mergeRequest')),
  gitlab_ref   TEXT,
  gitlab_title TEXT,
  gitlab_url   TEXT,
  picked_on    TEXT NOT NULL,
  picked_at    TEXT NOT NULL,
  ticked_at    TEXT,
  ticked_by    TEXT CHECK (ticked_by IN ('user','source')),
  removed_at   TEXT,
  closed_at    TEXT,
  CHECK (
    (source = 'own' AND own_task_id IS NOT NULL
      AND gitlab_kind IS NULL AND gitlab_ref IS NULL
      AND gitlab_title IS NULL AND gitlab_url IS NULL
      AND ticked_at IS NULL AND ticked_by IS NULL)
    OR
    (source = 'gitlab' AND own_task_id IS NULL
      AND gitlab_kind IS NOT NULL AND gitlab_ref IS NOT NULL
      AND gitlab_title IS NOT NULL
      AND ((ticked_at IS NULL) = (ticked_by IS NULL)))
  )
);
CREATE UNIQUE INDEX todo_items_live_own
  ON todo_items (own_task_id)
  WHERE own_task_id IS NOT NULL AND removed_at IS NULL AND closed_at IS NULL;
CREATE UNIQUE INDEX todo_items_live_gitlab
  ON todo_items (gitlab_kind, gitlab_ref)
  WHERE gitlab_ref IS NOT NULL AND removed_at IS NULL AND closed_at IS NULL;",
    },
    // S-07 review fix: the GitLab account a GitLab entry was picked under, as
    // the opaque key from `gitlab::account_key` (a hash, never a hostname or a
    // login). Reconcile touches only entries of the account its list came
    // from. NULL on own entries and on GitLab entries picked before v4, which
    // any account's list reconciles.
    Migration {
        version: 4,
        sql: "ALTER TABLE todo_items ADD COLUMN gitlab_account TEXT;",
    },
    // S-09: days off. One row per local date (`YYYY-MM-DD`); un-marking deletes
    // the row. A flag, not a user record. (Planned as v3; renumbered to v5 when
    // merged after S-07's v3/v4.)
    Migration {
        version: 5,
        sql: "CREATE TABLE days_off (
  day           TEXT PRIMARY KEY
                CHECK (day GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]'),
  created_at_ms INTEGER NOT NULL
) WITHOUT ROWID;",
    },
    // S-03: hidden GitLab issues. No titles, URLs, references or comment text:
    // ids, scoped labels and timestamps only. A NULL `changed_reason` is a
    // hidden issue; a reason is a visible issue carrying a "changed" mark.
    // (Planned as v3; renumbered to v6 when merged after S-07's v3/v4 and
    // S-09's v5.)
    Migration {
        version: 6,
        sql: "CREATE TABLE hidden_issues (
  host                TEXT    NOT NULL,
  issue_id            INTEGER NOT NULL,
  project_id          INTEGER NOT NULL,
  iid                 INTEGER NOT NULL,
  scoped_labels       TEXT    NOT NULL,
  baseline_updated_at TEXT    NOT NULL,
  settle_after_ms     INTEGER,
  hidden_at_ms        INTEGER NOT NULL,
  absent_since_ms     INTEGER,
  changed_reason      TEXT CHECK (changed_reason IN ('status','comment','returned')),
  changed_at_ms       INTEGER,
  CHECK ((changed_reason IS NULL) = (changed_at_ms IS NULL)),
  PRIMARY KEY (host, issue_id)
);",
    },
    // S-04: seen GitLab assignments, for new-assignment notifications. The
    // account is the opaque key from `gitlab::account_key` (a hash, never a
    // hostname or a login). A row holds kind, GitLab's numeric id and two
    // instants: no title, reference or URL. `assignment_accounts` is a per-
    // account seeding marker that is never pruned, so an account whose list
    // was empty for a long time still notifies its next item. (Shipped as v7.)
    Migration {
        version: 7,
        sql: "CREATE TABLE assignment_accounts (
  account      TEXT PRIMARY KEY,
  seeded_at_ms INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE seen_assignments (
  account       TEXT    NOT NULL REFERENCES assignment_accounts(account),
  kind          TEXT    NOT NULL CHECK (kind IN ('issue','mergeRequest')),
  item_id       INTEGER NOT NULL CHECK (item_id > 0),
  first_seen_ms INTEGER NOT NULL,
  last_seen_ms  INTEGER NOT NULL,
  PRIMARY KEY (account, kind, item_id)
) WITHOUT ROWID;",
    },
    // S-05: GitHub entries in "To do". SQLite cannot alter a CHECK, so the
    // table is rebuilt: same columns (copied by name, `gitlab_account`
    // included) plus `github_ref` (lowercase `owner/name#N`), `github_title`
    // and `github_url`, with `source` and the row-shape CHECK widened. Runs in
    // the migration's single transaction. Planned as v7, renumbered to v8 on
    // merge after S-04 shipped v7.
    Migration {
        version: 8,
        sql: "CREATE TABLE todo_items_v8 (
  id             INTEGER PRIMARY KEY,
  source         TEXT NOT NULL CHECK (source IN ('own','gitlab','github')),
  own_task_id    INTEGER REFERENCES own_tasks(id),
  gitlab_kind    TEXT CHECK (gitlab_kind IN ('issue','mergeRequest')),
  gitlab_ref     TEXT,
  gitlab_title   TEXT,
  gitlab_url     TEXT,
  gitlab_account TEXT,
  github_ref     TEXT,
  github_title   TEXT,
  github_url     TEXT,
  picked_on      TEXT NOT NULL,
  picked_at      TEXT NOT NULL,
  ticked_at      TEXT,
  ticked_by      TEXT CHECK (ticked_by IN ('user','source')),
  removed_at     TEXT,
  closed_at      TEXT,
  CHECK (
    (source = 'own' AND own_task_id IS NOT NULL
      AND gitlab_kind IS NULL AND gitlab_ref IS NULL
      AND gitlab_title IS NULL AND gitlab_url IS NULL
      AND github_ref IS NULL AND github_title IS NULL AND github_url IS NULL
      AND ticked_at IS NULL AND ticked_by IS NULL)
    OR
    (source = 'gitlab' AND own_task_id IS NULL
      AND gitlab_kind IS NOT NULL AND gitlab_ref IS NOT NULL
      AND gitlab_title IS NOT NULL
      AND github_ref IS NULL AND github_title IS NULL AND github_url IS NULL
      AND ((ticked_at IS NULL) = (ticked_by IS NULL)))
    OR
    (source = 'github' AND own_task_id IS NULL
      AND gitlab_kind IS NULL AND gitlab_ref IS NULL
      AND gitlab_title IS NULL AND gitlab_url IS NULL AND gitlab_account IS NULL
      AND github_ref IS NOT NULL AND github_title IS NOT NULL
      AND ((ticked_at IS NULL) = (ticked_by IS NULL)))
  )
);
INSERT INTO todo_items_v8
  (id, source, own_task_id, gitlab_kind, gitlab_ref, gitlab_title, gitlab_url,
   gitlab_account, picked_on, picked_at, ticked_at, ticked_by, removed_at, closed_at)
SELECT id, source, own_task_id, gitlab_kind, gitlab_ref, gitlab_title, gitlab_url,
   gitlab_account, picked_on, picked_at, ticked_at, ticked_by, removed_at, closed_at
FROM todo_items;
DROP TABLE todo_items;
ALTER TABLE todo_items_v8 RENAME TO todo_items;
CREATE UNIQUE INDEX todo_items_live_own
  ON todo_items (own_task_id)
  WHERE own_task_id IS NOT NULL AND removed_at IS NULL AND closed_at IS NULL;
CREATE UNIQUE INDEX todo_items_live_gitlab
  ON todo_items (gitlab_kind, gitlab_ref)
  WHERE gitlab_ref IS NOT NULL AND removed_at IS NULL AND closed_at IS NULL;
CREATE UNIQUE INDEX todo_items_live_github
  ON todo_items (github_ref)
  WHERE github_ref IS NOT NULL AND removed_at IS NULL AND closed_at IS NULL;",
    },
    // S-02: the GitLab view's seen-until mark, for the NEW flag. `account` is
    // the opaque key from `gitlab::account_key` (a hash, never a hostname or a
    // login); the value is one UTC instant in ms. No title, reference or URL.
    // No REFERENCES to `assignment_accounts`: a mark can exist before the
    // account's first round seeded it.
    Migration {
        version: 9,
        sql: "CREATE TABLE gitlab_view_marks (
  account       TEXT    PRIMARY KEY,
  seen_until_ms INTEGER NOT NULL
) WITHOUT ROWID;",
    },
    // S-08: today's event log. Only the current day's rows are shown; every
    // write deletes past days. Holds only what the UI shows: the item's
    // reference and title, the source key and label, the error kind. No URL,
    // hostname or message text. `at` is local `YYYY-MM-DDTHH:MM:SS`.
    Migration {
        version: 10,
        sql: "CREATE TABLE events (
  id           INTEGER PRIMARY KEY,
  at           TEXT    NOT NULL,
  kind         TEXT    NOT NULL CHECK (kind IN
    ('assigned','ticked','removed','closedInSource',
     'workStarted','workStopped','sourceError','sourceRecovered')),
  item_source  TEXT    CHECK (item_source IN ('own','gitlab','github')),
  item_kind    TEXT    CHECK (item_kind IN ('issue','mergeRequest')),
  reference    TEXT,
  title        TEXT    CHECK (title IS NULL OR length(title) <= 300),
  source_id    TEXT    CHECK (source_id IN
    ('settings','app-data','gitlab','github','reminders')),
  source_label TEXT,
  error_kind   TEXT
);",
    },
    // S-06 (work-entry-note): optional one-line note on a work-time entry,
    // `''` = none. Typed by the user; never logged and never in the event log.
    // The CHECK mirrors `work_time::note::NOTE_MAX` (second line of defence;
    // Rust validates first).
    Migration {
        version: 11,
        sql: "ALTER TABLE work_entries ADD COLUMN note TEXT NOT NULL DEFAULT ''
  CHECK (length(note) <= 200 AND instr(note, char(10)) = 0 AND instr(note, char(13)) = 0);",
    },
    // S-02 (configurable-daily-norm): kind of a day off. `full` = whole day (every
    // existing row), `half` = half of the daily norm; the primary key of `day`
    // excludes both at once.
    Migration {
        version: 12,
        sql: "ALTER TABLE days_off ADD COLUMN kind TEXT NOT NULL DEFAULT 'full'
  CHECK (kind IN ('full', 'half'));",
    },
    // S-04 (windows-autostart): the event log's `source_id` CHECK learns the
    // 'autostart' key. SQLite cannot alter a CHECK, so the table is rebuilt
    // with the same columns; nothing else references `events`. Planned as v12,
    // renumbered to v13 after S-02 when M-3 wave 2 was merged.
    Migration {
        version: 13,
        sql: "CREATE TABLE events_new (
  id           INTEGER PRIMARY KEY,
  at           TEXT    NOT NULL,
  kind         TEXT    NOT NULL CHECK (kind IN
    ('assigned','ticked','removed','closedInSource',
     'workStarted','workStopped','sourceError','sourceRecovered')),
  item_source  TEXT    CHECK (item_source IN ('own','gitlab','github')),
  item_kind    TEXT    CHECK (item_kind IN ('issue','mergeRequest')),
  reference    TEXT,
  title        TEXT    CHECK (title IS NULL OR length(title) <= 300),
  source_id    TEXT    CHECK (source_id IN
    ('settings','app-data','gitlab','github','reminders','autostart')),
  source_label TEXT,
  error_kind   TEXT
);
INSERT INTO events_new SELECT id, at, kind, item_source, item_kind, reference, title,
  source_id, source_label, error_kind FROM events;
DROP TABLE events;
ALTER TABLE events_new RENAME TO events;",
    },
    // v14 (slice S-05 `gitlab-view-memory`): the remembered type choice and
    // "Ukryte" expansion of the GitLab view. One fixed row (id = 1); no filter
    // values and no other work data. `kind` values mirror
    // `gitlab_view_state::ViewKind`.
    Migration {
        version: 14,
        sql: "CREATE TABLE gitlab_view_state (
  id          INTEGER PRIMARY KEY CHECK (id = 1),
  kind        TEXT    NOT NULL CHECK (kind IN ('all','issue','mergeRequest')),
  show_hidden INTEGER NOT NULL CHECK (show_hidden IN (0, 1))
);",
    },
    // v15 (slice S-01 `github-hide-resurface`): hide records for GitHub issues
    // now and GitLab merge requests later (S-07), keyed by source, scope (the
    // lowercase `owner/name` repo key, later the GitLab host), kind and item id
    // (GitHub issue number, later the GitLab global MR id). A row holds ids, a
    // status fingerprint (JSON list of scoped labels, `[]` for GitHub), the
    // baseline `updated_at` and instants: no title, URL, reference, comment text
    // or login. `project_id`/`iid` are set for `gitlab` rows only. GitLab issues
    // stay in `hidden_issues`.
    Migration {
        version: 15,
        sql: "CREATE TABLE hidden_items (
  source              TEXT    NOT NULL CHECK (source IN ('gitlab','github')),
  scope               TEXT    NOT NULL CHECK (length(scope) BETWEEN 1 AND 255),
  kind                TEXT    NOT NULL CHECK (kind IN ('issue','mergeRequest')),
  item_id             INTEGER NOT NULL CHECK (item_id > 0),
  project_id          INTEGER,
  iid                 INTEGER,
  status_fingerprint  TEXT    NOT NULL,
  baseline_updated_at TEXT    NOT NULL,
  settle_after_ms     INTEGER,
  hidden_at_ms        INTEGER NOT NULL,
  absent_since_ms     INTEGER,
  changed_reason      TEXT CHECK (changed_reason IN ('status','comment','returned')),
  changed_at_ms       INTEGER,
  CHECK ((changed_reason IS NULL) = (changed_at_ms IS NULL)),
  CHECK ((project_id IS NULL) = (iid IS NULL)),
  CHECK ((source = 'gitlab') = (project_id IS NOT NULL)),
  PRIMARY KEY (source, scope, kind, item_id)
);",
    },
    // v16 (slice S-03 `github-new-and-notify`): seen GitHub issues for the NEW
    // flag of the GitHub view, keyed by the lowercase `owner/name` repo key and
    // issue number, a per-repo seeding marker and the view's one seen-until
    // mark. Only keys and instants: no title, URL, reference, label or login.
    Migration {
        version: 16,
        sql: "CREATE TABLE github_seen_repos (
  repo         TEXT    PRIMARY KEY CHECK (length(repo) BETWEEN 1 AND 255 AND repo = lower(repo)),
  seeded_at_ms INTEGER NOT NULL
) WITHOUT ROWID;
CREATE TABLE github_seen_issues (
  repo          TEXT    NOT NULL REFERENCES github_seen_repos(repo),
  issue_number  INTEGER NOT NULL CHECK (issue_number > 0),
  first_seen_ms INTEGER NOT NULL,
  last_seen_ms  INTEGER NOT NULL,
  PRIMARY KEY (repo, issue_number)
) WITHOUT ROWID;
CREATE TABLE github_view_mark (
  id            INTEGER PRIMARY KEY CHECK (id = 1),
  seen_until_ms INTEGER NOT NULL
);",
    },
    // v17 (change `focus-bloker`): the event log learns the four break kinds
    // (done and skipped, micro and long; payload-free) and the 'breaks' source
    // key. SQLite cannot alter a CHECK, so the table is rebuilt as in v13, under
    // a distinct name (`events_v17`) so the tests that find the v13 rebuild by
    // `CREATE TABLE events_new` stay unambiguous. `events` has no indexes or
    // triggers to recreate.
    Migration {
        version: 17,
        sql: "CREATE TABLE events_v17 (
  id           INTEGER PRIMARY KEY,
  at           TEXT    NOT NULL,
  kind         TEXT    NOT NULL CHECK (kind IN
    ('assigned','ticked','removed','closedInSource',
     'workStarted','workStopped','sourceError','sourceRecovered',
     'microBreakDone','longBreakDone','microBreakSkipped','longBreakSkipped')),
  item_source  TEXT    CHECK (item_source IN ('own','gitlab','github')),
  item_kind    TEXT    CHECK (item_kind IN ('issue','mergeRequest')),
  reference    TEXT,
  title        TEXT    CHECK (title IS NULL OR length(title) <= 300),
  source_id    TEXT    CHECK (source_id IN
    ('settings','app-data','gitlab','github','reminders','autostart','breaks')),
  source_label TEXT,
  error_kind   TEXT
);
INSERT INTO events_v17 SELECT id, at, kind, item_source, item_kind, reference, title,
  source_id, source_label, error_kind FROM events;
DROP TABLE events;
ALTER TABLE events_v17 RENAME TO events;",
    },
    // v18 (change `email-management`): the event log learns the `mailRun` kind
    // (source label and a title built from run counts only) and the 'mail'
    // source key. The table is rebuilt as in v17.
    Migration {
        version: 18,
        sql: "CREATE TABLE events_v18 (
  id           INTEGER PRIMARY KEY,
  at           TEXT    NOT NULL,
  kind         TEXT    NOT NULL CHECK (kind IN
    ('assigned','ticked','removed','closedInSource',
     'workStarted','workStopped','sourceError','sourceRecovered',
     'microBreakDone','longBreakDone','microBreakSkipped','longBreakSkipped',
     'mailRun')),
  item_source  TEXT    CHECK (item_source IN ('own','gitlab','github')),
  item_kind    TEXT    CHECK (item_kind IN ('issue','mergeRequest')),
  reference    TEXT,
  title        TEXT    CHECK (title IS NULL OR length(title) <= 300),
  source_id    TEXT    CHECK (source_id IN
    ('settings','app-data','gitlab','github','reminders','autostart','breaks','mail')),
  source_label TEXT,
  error_kind   TEXT
);
INSERT INTO events_v18 SELECT id, at, kind, item_source, item_kind, reference, title,
  source_id, source_label, error_kind FROM events;
DROP TABLE events;
ALTER TABLE events_v18 RENAME TO events;",
    },
    // v19 (change `send-report`): the event log learns the `reportSent` kind (a
    // title built from the report's counts only). The table is rebuilt as in v18.
    Migration {
        version: 19,
        sql: "CREATE TABLE events_v19 (
  id           INTEGER PRIMARY KEY,
  at           TEXT    NOT NULL,
  kind         TEXT    NOT NULL CHECK (kind IN
    ('assigned','ticked','removed','closedInSource',
     'workStarted','workStopped','sourceError','sourceRecovered',
     'microBreakDone','longBreakDone','microBreakSkipped','longBreakSkipped',
     'mailRun','reportSent')),
  item_source  TEXT    CHECK (item_source IN ('own','gitlab','github')),
  item_kind    TEXT    CHECK (item_kind IN ('issue','mergeRequest')),
  reference    TEXT,
  title        TEXT    CHECK (title IS NULL OR length(title) <= 300),
  source_id    TEXT    CHECK (source_id IN
    ('settings','app-data','gitlab','github','reminders','autostart','breaks','mail')),
  source_label TEXT,
  error_kind   TEXT
);
INSERT INTO events_v19 SELECT id, at, kind, item_source, item_kind, reference, title,
  source_id, source_label, error_kind FROM events;
DROP TABLE events;
ALTER TABLE events_v19 RENAME TO events;",
    },
    // v20 (change `any-gitlab-issue`): GitLab's project id and issue iid of an
    // entry added by link. NULL on every existing row (not linked). Invariant,
    // kept by the domain code: both set or both NULL, only on source = 'gitlab'
    // issue rows. The table is not rebuilt, so the v8 CHECK stays as it is.
    Migration {
        version: 20,
        sql: "ALTER TABLE todo_items ADD COLUMN gitlab_project_id INTEGER
  CHECK (gitlab_project_id IS NULL OR gitlab_project_id > 0);
ALTER TABLE todo_items ADD COLUMN gitlab_iid INTEGER
  CHECK (gitlab_iid IS NULL OR gitlab_iid > 0);",
    },
];

/// Versions must start at 1 and rise by exactly 1.
pub fn validate(migrations: &[Migration]) -> Result<(), StoreError> {
    for (i, m) in migrations.iter().enumerate() {
        let expected = i as u32 + 1;
        if m.version != expected {
            return Err(StoreError::MigrationFailed {
                version: m.version,
                reason: format!("expected version {expected}"),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(version: u32) -> Migration {
        Migration { version, sql: "" }
    }

    #[test]
    fn rejects_gap_duplicate_and_wrong_start() {
        assert!(validate(&[m(1), m(3)]).is_err());
        assert!(validate(&[m(1), m(1)]).is_err());
        assert!(validate(&[m(2), m(3)]).is_err());
        assert!(validate(&[m(0)]).is_err());
    }

    #[test]
    fn accepts_contiguous_and_production_list() {
        assert!(validate(&[]).is_ok());
        assert!(validate(&[m(1), m(2), m(3)]).is_ok());
        assert!(validate(MIGRATIONS).is_ok());
    }

    /// Change `any-gitlab-issue`: v20 adds the two nullable link columns. A v19
    /// database with own, GitLab and GitHub rows keeps every row and the new
    /// columns are NULL (not linked); the CHECK rejects a non-positive number.
    #[test]
    fn v20_upgrade_keeps_todo_rows_and_leaves_link_columns_null() {
        use crate::store::Store;

        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("data");
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap();
        let pos = MIGRATIONS
            .iter()
            .position(|m| m.sql.contains("gitlab_project_id"))
            .expect("the link columns migration");
        assert_eq!(MIGRATIONS[pos].version, 20);
        {
            let mut old = Store::open(&dir, &MIGRATIONS[..pos], today).unwrap();
            assert_eq!(old.schema_version().unwrap(), 19);
            old.write::<_, StoreError>(|tx| {
                tx.execute_batch(
                    "INSERT INTO own_tasks (id, space, title, created_at, updated_at) \
                       VALUES (1, 'work', 'Zadanie testowe', '2026-11-23T07:00:00', '2026-11-23T07:00:00'); \
                     INSERT INTO todo_items (source, own_task_id, picked_on, picked_at) \
                       VALUES ('own', 1, '2026-11-23', '2026-11-23T08:00:00'); \
                     INSERT INTO todo_items (source, gitlab_kind, gitlab_ref, gitlab_title, \
                         gitlab_account, picked_on, picked_at) \
                       VALUES ('gitlab', 'issue', 'invented/project#1', 'Pozycja', 'account-a', \
                         '2026-11-23', '2026-11-23T08:01:00'); \
                     INSERT INTO todo_items (source, github_ref, github_title, picked_on, picked_at) \
                       VALUES ('github', 'octo-test/alpha#2', 'Zgloszenie', '2026-11-23', \
                         '2026-11-23T08:02:00');",
                )?;
                Ok(())
            })
            .unwrap();
        }

        let mut store = Store::open(&dir, MIGRATIONS, today).unwrap();
        assert_eq!(store.schema_version().unwrap() as usize, MIGRATIONS.len());
        let (rows, linked): (i64, i64) = store
            .read::<_, StoreError>(|c| {
                Ok(c.query_row(
                    "SELECT count(*), \
                            count(gitlab_project_id) + count(gitlab_iid) FROM todo_items",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?)
            })
            .unwrap();
        assert_eq!((rows, linked), (3, 0));
        let bad = store.write::<_, StoreError>(|tx| {
            tx.execute(
                "UPDATE todo_items SET gitlab_project_id = 0, gitlab_iid = 1 \
                 WHERE source = 'gitlab'",
                [],
            )?;
            Ok(())
        });
        assert!(bad.is_err());
    }

    /// Change `send-report`: v19 rebuilds `events` for the `reportSent` kind. A
    /// v18 database keeps its rows and accepts it.
    #[test]
    fn v19_upgrade_keeps_events_and_reads_a_sent_report_back() {
        use crate::events::{EventView, NewEvent, list_today, record};
        use crate::store::Store;

        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("data");
        let today = chrono::NaiveDate::from_ymd_opt(2026, 11, 23).unwrap();
        let at = |h| today.and_hms_opt(h, 0, 0).unwrap();
        let sent = || NewEvent::ReportSent { done: 3, next: 2 };
        let pos = MIGRATIONS
            .iter()
            .position(|m| m.sql.contains("CREATE TABLE events_v19"))
            .expect("the report events migration");
        assert_eq!(MIGRATIONS[pos].version, 19);
        let before = {
            let mut old = Store::open(&dir, &MIGRATIONS[..pos], today).unwrap();
            assert_eq!(old.schema_version().unwrap(), 18);
            let mail_run = NewEvent::MailRun {
                trashed: 1,
                moved: 2,
                failed_mailboxes: 0,
            };
            record(
                &mut old,
                today,
                at(8),
                &[NewEvent::WorkStarted, mail_run, NewEvent::MicroBreakDone],
            )
            .unwrap();
            assert!(record(&mut old, today, at(9), &[sent()]).is_err());
            list_today(&old, today).unwrap().events
        };
        assert_eq!(before.len(), 3);

        let mut store = Store::open(&dir, MIGRATIONS, today).unwrap();
        assert_eq!(store.schema_version().unwrap() as usize, MIGRATIONS.len());
        assert_eq!(list_today(&store, today).unwrap().events, before);
        record(&mut store, today, at(9), &[sent()]).unwrap();
        let log = list_today(&store, today).unwrap();
        assert_eq!(
            log.events[0].event,
            EventView::ReportSent {
                title: "Raport: 3 zrobione, 2 dalej".to_string()
            }
        );
        assert_eq!(
            serde_json::to_value(&log.events[0]).unwrap()["kind"],
            "reportSent"
        );
    }
}
