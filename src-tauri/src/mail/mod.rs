//! "Poczta": the mailbox rules and the IO behind them. `rules` and `sender` are
//! pure; `credentials` is the only code that touches Windows Credential Manager
//! and `imap` the only code that speaks IMAP. `engine` runs the rules.
//!
//! Hosts, usernames, folder names, addresses and passwords never reach a log or
//! an error.

pub mod commands;
pub mod credentials;
pub mod engine;
pub mod imap;
pub mod rules;
pub mod sender;

use serde::Serialize;

use crate::BackgroundFailed;

pub use engine::{start, wake};

/// Why something about a mailbox failed. Kind only: no variant carries a value,
/// so no server text, host, username or password can travel with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "detail")]
pub enum MailError {
    #[error("the host, port or username is not usable")]
    InvalidAccount,
    #[error("the password is empty, too long or has a line break")]
    InvalidPassword,
    #[error("no password is stored for the mailbox")]
    NoPassword,
    #[error("Windows Credential Manager failed")]
    CredentialStore,
    #[error("the mail server cannot be reached")]
    Unreachable,
    #[error("the secure connection could not be established")]
    Tls,
    #[error("the mail server refused the login")]
    Auth,
    #[error("the target folder does not exist")]
    FolderMissing,
    #[error("there is no Trash folder")]
    NoTrash,
    #[error("the mail server cannot move messages safely")]
    NoMoveSupport,
    #[error("the mail server answered unexpectedly")]
    Protocol,
    #[error("the background task failed")]
    Internal,
}

impl MailError {
    /// Variant name, for logs.
    pub fn kind(&self) -> &'static str {
        match self {
            MailError::InvalidAccount => "InvalidAccount",
            MailError::InvalidPassword => "InvalidPassword",
            MailError::NoPassword => "NoPassword",
            MailError::CredentialStore => "CredentialStore",
            MailError::Unreachable => "Unreachable",
            MailError::Tls => "Tls",
            MailError::Auth => "Auth",
            MailError::FolderMissing => "FolderMissing",
            MailError::NoTrash => "NoTrash",
            MailError::NoMoveSupport => "NoMoveSupport",
            MailError::Protocol => "Protocol",
            MailError::Internal => "Internal",
        }
    }
}

impl From<BackgroundFailed> for MailError {
    fn from(_: BackgroundFailed) -> Self {
        MailError::Internal
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [MailError; 12] = [
        MailError::InvalidAccount,
        MailError::InvalidPassword,
        MailError::NoPassword,
        MailError::CredentialStore,
        MailError::Unreachable,
        MailError::Tls,
        MailError::Auth,
        MailError::FolderMissing,
        MailError::NoTrash,
        MailError::NoMoveSupport,
        MailError::Protocol,
        MailError::Internal,
    ];

    #[test]
    fn an_error_serializes_to_its_kind_and_nothing_else() {
        for error in ALL {
            assert_eq!(
                serde_json::to_value(error).unwrap(),
                serde_json::json!({ "kind": error.kind() })
            );
            assert_eq!(format!("{error:?}"), error.kind());
        }
    }
}
