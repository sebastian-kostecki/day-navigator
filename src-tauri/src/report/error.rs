//! Refusals and failures of the day report, serialized for the UI.
//!
//! Invariant: no variant carries a host, address, title, note or path.

use serde::Serialize;

use crate::BackgroundFailed;
use crate::own_tasks::OwnTaskError;
use crate::store::StoreError;
use crate::todo::TodoError;

#[derive(Debug, Clone, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "detail")]
pub enum ReportError {
    #[error("the report is not configured")]
    NotConfigured,
    #[error("the report settings block is invalid")]
    SettingsInvalid,
    #[error("the mail settings block is invalid")]
    MailInvalid,
    #[error("the sending mailbox is not among the mailboxes")]
    MailboxMissing,
    #[error("the report has no items")]
    Empty,
    #[error("the report changed since its preview")]
    StaleSelection,
    #[error("no password is stored for the sending mailbox")]
    NoPassword,
    #[error("cannot connect to the mail server")]
    Connect,
    #[error("the secure connection failed")]
    Tls,
    #[error("the mail server refused the login")]
    Auth,
    #[error("the mail server refused the message")]
    Rejected,
    #[error("the mail server cannot take the message now")]
    TryLater,
    #[error("a report is already being sent")]
    Busy,
    #[error("app data store error: {0}")]
    Store(StoreError),
}

impl ReportError {
    /// The variant name (the store's own kind for `Store`), for logs.
    pub fn kind(&self) -> &'static str {
        match self {
            ReportError::NotConfigured => "NotConfigured",
            ReportError::SettingsInvalid => "SettingsInvalid",
            ReportError::MailInvalid => "MailInvalid",
            ReportError::MailboxMissing => "MailboxMissing",
            ReportError::Empty => "Empty",
            ReportError::StaleSelection => "StaleSelection",
            ReportError::NoPassword => "NoPassword",
            ReportError::Connect => "Connect",
            ReportError::Tls => "Tls",
            ReportError::Auth => "Auth",
            ReportError::Rejected => "Rejected",
            ReportError::TryLater => "TryLater",
            ReportError::Busy => "Busy",
            ReportError::Store(s) => s.kind(),
        }
    }
}

impl From<StoreError> for ReportError {
    fn from(e: StoreError) -> Self {
        ReportError::Store(e)
    }
}

impl From<BackgroundFailed> for ReportError {
    fn from(_: BackgroundFailed) -> Self {
        ReportError::Store(StoreError::Io {
            kind: "background task failed".into(),
        })
    }
}

impl From<TodoError> for ReportError {
    fn from(e: TodoError) -> Self {
        match e {
            TodoError::Store(e) => ReportError::Store(e),
            _ => ReportError::Store(StoreError::Sql {
                reason: "todo state unreadable".into(),
            }),
        }
    }
}

impl From<OwnTaskError> for ReportError {
    fn from(e: OwnTaskError) -> Self {
        match e {
            OwnTaskError::Store(e) => ReportError::Store(e),
            _ => ReportError::Store(StoreError::Sql {
                reason: "own task state unreadable".into(),
            }),
        }
    }
}
