//! Sending today's report. No `tauri` import: the store, the clock, the
//! credentials and the transport are parameters.
//!
//! The store is locked to compose the message and again to record the send,
//! never while the network is in use.
//!
//! The caller runs [`send`] inside [`within`], so the guard and the event stay
//! with the worker even after the caller has given up waiting.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Mutex, TryLockError, mpsc};
use std::thread;
use std::time::Duration;

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

use super::smtp::{Envelope, ReportTransport, SmtpAccount};
use super::{ReportError, compose, preview_token, settings, today_rows};
use crate::events::{self, NewEvent};
use crate::mail::credentials::{CredentialStore, credential_key};
use crate::settings::{Mailbox, ReportSettings, load_mail};
use crate::store::StoreHandle;

/// Held while a report is being sent.
pub type SendGuard = Mutex<()>;

/// The app's own guard.
pub static SENDING: SendGuard = Mutex::new(());

/// How long the user waits for the whole send, see [`within`].
pub const DEADLINE: Duration = Duration::from_secs(120);

/// The webview chooses only which rows are in "Dziś": never text, addresses or
/// the subject.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendReportInput {
    pub today_ids: Vec<i64>,
    /// Of the preview the user saw.
    pub preview_token: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SentReport {
    /// Local `HH:MM`.
    pub sent_at: String,
}

pub struct SendContext<'a> {
    pub guard: &'a SendGuard,
    pub store: &'a StoreHandle,
    /// `None` when the config dir cannot be resolved.
    pub settings_path: Option<&'a Path>,
    pub credentials: &'a dyn CredentialStore,
    pub transport: &'a dyn ReportTransport,
    pub clock: &'a dyn Fn() -> NaiveDateTime,
}

/// Composes today's report from the store and sends it once. A send that went
/// out is recorded in the event log; failing to record it does not fail it.
pub fn send(context: SendContext<'_>, input: &SendReportInput) -> Result<SentReport, ReportError> {
    let _sending = match context.guard.try_lock() {
        Ok(held) => held,
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return Err(ReportError::Busy),
    };
    let report = settings(context.settings_path)?;
    let mailbox = sending_mailbox(context.settings_path, &report)?;
    let password = context
        .credentials
        .get(&credential_key(&mailbox.host, &mailbox.username))
        .map_err(|e| {
            log::warn!("report: reading the password failed ({})", e.kind());
            ReportError::NoPassword
        })?
        .ok_or(ReportError::NoPassword)?;

    let today_ids: BTreeSet<i64> = input.today_ids.iter().copied().collect();
    let now = (context.clock)();
    let mail = context.store.with_store(now.date(), |store| {
        let (_, rows) = today_rows(store, context.settings_path, now)?;
        if preview_token(now.date(), &rows, &report) != input.preview_token {
            return Err(ReportError::StaleSelection);
        }
        compose(now.date(), &rows, &today_ids, &report)
    })?;

    let username = mailbox.username.trim().to_string();
    let envelope = Envelope {
        from: report.from.unwrap_or_else(|| username.clone()),
        recipients: report.recipients,
    };
    let account = SmtpAccount {
        host: report.smtp_host,
        port: report.smtp_port,
        security: report.security,
        username,
        password,
    };
    context.transport.send(&mail, &envelope, &account)?;

    let sent = (context.clock)();
    let event = NewEvent::ReportSent {
        done: mail.done_count,
        next: mail.next_count,
    };
    let recorded = context.store.with_store(sent.date(), |store| {
        events::record(store, sent.date(), sent, &[event])
    });
    if let Err(e) = recorded {
        log::warn!("report: recording the send failed: {}", e.kind());
    }
    Ok(SentReport {
        sent_at: sent.format("%H:%M").to_string(),
    })
}

/// Stops waiting for `work` after `deadline`, without stopping it. lettre sets
/// no read timeout until the implicit TLS handshake is over, so a server that
/// accepts the connection and then stays silent would otherwise hold the
/// dialog forever.
pub fn within<T: Send + 'static>(
    deadline: Duration,
    work: impl FnOnce() -> Result<T, ReportError> + Send + 'static,
) -> Result<T, ReportError> {
    let (done, result) = mpsc::channel();
    thread::spawn(move || {
        // Nobody listens any more after the deadline.
        let _ = done.send(work());
    });
    result
        .recv_timeout(deadline)
        .unwrap_or(Err(ReportError::Connect))
}

/// The mailbox of the `mail` block that the `report` block names, ignoring case.
fn sending_mailbox(
    settings_path: Option<&Path>,
    report: &ReportSettings,
) -> Result<Mailbox, ReportError> {
    let path = settings_path.ok_or(ReportError::SettingsInvalid)?;
    let wanted = credential_key(&report.mailbox_host, &report.mailbox_username);
    load_mail(path)
        .map_err(|_| ReportError::MailInvalid)?
        .mailboxes
        .into_iter()
        .find(|m| credential_key(&m.host, &m.username) == wanted)
        .ok_or(ReportError::MailboxMissing)
}
