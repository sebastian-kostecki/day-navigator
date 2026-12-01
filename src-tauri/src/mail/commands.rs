//! What "Poczta" asks for: storing and clearing a mailbox's password, whether
//! one is stored, the server's folders, a run now and the status of the runs.
//! The password and folder values are the view's draft, so a mailbox can be
//! set up before its first save; a run uses the saved block. No command
//! returns a password.

use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::MailError;
use super::credentials::{
    CredentialStore, STORED_THIS_RUN, Secret, WindowsCredentials, credential_key,
};
use super::engine::{MailState, MailStatus};
use super::imap::{Folder, MailSession};
use crate::blocking;
use crate::settings::{is_host, is_name};

/// The longest password Credential Manager takes, in bytes.
const PASSWORD_BYTES_MAX: usize = 2560;

/// A mailbox as the view's draft names it.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub host: String,
    pub username: String,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Account(..)")
    }
}

#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PasswordStatus {
    pub key: String,
    pub saved: bool,
}

impl fmt::Debug for PasswordStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PasswordStatus(saved {}, ..)", self.saved)
    }
}

/// The trimmed host and username, if they can name a mailbox.
fn account<'a>(host: &'a str, username: &'a str) -> Result<(&'a str, &'a str), MailError> {
    let (host, username) = (host.trim(), username.trim());
    if is_host(host) && is_name(username) {
        Ok((host, username))
    } else {
        Err(MailError::InvalidAccount)
    }
}

pub(crate) fn set_password(
    store: &dyn CredentialStore,
    host: &str,
    username: &str,
    password: &Secret,
) -> Result<(), MailError> {
    let (host, username) = account(host, username)?;
    let text = password.expose();
    if text.is_empty() || text.len() > PASSWORD_BYTES_MAX || text.chars().any(char::is_control) {
        return Err(MailError::InvalidPassword);
    }
    store.set(&credential_key(host, username), password)
}

pub(crate) fn clear_password(
    store: &dyn CredentialStore,
    host: &str,
    username: &str,
) -> Result<(), MailError> {
    let (host, username) = account(host, username)?;
    store.delete(&credential_key(host, username))
}

/// One answer per mailbox, in their order; an unfinished draft has none stored.
pub(crate) fn password_status(
    store: &dyn CredentialStore,
    mailboxes: &[Account],
) -> Result<Vec<PasswordStatus>, MailError> {
    let stored: Vec<String> = store.keys()?.iter().map(|k| k.to_lowercase()).collect();
    Ok(mailboxes
        .iter()
        .map(|mailbox| {
            let key = credential_key(&mailbox.host, &mailbox.username);
            let saved = account(&mailbox.host, &mailbox.username).is_ok() && stored.contains(&key);
            PasswordStatus { key, saved }
        })
        .collect())
}

/// The server's folders, logging in with the stored password through `connect`.
pub(crate) fn list_folders<S: MailSession>(
    store: &dyn CredentialStore,
    connect: impl FnOnce(&str, u16, &str, &Secret) -> Result<S, MailError>,
    host: &str,
    port: u16,
    username: &str,
) -> Result<Vec<Folder>, MailError> {
    let (host, username) = account(host, username)?;
    if port == 0 {
        return Err(MailError::InvalidAccount);
    }
    let secret = store
        .get(&credential_key(host, username))?
        .ok_or(MailError::NoPassword)?;
    let mut session = connect(host, port, username, &secret)?;
    let folders = session.folders();
    // The folders are in hand; a failed goodbye does not matter.
    let _ = session.logout();
    folders
}

/// After a save of the `mail` block: forgets the passwords of mailboxes that
/// left it. A failure is logged and never fails the save.
pub(crate) fn prune_passwords(settings_path: &Path) {
    if let Err(e) = super::credentials::prune_to_saved(&WindowsCredentials, settings_path) {
        log::warn!("mail: removing old passwords failed ({})", e.kind());
    }
}

/// Runs `work` off the main thread and logs the kind of a failure.
async fn run<T: Send + 'static>(
    what: &'static str,
    work: impl FnOnce() -> Result<T, MailError> + Send + 'static,
) -> Result<T, MailError> {
    let result = blocking(work).await;
    if let Err(e) = &result {
        log::warn!("mail: {what} failed ({})", e.kind());
    }
    result
}

#[tauri::command]
pub async fn set_mail_password(
    host: String,
    username: String,
    password: Secret,
) -> Result<(), MailError> {
    run("storing a password", move || {
        STORED_THIS_RUN.storing(credential_key(&host, &username), || {
            set_password(&WindowsCredentials, &host, &username, &password)
        })
    })
    .await
}

#[tauri::command]
pub async fn clear_mail_password(host: String, username: String) -> Result<(), MailError> {
    run("clearing a password", move || {
        clear_password(&WindowsCredentials, &host, &username)
    })
    .await
}

#[tauri::command]
pub async fn mail_password_status(
    mailboxes: Vec<Account>,
) -> Result<Vec<PasswordStatus>, MailError> {
    run("reading password status", move || {
        password_status(&WindowsCredentials, &mailboxes)
    })
    .await
}

#[tauri::command]
pub async fn list_mail_folders(
    host: String,
    port: u16,
    username: String,
) -> Result<Vec<Folder>, MailError> {
    run("listing folders", move || {
        list_folders(
            &WindowsCredentials,
            super::imap::connect,
            &host,
            port,
            &username,
        )
    })
    .await
}

/// Asks for a pass over the saved mailboxes and returns at once.
#[tauri::command]
pub async fn run_mail_now() -> Result<(), MailError> {
    if super::engine::wake() {
        Ok(())
    } else {
        log::warn!("mail: waking the thread failed");
        Err(MailError::Internal)
    }
}

/// Async so it never runs on the main thread; it returns `Result` because
/// async commands that borrow `State` must.
#[tauri::command]
pub async fn mail_status(state: tauri::State<'_, MailState>) -> Result<MailStatus, MailError> {
    Ok(state.snapshot())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::mail::credentials::FakeCredentials;
    use crate::mail::imap::Stopped;
    use crate::mail::rules::FetchedMessage;

    const MARKER: &str = "leak-marker-command";

    fn secret(text: &str) -> Secret {
        Secret::new(text.to_string())
    }

    fn draft(host: &str, username: &str) -> Account {
        Account {
            host: host.to_string(),
            username: username.to_string(),
        }
    }

    struct Folders(Result<Vec<Folder>, MailError>);

    impl MailSession for Folders {
        fn folders(&mut self) -> Result<Vec<Folder>, MailError> {
            self.0.clone()
        }

        fn fetch_inbox(&mut self) -> Result<Vec<FetchedMessage>, MailError> {
            Err(MailError::Internal)
        }

        fn trash(&mut self, _: &[u32], _: Option<&str>) -> Result<(), Stopped> {
            Err(MailError::Internal.into())
        }

        fn move_to(&mut self, _: &[u32], _: &str) -> Result<(), Stopped> {
            Err(MailError::Internal.into())
        }

        fn logout(self) -> Result<(), MailError> {
            Err(MailError::Unreachable)
        }
    }

    #[test]
    fn a_draft_and_the_saved_block_give_the_same_password() {
        let store = FakeCredentials::default();
        set_password(
            &store,
            " Mail.Example.Test ",
            " Anna@Example.Test ",
            &secret(" pass word "),
        )
        .unwrap();
        let key = "anna@example.test@mail.example.test";
        assert_eq!(store.get(key).unwrap().unwrap().expose(), " pass word ");
        let status = password_status(
            &store,
            &[
                draft("mail.example.test", "anna@example.test"),
                draft("mail.example.test", "jan@example.test"),
                draft("", ""),
            ],
        )
        .unwrap();
        assert_eq!(
            serde_json::to_value(&status).unwrap(),
            json!([
                {"key": key, "saved": true},
                {"key": "jan@example.test@mail.example.test", "saved": false},
                {"key": "@", "saved": false},
            ])
        );
        clear_password(&store, "MAIL.example.test", "anna@example.test").unwrap();
        assert!(store.keys().unwrap().is_empty());
    }

    #[test]
    fn bad_input_stores_nothing() {
        let store = FakeCredentials::default();
        for (host, username) in [
            ("", "anna"),
            ("mail.example.test", "  "),
            ("a@mail.example.test", "anna"),
            ("mail.example.test/x", "anna"),
            ("mail.example.test:993", "anna"),
            ("mail.example.test", "an\r\nna"),
        ] {
            assert_eq!(
                set_password(&store, host, username, &secret("p")),
                Err(MailError::InvalidAccount)
            );
        }
        for password in ["", "a\r\nb", "a\0b", &"x".repeat(2561)] {
            assert_eq!(
                set_password(&store, "mail.example.test", "anna", &secret(password)),
                Err(MailError::InvalidPassword)
            );
        }
        assert!(store.keys().unwrap().is_empty());
    }

    #[test]
    fn folders_are_listed_with_the_stored_password() {
        let store = FakeCredentials::default();
        set_password(&store, "mail.example.test", "anna", &secret("stored")).unwrap();
        let kosz = Folder {
            name: "Kosz".to_string(),
            is_trash: true,
        };
        let found = list_folders(
            &store,
            |host, port, username, secret| {
                assert_eq!(
                    (host, port, username, secret.expose()),
                    ("mail.example.test", 993, "anna", "stored")
                );
                Ok(Folders(Ok(vec![kosz.clone()])))
            },
            " mail.example.test ",
            993,
            "anna ",
        );
        assert_eq!(found, Ok(vec![kosz]));
    }

    #[test]
    fn without_a_password_no_connection_is_made() {
        let never = |_: &str, _: u16, _: &str, _: &Secret| -> Result<Folders, MailError> {
            panic!("must not connect")
        };
        let store = FakeCredentials::default();
        assert_eq!(
            list_folders(&store, never, "mail.example.test", 993, "anna"),
            Err(MailError::NoPassword)
        );
        assert_eq!(
            list_folders(&store, never, "mail.example.test", 0, "anna"),
            Err(MailError::InvalidAccount)
        );
    }

    #[test]
    fn no_failure_shows_the_password_host_or_username() {
        let host = format!("{MARKER}.example.test");
        let store = FakeCredentials::default();
        set_password(&store, &host, MARKER, &secret(MARKER)).unwrap();
        let failing = FakeCredentials::failing();
        let errors = [
            set_password(&failing, &host, MARKER, &secret(MARKER)).unwrap_err(),
            set_password(&store, &host, MARKER, &secret(&format!("{MARKER}\n"))).unwrap_err(),
            set_password(&store, &format!("x/{host}"), MARKER, &secret(MARKER)).unwrap_err(),
            clear_password(&failing, &host, MARKER).unwrap_err(),
            password_status(&failing, &[draft(&host, MARKER)]).unwrap_err(),
            list_folders(
                &store,
                |_, _, _, _| Err::<Folders, _>(MailError::Auth),
                &host,
                993,
                MARKER,
            )
            .unwrap_err(),
            list_folders(
                &store,
                |_, _, _, _| Ok(Folders(Err(MailError::Protocol))),
                &host,
                993,
                MARKER,
            )
            .unwrap_err(),
        ];
        for error in errors {
            let shown = format!(
                "{error:?} {error} {}",
                serde_json::to_string(&error).unwrap()
            );
            assert!(!shown.contains(MARKER), "{shown}");
        }
        let status = password_status(&store, &[draft(&host, MARKER)]).unwrap();
        let shown = format!("{status:?} {:?}", draft(&host, MARKER));
        assert!(!shown.contains(MARKER), "{shown}");
    }
}
