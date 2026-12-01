//! Runs the rules of every enabled mailbox on its own thread, one pass at a
//! time, after a work START and on demand. Results live in memory only.
//!
//! Nothing here runs on a settings save, and nothing waits for a pass: a wake
//! is a message to the thread. Wakes that arrive during a pass coalesce into
//! one follow-up pass.
//!
//! Logs carry error kinds and counts only.

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::sync::{OnceLock, RwLock, RwLockWriteGuard};

use chrono::{DateTime, Local, Utc};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use super::MailError;
use super::credentials::{
    CredentialStore, STORED_THIS_RUN, Secret, WindowsCredentials, credential_key, prune_at_start,
};
use super::imap::{MailSession, Stopped};
use super::rules::{self, Target};
use crate::events::{self, EventError, NewEvent};
use crate::settings::commands::SettingsWriteLock;
use crate::settings::{Mailbox, load_mail_marked};
use crate::store::{StoreError, StoreHandle};

/// Emitted with the [`MailStatus`] when a pass starts and when it ends.
pub const CHANGED_EVENT: &str = "mail-changed";

/// Wakes the mail thread; set once by [`start`].
static WAKE: OnceLock<mpsc::Sender<()>> = OnceLock::new();

/// Which rule list a rule error points into.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleList {
    DeleteRules,
    MoveRules,
}

/// A rule that could not act. `index` is its position when the pass ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleError {
    pub list: RuleList,
    pub index: usize,
    /// A [`MailError`] kind.
    pub kind: &'static str,
}

/// What the last pass did with one enabled mailbox.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailboxStatus {
    /// [`credential_key`]: work data, for the view only.
    pub key: String,
    /// Milliseconds since the Unix epoch.
    pub last_run_at: i64,
    pub trashed: usize,
    pub moved: usize,
    pub rule_errors: Vec<RuleError>,
    /// The [`MailError`] kind that stopped the mailbox.
    pub error: Option<&'static str>,
}

impl fmt::Debug for MailboxStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "MailboxStatus(trashed {}, moved {}, rule errors {}, error {:?}, ..)",
            self.trashed,
            self.moved,
            self.rule_errors.len(),
            self.error
        )
    }
}

/// Why no pass could run at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RunError {
    /// The `mail` block (or the file around it) is invalid.
    SettingsInvalid,
    /// The mail thread is not running.
    ThreadDown,
}

impl RunError {
    pub fn kind(&self) -> &'static str {
        match self {
            RunError::SettingsInvalid => "SettingsInvalid",
            RunError::ThreadDown => "ThreadDown",
        }
    }
}

/// What "Poczta" shows about the runs. While a pass is `running`, the other
/// fields still describe the one before. With an `error`, the mailboxes and the
/// fingerprint are those of the last pass that did run.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailStatus {
    pub running: bool,
    /// The fingerprint of the `mail` block the last pass ran on; `None` until a
    /// pass has run.
    pub block_fingerprint: Option<String>,
    /// The enabled mailboxes of that pass, in the order of the block.
    pub mailboxes: Vec<MailboxStatus>,
    pub error: Option<RunError>,
}

/// A finished pass.
#[derive(Debug, PartialEq, Eq)]
pub struct Pass {
    pub fingerprint: String,
    pub mailboxes: Vec<MailboxStatus>,
}

impl Pass {
    /// The event-log line: totals only. `None` when no mailbox is enabled, so
    /// an app without mail adds nothing to the log.
    fn event(&self) -> Option<NewEvent> {
        if self.mailboxes.is_empty() {
            return None;
        }
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Some(NewEvent::MailRun {
            trashed: count(self.mailboxes.iter().map(|m| m.trashed).sum()),
            moved: count(self.mailboxes.iter().map(|m| m.moved).sum()),
            failed_mailboxes: count(self.mailboxes.iter().filter(|m| m.error.is_some()).count()),
        })
    }
}

/// The managed status of the mail thread.
#[derive(Default)]
pub struct MailState {
    status: RwLock<MailStatus>,
}

impl MailState {
    pub fn snapshot(&self) -> MailStatus {
        self.status
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    fn write(&self) -> RwLockWriteGuard<'_, MailStatus> {
        self.status.write().unwrap_or_else(|p| p.into_inner())
    }

    fn begin(&self) {
        self.write().running = true;
    }

    fn finish(&self, result: Result<Pass, RunError>) {
        let mut status = self.write();
        status.running = false;
        match result {
            Ok(pass) => {
                status.block_fingerprint = Some(pass.fingerprint);
                status.mailboxes = pass.mailboxes;
                status.error = None;
            }
            // The last results stay, so the view can say when they are from.
            Err(error) => status.error = Some(error),
        }
    }

    /// The thread is gone: nothing is running and nothing will.
    fn thread_down(&self) {
        let mut status = self.write();
        status.running = false;
        status.error = Some(RunError::ThreadDown);
    }
}

/// Marks the thread as down if it dies of a panic, so the status never stays on
/// "running". (A release build aborts on panic instead.)
struct DownOnPanic<'a> {
    state: &'a MailState,
    changed: &'a dyn Fn(),
}

impl Drop for DownOnPanic<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            self.state.thread_down();
            (self.changed)();
        }
    }
}

/// Waits for a wake and runs one pass, until the wake sender is gone. Queued
/// wakes are drained first, so any number of them costs one pass. `changed` is
/// called after every change of the status.
fn run_loop(
    state: &MailState,
    wake_rx: Receiver<()>,
    changed: &dyn Fn(),
    mut pass: impl FnMut() -> Result<Pass, RunError>,
) {
    let _guard = DownOnPanic { state, changed };
    while wake_rx.recv().is_ok() {
        while wake_rx.try_recv().is_ok() {}
        state.begin();
        changed();
        state.finish(pass());
        changed();
    }
}

/// Reads the `mail` block at `settings_path` and runs it. Without a path there
/// are no mailboxes: the "Ustawienia" source reports that.
fn pass_from_file<S: MailSession>(
    settings_path: Option<&Path>,
    store: &dyn CredentialStore,
    connect: impl Fn(&str, u16, &str, &Secret) -> Result<S, MailError>,
    now: impl Fn() -> DateTime<Utc>,
) -> Result<Pass, RunError> {
    let (settings, fingerprint) = match settings_path {
        Some(path) => load_mail_marked(path).map_err(|_| RunError::SettingsInvalid)?,
        None => Default::default(),
    };
    let mailboxes = settings
        .mailboxes
        .iter()
        .filter(|mailbox| mailbox.enabled)
        .map(|mailbox| run_mailbox(mailbox, store, &connect, &now))
        .collect();
    Ok(Pass {
        fingerprint,
        mailboxes,
    })
}

/// One mailbox. A failure stays in its own status.
fn run_mailbox<S: MailSession>(
    mailbox: &Mailbox,
    store: &dyn CredentialStore,
    connect: &impl Fn(&str, u16, &str, &Secret) -> Result<S, MailError>,
    now: &impl Fn() -> DateTime<Utc>,
) -> MailboxStatus {
    let (host, username) = (mailbox.host.trim(), mailbox.username.trim());
    let mut status = MailboxStatus {
        key: credential_key(host, username),
        last_run_at: 0,
        trashed: 0,
        moved: 0,
        rule_errors: Vec::new(),
        error: None,
    };
    let result = store
        .get(&status.key)
        .and_then(|secret| secret.ok_or(MailError::NoPassword))
        .and_then(|secret| connect(host, mailbox.port, username, &secret))
        .and_then(|mut session| {
            let applied = apply_rules(&mut session, mailbox, now(), &mut status);
            // What was to be done is done; a failed goodbye does not matter.
            let _ = session.logout();
            applied
        });
    if let Err(e) = result {
        log::warn!("mail: a mailbox failed ({})", e.kind());
        status.error = Some(e.kind());
    }
    status.rule_errors.sort_by_key(|e| (e.list, e.index));
    status.last_run_at = now().timestamp_millis();
    status
}

/// The messages going to one place and the rules that sent them there.
#[derive(Default)]
struct Group {
    uids: Vec<u32>,
    rules: BTreeSet<usize>,
}

impl Group {
    fn add(&mut self, uid: u32, rule_index: usize) {
        self.uids.push(uid);
        self.rules.insert(rule_index);
    }

    /// Records the outcome of the group's one move, adding the messages it
    /// handled to `handled`, also those moved before a failure. A missing folder
    /// fails only the group's rules; any other failure stops the mailbox.
    fn settle(
        self,
        result: Result<(), Stopped>,
        list: RuleList,
        handled: &mut usize,
        errors: &mut Vec<RuleError>,
    ) -> Result<(), MailError> {
        let Err(Stopped { done, error }) = result else {
            *handled += self.uids.len();
            return Ok(());
        };
        *handled += done;
        match error {
            MailError::FolderMissing | MailError::NoTrash => {
                errors.extend(self.rules.into_iter().map(|index| RuleError {
                    list,
                    index,
                    kind: error.kind(),
                }));
                Ok(())
            }
            _ => Err(error),
        }
    }
}

/// Plans one action per INBOX message and carries them out: Trash first, then
/// each target folder in the order of the move rules.
fn apply_rules(
    session: &mut impl MailSession,
    mailbox: &Mailbox,
    now: DateTime<Utc>,
    status: &mut MailboxStatus,
) -> Result<(), MailError> {
    let messages = session.fetch_inbox()?;
    let mut trash = Group::default();
    let mut moves: Vec<(String, Group)> = Vec::new();
    for action in rules::plan(&messages, &mailbox.rules, now) {
        match action.target {
            Target::Trash { rule_index } => trash.add(action.uid, rule_index),
            Target::Move { rule_index, folder } => {
                let at = match moves.iter().position(|(name, _)| *name == folder) {
                    Some(at) => at,
                    None => {
                        moves.push((folder, Group::default()));
                        moves.len() - 1
                    }
                };
                moves[at].1.add(action.uid, rule_index);
            }
        }
    }
    moves.sort_by_key(|(_, group)| group.rules.first().copied());

    if !trash.uids.is_empty() {
        let result = session.trash(&trash.uids, mailbox.trash_folder.as_deref());
        trash.settle(
            result,
            RuleList::DeleteRules,
            &mut status.trashed,
            &mut status.rule_errors,
        )?;
    }
    for (folder, group) in moves {
        let result = session.move_to(&group.uids, &folder);
        group.settle(
            result,
            RuleList::MoveRules,
            &mut status.moved,
            &mut status.rule_errors,
        )?;
    }
    Ok(())
}

/// Adds the pass to today's event log. A failure is logged by kind only.
fn record(app: &AppHandle, event: NewEvent) {
    let now = Local::now().naive_local();
    let today = now.date();
    let recorded = app
        .state::<StoreHandle>()
        .with_store(today, |s| events::record(s, today, now, &[event]));
    match recorded {
        Ok(_) => events::commands::notify(app),
        Err(EventError::Store(StoreError::Busy)) => log::debug!("events: record busy"),
        Err(e) => log::warn!("events: record failed: {}", e.kind()),
    }
}

/// Tells the webview and the health round about the stored status.
fn publish(app: &AppHandle) {
    let status = app.state::<MailState>().snapshot();
    if let Err(e) = app.emit(CHANGED_EVENT, &status) {
        log::warn!("mail: emit failed: {e}");
    }
    // Not while running: the health source shows finished passes only.
    if !status.running {
        crate::runtime::refresh_tray(app);
    }
}

/// One pass against the real servers and Credential Manager.
fn round(app: &AppHandle, settings_path: Option<&Path>) -> Result<Pass, RunError> {
    let result = pass_from_file(
        settings_path,
        &WindowsCredentials,
        super::imap::connect,
        Utc::now,
    );
    match &result {
        Ok(pass) => {
            let failed = pass.mailboxes.iter().filter(|m| m.error.is_some()).count();
            let rules: usize = pass.mailboxes.iter().map(|m| m.rule_errors.len()).sum();
            log::info!(
                "mail: pass done, {} mailboxes, {failed} failed, {rules} rule errors",
                pass.mailboxes.len()
            );
            if let Some(event) = pass.event() {
                record(app, event);
            }
        }
        Err(e) => log::warn!("mail: pass not run ({})", e.kind()),
    }
    result
}

/// Once per app start: forgets the passwords no saved mailbox uses. A failure is
/// logged and nothing else.
fn forget_unused_passwords(app: &AppHandle, settings_path: &Path) {
    // No save may change the block between reading it and deleting.
    let lock = app.state::<SettingsWriteLock>();
    let _no_saves = lock.hold();
    if let Err(e) = prune_at_start(&WindowsCredentials, settings_path, &STORED_THIS_RUN) {
        log::warn!("mail: removing old passwords failed ({})", e.kind());
    }
}

/// Manages the status and starts the `mail` thread, which forgets unused
/// passwords and then does nothing until the first [`wake`]. `settings_path` is
/// `None` when the app config dir cannot be resolved.
pub fn start(app: &AppHandle, settings_path: Option<PathBuf>) {
    app.manage(MailState::default());
    let (wake, wake_rx) = mpsc::channel();
    if WAKE.set(wake).is_err() {
        log::error!("mail: thread already started");
        return;
    }
    let handle = app.clone();
    let spawned = std::thread::Builder::new()
        .name("mail".into())
        .spawn(move || {
            if let Some(path) = settings_path.as_deref() {
                forget_unused_passwords(&handle, path);
            }
            run_loop(
                &handle.state::<MailState>(),
                wake_rx,
                &|| publish(&handle),
                || round(&handle, settings_path.as_deref()),
            );
        });
    if let Err(e) = spawned {
        log::error!("mail: cannot start thread: {e}");
        app.state::<MailState>().thread_down();
        publish(app);
    }
}

/// Asks for a pass and returns at once. `false` when the thread is not running,
/// which the status already shows.
pub fn wake() -> bool {
    WAKE.get().is_some_and(|wake| wake.send(()).is_ok())
}

#[cfg(test)]
mod tests {
    use std::cell::{Cell, RefCell};
    use std::fs;

    use chrono::TimeZone;
    use serde_json::json;

    use super::*;
    use crate::mail::credentials::FakeCredentials;
    use crate::mail::imap::Folder;
    use crate::mail::rules::{DeleteRule, FetchedMessage, MoveRule, Rules};
    use crate::settings::commands::read_view;

    fn now() -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 1, 12, 0, 0).unwrap()
    }

    /// What the invented server holds and does for one host.
    #[derive(Clone, Default)]
    struct Server {
        messages: Vec<(u32, &'static str)>,
        login: Option<MailError>,
        fetch: Option<MailError>,
        trash: Option<MailError>,
        /// How many messages a failing trash or move handled first.
        done: usize,
        /// The folder whose move fails.
        failing_folder: Option<(&'static str, MailError)>,
    }

    struct Session {
        host: String,
        server: Server,
        calls: std::rc::Rc<RefCell<Vec<String>>>,
    }

    impl Session {
        fn call(&self, text: String) {
            self.calls
                .borrow_mut()
                .push(format!("{} {text}", self.host));
        }
    }

    impl MailSession for Session {
        fn folders(&mut self) -> Result<Vec<Folder>, MailError> {
            Err(MailError::Internal)
        }

        fn fetch_inbox(&mut self) -> Result<Vec<FetchedMessage>, MailError> {
            self.call("FETCH".into());
            if let Some(e) = self.server.fetch {
                return Err(e);
            }
            Ok(self
                .server
                .messages
                .iter()
                .map(|&(uid, from)| FetchedMessage {
                    uid,
                    from: Some(from.to_string()),
                    internal_date: now(),
                })
                .collect())
        }

        fn trash(&mut self, uids: &[u32], folder: Option<&str>) -> Result<(), Stopped> {
            self.call(format!("TRASH {uids:?} {folder:?}"));
            let done = self.server.done;
            self.server
                .trash
                .map_or(Ok(()), |error| Err(Stopped { done, error }))
        }

        fn move_to(&mut self, uids: &[u32], folder: &str) -> Result<(), Stopped> {
            self.call(format!("MOVE {uids:?} {folder}"));
            let done = self.server.done;
            match self.server.failing_folder {
                Some((name, error)) if name == folder => Err(Stopped { done, error }),
                _ => Ok(()),
            }
        }

        fn logout(self) -> Result<(), MailError> {
            self.call("LOGOUT".into());
            Err(MailError::Unreachable)
        }
    }

    const FIRST: &str = "mail.example.test";
    const SECOND: &str = "mail2.example.test";
    const USER: &str = "anna@example.test";

    fn delete(from: &str) -> DeleteRule {
        DeleteRule {
            from: from.to_string(),
            older_than_days: None,
        }
    }

    fn move_rule(from: &str, folder: &str) -> MoveRule {
        MoveRule {
            from: from.to_string(),
            folder: folder.to_string(),
        }
    }

    fn mailbox(host: &str) -> Mailbox {
        Mailbox {
            label: "Testowa".to_string(),
            host: host.to_string(),
            port: 993,
            username: USER.to_string(),
            enabled: true,
            trash_folder: None,
            rules: Rules {
                delete_rules: vec![delete("shop@example.test"), delete("*@ads.example.test")],
                move_rules: vec![
                    move_rule("jan@example.test", "Foldery/Testy"),
                    move_rule("*@news.example.test", "Foldery/Nowiny"),
                    move_rule("ola@example.test", "Foldery/Testy"),
                    // Shadowed by the delete rule.
                    move_rule("shop@example.test", "Foldery/Testy"),
                ],
            },
        }
    }

    fn inbox() -> Server {
        Server {
            messages: vec![
                (1, "a@news.example.test"),
                (2, "x@ads.example.test"),
                (3, "jan@example.test"),
                (4, "shop@example.test"),
                (5, "ola@example.test"),
                (6, "nobody@example.test"),
            ],
            ..Server::default()
        }
    }

    fn passwords(hosts: &[&str]) -> FakeCredentials {
        let store = FakeCredentials::default();
        for host in hosts {
            store
                .set(&credential_key(host, USER), &Secret::new("p".to_string()))
                .unwrap();
        }
        store
    }

    /// Runs `mailboxes` against the servers by host and returns their statuses
    /// and the commands sent.
    fn run(
        mailboxes: &[Mailbox],
        store: &FakeCredentials,
        servers: &[(&str, Server)],
    ) -> (Vec<MailboxStatus>, Vec<String>) {
        let calls = std::rc::Rc::new(RefCell::new(Vec::new()));
        let connect = |host: &str, _: u16, _: &str, _: &Secret| {
            calls.borrow_mut().push(format!("{host} CONNECT"));
            let server = servers.iter().find(|(h, _)| *h == host).unwrap().1.clone();
            match server.login {
                Some(e) => Err(e),
                None => Ok(Session {
                    host: host.to_string(),
                    server,
                    calls: std::rc::Rc::clone(&calls),
                }),
            }
        };
        let statuses = mailboxes
            .iter()
            .filter(|m| m.enabled)
            .map(|m| run_mailbox(m, store, &connect, &now))
            .collect();
        let calls = calls.borrow().clone();
        (statuses, calls)
    }

    fn rule_error(list: RuleList, index: usize, kind: &'static str) -> RuleError {
        RuleError { list, index, kind }
    }

    #[test]
    fn trash_goes_first_then_each_folder_in_rule_order() {
        let (statuses, calls) = run(&[mailbox(FIRST)], &passwords(&[FIRST]), &[(FIRST, inbox())]);
        assert_eq!(
            calls,
            [
                "mail.example.test CONNECT",
                "mail.example.test FETCH",
                "mail.example.test TRASH [2, 4] None",
                "mail.example.test MOVE [3, 5] Foldery/Testy",
                "mail.example.test MOVE [1] Foldery/Nowiny",
                "mail.example.test LOGOUT",
            ]
        );
        let status = &statuses[0];
        assert_eq!((status.trashed, status.moved), (2, 3));
        assert_eq!(status.error, None);
        assert!(status.rule_errors.is_empty());
        assert_eq!(status.key, "anna@example.test@mail.example.test");
        assert_eq!(status.last_run_at, now().timestamp_millis());
    }

    #[test]
    fn a_missing_folder_fails_only_the_rules_that_wanted_it() {
        let server = Server {
            trash: Some(MailError::NoTrash),
            failing_folder: Some(("Foldery/Testy", MailError::FolderMissing)),
            ..inbox()
        };
        let (statuses, _) = run(&[mailbox(FIRST)], &passwords(&[FIRST]), &[(FIRST, server)]);
        let status = &statuses[0];
        assert_eq!((status.trashed, status.moved), (0, 1));
        assert_eq!(status.error, None, "rule errors alone");
        assert_eq!(
            status.rule_errors,
            [
                rule_error(RuleList::DeleteRules, 0, "NoTrash"),
                rule_error(RuleList::DeleteRules, 1, "NoTrash"),
                rule_error(RuleList::MoveRules, 0, "FolderMissing"),
                rule_error(RuleList::MoveRules, 2, "FolderMissing"),
            ]
        );
    }

    #[test]
    fn any_other_failure_stops_the_mailbox() {
        for kind in [
            MailError::Unreachable,
            MailError::Protocol,
            MailError::NoMoveSupport,
        ] {
            let server = Server {
                trash: Some(kind),
                ..inbox()
            };
            let (statuses, calls) =
                run(&[mailbox(FIRST)], &passwords(&[FIRST]), &[(FIRST, server)]);
            assert_eq!(statuses[0].error, Some(kind.kind()));
            assert_eq!((statuses[0].trashed, statuses[0].moved), (0, 0));
            assert!(!calls.iter().any(|c| c.contains("MOVE")), "{calls:?}");
            assert!(calls.last().unwrap().ends_with("LOGOUT"));
        }
    }

    #[test]
    fn what_was_moved_before_a_failure_is_counted() {
        // Trash fails half way: the mailbox stops, one message counted.
        let server = Server {
            trash: Some(MailError::Unreachable),
            done: 1,
            ..inbox()
        };
        let (statuses, _) = run(&[mailbox(FIRST)], &passwords(&[FIRST]), &[(FIRST, server)]);
        assert_eq!((statuses[0].trashed, statuses[0].moved), (1, 0));
        assert_eq!(statuses[0].error, Some("Unreachable"));

        // The second folder fails after one message: the first folder's two and
        // that one are counted, with the mailbox failing or only the rule.
        for (error, mailbox_error) in [
            (MailError::Protocol, Some("Protocol")),
            (MailError::FolderMissing, None),
        ] {
            let server = Server {
                failing_folder: Some(("Foldery/Nowiny", error)),
                done: 1,
                ..inbox()
            };
            let (statuses, _) = run(&[mailbox(FIRST)], &passwords(&[FIRST]), &[(FIRST, server)]);
            assert_eq!((statuses[0].trashed, statuses[0].moved), (2, 3));
            assert_eq!(statuses[0].error, mailbox_error);
        }
    }

    #[test]
    fn a_pass_that_cannot_run_keeps_the_last_results() {
        let state = MailState::default();
        let (statuses, _) = run(&[mailbox(FIRST)], &passwords(&[FIRST]), &[(FIRST, inbox())]);
        state.finish(Ok(Pass {
            fingerprint: "invented".to_string(),
            mailboxes: statuses.clone(),
        }));
        state.begin();
        state.finish(Err(RunError::SettingsInvalid));
        assert_eq!(
            state.snapshot(),
            MailStatus {
                running: false,
                block_fingerprint: Some("invented".to_string()),
                mailboxes: statuses,
                error: Some(RunError::SettingsInvalid),
            }
        );
        // The next pass that runs clears the error.
        state.finish(empty_pass());
        assert_eq!(state.snapshot().error, None);
        assert!(state.snapshot().mailboxes.is_empty());
    }

    #[test]
    fn a_failing_mailbox_does_not_block_the_others() {
        for server in [
            Server {
                login: Some(MailError::Auth),
                ..Server::default()
            },
            Server {
                fetch: Some(MailError::Auth),
                ..Server::default()
            },
        ] {
            let (statuses, _) = run(
                &[mailbox(FIRST), mailbox(SECOND)],
                &passwords(&[FIRST, SECOND]),
                &[(FIRST, server), (SECOND, inbox())],
            );
            assert_eq!(statuses[0].error, Some("Auth"));
            assert_eq!(statuses[1].error, None);
            assert_eq!((statuses[1].trashed, statuses[1].moved), (2, 3));
        }
    }

    #[test]
    fn a_missing_password_is_no_password_and_makes_no_connection() {
        let (statuses, calls) = run(
            &[mailbox(FIRST), mailbox(SECOND)],
            &passwords(&[SECOND]),
            &[(SECOND, Server::default())],
        );
        assert_eq!(statuses[0].error, Some("NoPassword"));
        assert_eq!(statuses[1].error, None);
        assert!(!calls.iter().any(|c| c.starts_with(FIRST)), "{calls:?}");

        let (statuses, calls) = run(&[mailbox(FIRST)], &FakeCredentials::failing(), &[]);
        assert_eq!(statuses[0].error, Some("CredentialStore"));
        assert!(calls.is_empty());
    }

    const SAVED: &str = r#"{"version":1,"mail":{"mailboxes":[
        {"host":"mail.example.test","username":"anna@example.test","enabled":false},
        {"host":"mail2.example.test","username":"anna@example.test","enabled":true,
         "deleteRules":[{"from":"*@ads.example.test"}]}
    ]}}"#;

    fn from_file(path: &Path, connections: &Cell<u32>) -> Result<Pass, RunError> {
        pass_from_file(
            Some(path),
            &passwords(&[FIRST, SECOND]),
            |host, _, _, _| {
                connections.set(connections.get() + 1);
                Ok(Session {
                    host: host.to_string(),
                    server: inbox(),
                    calls: Default::default(),
                })
            },
            now,
        )
    }

    #[test]
    fn a_pass_reads_the_block_and_skips_a_disabled_mailbox() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, SAVED).unwrap();
        let connections = Cell::new(0);
        let pass = from_file(&path, &connections).unwrap();
        assert_eq!(connections.get(), 1);
        assert_eq!(pass.mailboxes.len(), 1);
        assert_eq!(
            pass.mailboxes[0].key,
            "anna@example.test@mail2.example.test"
        );
        // The view compares it with the saved block's.
        let view = read_view(&path).unwrap();
        assert_eq!(
            view.sections.mail.fingerprints.get("mail"),
            Some(&pass.fingerprint)
        );
        assert_eq!(
            pass.event(),
            Some(NewEvent::MailRun {
                trashed: 1,
                moved: 0,
                failed_mailboxes: 0
            })
        );
    }

    #[test]
    fn no_mailbox_makes_no_event_and_an_invalid_block_no_pass() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let connections = Cell::new(0);
        let pass = from_file(&path, &connections).unwrap();
        assert!(pass.mailboxes.is_empty());
        assert_eq!(pass.event(), None);
        fs::write(&path, r#"{"version":1,"mail":"nope"}"#).unwrap();
        assert_eq!(
            from_file(&path, &connections),
            Err(RunError::SettingsInvalid)
        );
        assert_eq!(connections.get(), 0);
    }

    fn empty_pass() -> Result<Pass, RunError> {
        Ok(Pass {
            fingerprint: "invented".to_string(),
            mailboxes: Vec::new(),
        })
    }

    #[test]
    fn wakes_during_a_pass_yield_exactly_one_follow_up() {
        let state = MailState::default();
        let (tx, rx) = mpsc::channel();
        for _ in 0..3 {
            tx.send(()).unwrap();
        }
        let tx = RefCell::new(Some(tx));
        let passes = Cell::new(0);
        run_loop(&state, rx, &|| {}, || {
            passes.set(passes.get() + 1);
            assert!(state.snapshot().running);
            if passes.get() == 1 {
                let tx = tx.borrow();
                let tx = tx.as_ref().unwrap();
                tx.send(()).unwrap();
                tx.send(()).unwrap();
            } else {
                // Ends the loop once nothing is queued.
                tx.borrow_mut().take();
            }
            empty_pass()
        });
        assert_eq!(passes.get(), 2);
        assert!(!state.snapshot().running);
        assert_eq!(
            state.snapshot().block_fingerprint.as_deref(),
            Some("invented")
        );
        assert_eq!(state.snapshot().error, None);
    }

    #[test]
    fn no_wake_runs_nothing() {
        let state = MailState::default();
        let (tx, rx) = mpsc::channel::<()>();
        drop(tx);
        run_loop(&state, rx, &|| panic!("nothing changes"), || {
            panic!("no pass without a wake")
        });
        assert_eq!(state.snapshot(), MailStatus::default());
    }

    #[test]
    fn a_panicking_pass_does_not_stay_running() {
        let state = MailState::default();
        let (tx, rx) = mpsc::channel();
        tx.send(()).unwrap();
        let changes = Cell::new(0);
        let died = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_loop(&state, rx, &|| changes.set(changes.get() + 1), || {
                panic!("invented panic")
            });
        }));
        assert!(died.is_err());
        assert!(!state.snapshot().running);
        assert_eq!(state.snapshot().error, Some(RunError::ThreadDown));
        assert_eq!(changes.get(), 2, "the start and the death");
    }

    #[test]
    fn the_status_serializes_for_the_view_and_debug_hides_the_key() {
        let (statuses, _) = run(
            &[mailbox(FIRST)],
            &passwords(&[FIRST]),
            &[(
                FIRST,
                Server {
                    trash: Some(MailError::NoTrash),
                    messages: vec![(1, "shop@example.test")],
                    ..Server::default()
                },
            )],
        );
        let state = MailState::default();
        state.finish(Ok(Pass {
            fingerprint: "invented".to_string(),
            mailboxes: statuses,
        }));
        assert_eq!(
            serde_json::to_value(state.snapshot()).unwrap(),
            json!({
                "running": false,
                "blockFingerprint": "invented",
                "mailboxes": [{
                    "key": "anna@example.test@mail.example.test",
                    "lastRunAt": now().timestamp_millis(),
                    "trashed": 0,
                    "moved": 0,
                    "ruleErrors": [{"list": "deleteRules", "index": 0, "kind": "NoTrash"}],
                    "error": null
                }],
                "error": null
            })
        );
        assert!(!format!("{:?}", state.snapshot()).contains("anna"));
        state.finish(Err(RunError::SettingsInvalid));
        assert_eq!(
            serde_json::to_value(state.snapshot()).unwrap()["error"],
            "SettingsInvalid"
        );
    }
}
