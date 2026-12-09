//! Adding a GitLab issue by link and the round's state reads of linked entries,
//! against `fake-cli` and a real temp store. Invented data only.
//!
//! The fake GitLab knows one issue for the single-issue scenarios:
//! `acme/widgets#12` (project 102). Any other issue answers 404.

mod common;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use chrono::{Local, NaiveDate, NaiveDateTime};
use common::test_store_dir;
use day_navigator_lib::cli::{CliRunner, GitlabConfig, GitlabHost};
use day_navigator_lib::gitlab::{self, AssignedItems, GitlabError, GitlabItem, ItemKind};
use day_navigator_lib::gitlab_refresh::{
    LinkedRound, check_linked, check_linked_from, check_linked_round,
};
use day_navigator_lib::store::StoreHandle;
use day_navigator_lib::todo::link::read_link;
use day_navigator_lib::todo::{self, TodoEntry, TodoError, TodoList};
use tempfile::TempDir;

const WIDGET_LINK: &str = "https://gitlab.example.invalid/acme/widgets/-/issues/12";

fn fake() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_fake-cli"))
}

fn config() -> GitlabConfig {
    GitlabConfig {
        host: GitlabHost::parse("gitlab.example.invalid").unwrap(),
        user: None,
    }
}

fn today() -> NaiveDate {
    Local::now().date_naive()
}

fn now() -> NaiveDateTime {
    Local::now().naive_local()
}

struct Env {
    tmp: TempDir,
    store: StoreHandle,
}

fn env() -> Env {
    let (tmp, dir) = test_store_dir();
    Env {
        store: StoreHandle::new(Some(dir)),
        tmp,
    }
}

impl Env {
    fn log(&self) -> PathBuf {
        self.tmp.path().join("calls.log")
    }

    fn runner(&self, scenario: &str) -> CliRunner {
        CliRunner::with_programs(
            fake(),
            fake(),
            Duration::from_secs(10),
            vec![
                ("FAKE_CLI_SCENARIO".to_string(), scenario.to_string()),
                (
                    "FAKE_CLI_CALL_LOG".to_string(),
                    self.log().to_string_lossy().into_owned(),
                ),
            ],
        )
    }

    /// The `glab` calls the fake CLI has served so far, one argv per line.
    fn calls(&self) -> Vec<String> {
        std::fs::read_to_string(self.log())
            .map(|s| s.lines().map(str::to_string).collect())
            .unwrap_or_default()
    }

    fn add_linked(&self, reference: &str, project_id: u64, iid: u64) -> i64 {
        let item = issue(reference, project_id, iid);
        let account = gitlab::account_key(&config());
        self.store
            .with_store(today(), |s| {
                todo::add_gitlab_linked(s, &account, &item, today(), now(), Ok(20))
            })
            .unwrap()
    }

    fn add_plain(&self, reference: &str) -> i64 {
        let item = issue(reference, 1, 1);
        let account = gitlab::account_key(&config());
        self.store
            .with_store(today(), |s| {
                todo::add_gitlab(s, &account, &item, today(), now(), Ok(20))
            })
            .unwrap()
    }

    fn reconcile(&self, full: &AssignedItems, round: &LinkedRound) {
        let account = gitlab::account_key(&config());
        self.store
            .with_store(today(), |s| {
                todo::reconcile_gitlab(s, &account, full, &round.outcomes, today(), now())
            })
            .unwrap();
    }

    fn list(&self) -> TodoList {
        self.store
            .with_store(today(), |s| todo::list(s, today(), now(), Ok(20)))
            .unwrap()
    }

    /// (reference, ticked, closed in source) of every GitLab row.
    fn rows(&self) -> Vec<(String, bool, bool)> {
        self.list()
            .items
            .into_iter()
            .filter_map(|i| match i.entry {
                TodoEntry::Gitlab {
                    reference,
                    closed_in_source,
                    ..
                } => Some((reference, i.ticked, closed_in_source)),
                _ => None,
            })
            .collect()
    }
}

fn issue(reference: &str, project_id: u64, iid: u64) -> GitlabItem {
    GitlabItem {
        kind: ItemKind::Issue,
        id: iid + 9000,
        project_id,
        iid,
        reference: reference.to_string(),
        title: format!("Invented {reference}"),
        web_url: Some(format!("https://gitlab.example.invalid/{reference}")),
        updated_at: "2026-11-20T10:00:00+01:00".into(),
        labels: vec![],
        draft: false,
        changed: None,
        milestone: None,
        is_new: false,
        hidden_at_ms: None,
        review_requested: false,
    }
}

fn kind_of(result: Result<impl Sized, TodoError>) -> &'static str {
    match result {
        Ok(_) => "Ok",
        Err(e) => e.kind(),
    }
}

// ------------------------------------------------------------ command flow

#[test]
fn every_refusal_maps_to_its_error() {
    let env = env();
    let cfg = config();
    let read =
        |scenario: &str, url: &str| kind_of(read_link(&env.runner(scenario), Some(&cfg), url));

    assert_eq!(
        kind_of(read_link(
            &env.runner("gitlab-issue-open"),
            None,
            WIDGET_LINK
        )),
        "GitlabNotConfigured"
    );
    assert_eq!(read("gitlab-issue-open", "not a link"), "InvalidLink");
    assert_eq!(
        read(
            "gitlab-issue-open",
            "https://other.example.invalid/acme/widgets/-/issues/12"
        ),
        "WrongHost"
    );
    assert_eq!(
        read(
            "gitlab-issue-open",
            "https://gitlab.example.invalid/acme/widgets/-/merge_requests/34"
        ),
        "MergeRequestLink"
    );
    assert_eq!(
        read(
            "gitlab-issue-open",
            "https://gitlab.example.invalid/acme/widgets/-/pipelines/12"
        ),
        "NotAnIssueLink"
    );
    assert_eq!(read("gitlab-issue-open", WIDGET_LINK), "Ok");
    assert_eq!(read("gitlab-issue-closed", WIDGET_LINK), "IssueClosed");
    // A 404, and an issue the fake does not know.
    assert_eq!(read("gitlab-issue-404", WIDGET_LINK), "IssueNotFound");
    assert_eq!(
        read(
            "gitlab-issue-open",
            "https://gitlab.example.invalid/acme/widgets/-/issues/99"
        ),
        "IssueNotFound"
    );
    assert_eq!(
        read("gitlab-issue-no-network", WIDGET_LINK),
        "GitlabUnavailable"
    );
    assert_eq!(read("glab-logged-out", WIDGET_LINK), "GitlabLoggedOut");
    // A rejected link ran no call: six reads for the six links that parse.
    assert_eq!(env.calls().len(), 6);
}

#[test]
fn a_successful_add_lists_a_linked_entry() {
    let env = env();
    let cfg = config();
    let read = read_link(&env.runner("gitlab-issue-open"), Some(&cfg), WIDGET_LINK).unwrap();
    assert_eq!(read.account, gitlab::account_key(&cfg));
    env.store
        .with_store(today(), |s| {
            todo::add_gitlab_linked(s, &read.account, &read.item, today(), now(), Ok(5))
        })
        .unwrap();
    let list = env.list();
    assert_eq!(list.items.len(), 1);
    match &list.items[0].entry {
        TodoEntry::Gitlab {
            reference,
            title,
            linked,
            ..
        } => {
            assert_eq!(reference, "acme/widgets#12");
            assert_eq!(title, "Widget crashes on start");
            assert!(linked);
        }
        _ => panic!("a GitLab entry"),
    }
    // The same link again is a duplicate.
    let again = env.store.with_store(today(), |s| {
        todo::add_gitlab_linked(s, &read.account, &read.item, today(), now(), Ok(5))
    });
    assert_eq!(kind_of(again), "AlreadyOnList");
}

// ------------------------------------------------------------------ rounds

#[test]
fn only_absent_linked_entries_are_read() {
    let env = env();
    let absent = env.add_linked("acme/widgets#12", 102, 12);
    // Listed: plainly open, never read. Not linked: never read.
    env.add_linked("acme/gizmo#5", 101, 5);
    env.add_plain("acme/other#1");
    let full = AssignedItems {
        issues: vec![issue("acme/gizmo#5", 101, 5)],
        ..AssignedItems::default()
    };

    let round = check_linked(
        &env.store,
        &env.runner("gitlab-issue-open"),
        &config(),
        &full,
        today(),
    );

    let calls = env.calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains("projects/102/issues/12"));
    assert!(round.unchecked.is_empty());
    assert!(matches!(
        round.outcomes.get(&absent),
        Some(todo::LinkedOutcome::Open(_))
    ));
    assert_eq!(round.outcomes.len(), 1);

    // Open: nothing ticks for the linked rows, the plain absent one ticks.
    env.reconcile(&full, &round);
    let rows: HashMap<_, _> = env
        .rows()
        .into_iter()
        .map(|(r, ticked, _)| (r, ticked))
        .collect();
    assert!(!rows["acme/widgets#12"]);
    assert!(!rows["acme/gizmo#5"]);
    assert!(rows["acme/other#1"]);
}

#[test]
fn a_closed_issue_ticks_its_entry() {
    let env = env();
    env.add_linked("acme/widgets#12", 102, 12);
    let full = AssignedItems::default();
    let round = check_linked(
        &env.store,
        &env.runner("gitlab-issue-closed"),
        &config(),
        &full,
        today(),
    );
    assert!(round.unchecked.is_empty());
    env.reconcile(&full, &round);
    assert_eq!(
        env.rows(),
        vec![("acme/widgets#12".to_string(), true, true)]
    );
}

#[test]
fn a_404_is_unchecked_and_does_not_tick() {
    let env = env();
    env.add_linked("acme/widgets#12", 102, 12);
    let full = AssignedItems::default();
    let round = check_linked(
        &env.store,
        &env.runner("gitlab-issue-404"),
        &config(),
        &full,
        today(),
    );
    assert_eq!(round.unchecked, vec!["acme/widgets#12".to_string()]);
    env.reconcile(&full, &round);
    assert_eq!(
        env.rows(),
        vec![("acme/widgets#12".to_string(), false, false)]
    );
}

#[test]
fn a_failed_read_does_not_stop_the_next_one() {
    let env = env();
    // The first entry is unknown to the fake (404); the second is known.
    env.add_linked("acme/other#3", 103, 3);
    let known = env.add_linked("acme/widgets#12", 102, 12);
    let round = check_linked(
        &env.store,
        &env.runner("gitlab-issue-open"),
        &config(),
        &AssignedItems::default(),
        today(),
    );
    assert_eq!(env.calls().len(), 2);
    assert_eq!(round.unchecked, vec!["acme/other#3".to_string()]);
    assert!(matches!(
        round.outcomes.get(&known),
        Some(todo::LinkedOutcome::Open(_))
    ));
}

#[test]
fn no_network_stops_the_reads_and_ticks_nothing() {
    let env = env();
    env.add_linked("acme/widgets#12", 102, 12);
    env.add_linked("acme/other#3", 103, 3);
    env.add_linked("acme/other#4", 103, 4);
    let full = AssignedItems::default();
    let round = check_linked(
        &env.store,
        &env.runner("gitlab-issue-no-network"),
        &config(),
        &full,
        today(),
    );
    // One call; every entry, in order, is unchecked.
    assert_eq!(env.calls().len(), 1);
    assert_eq!(
        round.unchecked,
        vec![
            "acme/widgets#12".to_string(),
            "acme/other#3".to_string(),
            "acme/other#4".to_string()
        ]
    );
    env.reconcile(&full, &round);
    assert!(env.rows().iter().all(|(_, ticked, _)| !ticked));
}

#[test]
fn a_logged_out_cli_stops_the_reads_too() {
    let env = env();
    env.add_linked("acme/widgets#12", 102, 12);
    env.add_linked("acme/other#3", 103, 3);
    let round = check_linked(
        &env.store,
        &env.runner("glab-logged-out"),
        &config(),
        &AssignedItems::default(),
        today(),
    );
    assert_eq!(env.calls().len(), 1);
    assert_eq!(round.unchecked.len(), 2);
}

#[test]
fn a_failed_round_reads_nothing() {
    let env = env();
    env.add_linked("acme/widgets#12", 102, 12);
    let runner = env.runner("gitlab-issue-open");
    let failed: Result<AssignedItems, GitlabError> = Err(GitlabError::Unavailable);
    let round = check_linked_round(&env.store, &runner, Some(&config()), &failed, today(), None);
    assert!(round.outcomes.is_empty() && round.unchecked.is_empty());
    // No config: nothing either, even after a successful fetch.
    let ok: Result<AssignedItems, GitlabError> = Ok(AssignedItems::default());
    let round = check_linked_round(&env.store, &runner, None, &ok, today(), None);
    assert!(round.outcomes.is_empty());
    assert!(env.calls().is_empty());

    // A successful round with a config does read.
    let round = check_linked_round(&env.store, &runner, Some(&config()), &ok, today(), None);
    assert_eq!(round.outcomes.len(), 1);
    assert_eq!(env.calls().len(), 1);
}

#[test]
fn reads_are_capped_per_round_and_the_rest_follows_next_round() {
    let env = env();
    let ids: Vec<i64> = (1..=12_u64)
        .map(|n| env.add_linked(&format!("acme/widgets#{n}"), 100 + n, n))
        .collect();
    let full = AssignedItems::default();
    let runner = env.runner("gitlab-issue-404");

    let first = check_linked_from(&env.store, &runner, &config(), &full, today(), None);
    assert_eq!(first.outcomes.len(), 10);
    assert_eq!(first.resume_after, Some(ids[9]));
    assert!(!first.outcomes.contains_key(&ids[10]));
    assert!(!first.outcomes.contains_key(&ids[11]));

    // The two left over come first next round, then the wrap-around.
    let second = check_linked_from(
        &env.store,
        &runner,
        &config(),
        &full,
        today(),
        first.resume_after,
    );
    assert_eq!(second.outcomes.len(), 10);
    assert!(second.outcomes.contains_key(&ids[10]));
    assert!(second.outcomes.contains_key(&ids[11]));
    assert_eq!(second.resume_after, Some(ids[7]));
}

#[test]
fn a_list_within_the_cap_leaves_no_cursor() {
    let env = env();
    env.add_linked("acme/widgets#12", 102, 12);
    let round = check_linked_from(
        &env.store,
        &env.runner("gitlab-issue-open"),
        &config(),
        &AssignedItems::default(),
        today(),
        None,
    );
    assert_eq!(round.outcomes.len(), 1);
    assert_eq!(round.resume_after, None);
}
