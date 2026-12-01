//! IMAP passwords in Windows Credential Manager: one generic credential per
//! mailbox under [`TARGET_PREFIX`]. The only code that touches Credential
//! Manager; no other credential is read, written or deleted. Tests use the
//! in-memory [`FakeCredentials`], never the real store.
//!
//! A password leaves this module only as a [`Secret`] for the IMAP login. It is
//! never returned to the webview.

use std::collections::{BTreeSet, HashSet};
use std::fmt;
use std::path::Path;
use std::sync::atomic::{Ordering, compiler_fence};
use std::sync::{Mutex, MutexGuard};

use serde::Deserialize;

use super::MailError;
use crate::settings::{MailSettings, load_mail, load_saved_mail};

/// Every target the app owns starts with this; the rest is [`credential_key`].
pub const TARGET_PREFIX: &str = "com.sebas.day-navigator/mail/";

/// A password. `Debug` shows nothing, there is no `Display` or `Serialize`, and
/// its buffer is zeroed on drop.
#[derive(Clone, PartialEq, Eq, Deserialize)]
#[serde(transparent)]
pub struct Secret(String);

impl Secret {
    pub fn new(text: String) -> Self {
        Secret(text)
    }

    /// The password itself, for the store and the login only.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Secret(..)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        // SAFETY: zero bytes are valid UTF-8, and each pointer comes from a
        // live exclusive reference.
        for byte in unsafe { self.0.as_bytes_mut() } {
            unsafe { std::ptr::write_volatile(byte, 0) };
        }
        compiler_fence(Ordering::SeqCst);
    }
}

/// The key of a mailbox. Another host or username is another mailbox; their
/// case and surrounding spaces do not matter.
pub fn credential_key(host: &str, username: &str) -> String {
    format!(
        "{}@{}",
        username.trim().to_lowercase(),
        host.trim().to_lowercase()
    )
}

/// The store of the app's mail passwords, by [`credential_key`].
pub trait CredentialStore {
    fn set(&self, key: &str, secret: &Secret) -> Result<(), MailError>;
    fn get(&self, key: &str) -> Result<Option<Secret>, MailError>;
    /// Deleting what is not there succeeds.
    fn delete(&self, key: &str) -> Result<(), MailError>;
    /// The keys that have a password; no password is read.
    fn keys(&self) -> Result<Vec<String>, MailError>;
}

/// Deletes every stored password whose key is not in `keep`.
pub fn prune(store: &dyn CredentialStore, keep: &[String]) -> Result<(), MailError> {
    let keep: HashSet<String> = keep.iter().map(|key| key.to_lowercase()).collect();
    for key in store.keys()? {
        if !keep.contains(&key.to_lowercase()) {
            store.delete(&key)?;
        }
    }
    Ok(())
}

/// After the `mail` block was saved to `settings_path`: deletes the passwords of
/// mailboxes no longer in it. A block that cannot be read deletes nothing.
pub fn prune_to_saved(store: &dyn CredentialStore, settings_path: &Path) -> Result<(), MailError> {
    let Ok(settings) = load_mail(settings_path) else {
        return Ok(());
    };
    prune(store, &keys_of(&settings))
}

fn keys_of(settings: &MailSettings) -> Vec<String> {
    settings
        .mailboxes
        .iter()
        .map(|mailbox| credential_key(&mailbox.host, &mailbox.username))
        .collect()
}

/// The keys of the passwords stored since the app started: those of drafts not
/// saved yet must outlive the start-up prune. The lock keeps storing and that
/// prune apart.
#[derive(Default)]
pub struct StoredThisRun(Mutex<BTreeSet<String>>);

/// The app's own, shared by `set_mail_password` and the start-up prune.
pub static STORED_THIS_RUN: StoredThisRun = StoredThisRun::new();

impl StoredThisRun {
    pub const fn new() -> Self {
        StoredThisRun(Mutex::new(BTreeSet::new()))
    }

    fn lock(&self) -> MutexGuard<'_, BTreeSet<String>> {
        // A set of keys cannot be left half-changed, so a poisoned one is good.
        self.0.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Runs `store`, which stores the password of `key`, and remembers the key
    /// when it succeeded.
    pub fn storing(
        &self,
        key: String,
        store: impl FnOnce() -> Result<(), MailError>,
    ) -> Result<(), MailError> {
        let mut stored = self.lock();
        store()?;
        stored.insert(key);
        Ok(())
    }
}

/// Once at app start: deletes the passwords left by drafts never saved. Only
/// when `settings_path` holds a valid `mail` block; without one every password
/// would look unused, so nothing is deleted.
pub fn prune_at_start(
    store: &dyn CredentialStore,
    settings_path: &Path,
    this_run: &StoredThisRun,
) -> Result<(), MailError> {
    let stored = this_run.lock();
    let Some(settings) = load_saved_mail(settings_path) else {
        return Ok(());
    };
    let mut keep = keys_of(&settings);
    keep.extend(stored.iter().cloned());
    prune(store, &keep)
}

#[cfg(windows)]
pub use windows_store::WindowsCredentials;

#[cfg(windows)]
mod windows_store {
    use std::ptr;

    use windows_sys::Win32::Foundation::{ERROR_NOT_FOUND, GetLastError};
    use windows_sys::Win32::Security::Credentials::{
        CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredEnumerateW,
        CredFree, CredReadW, CredWriteW,
    };

    use super::{CredentialStore, Secret, TARGET_PREFIX};
    use crate::mail::MailError;

    /// The real store.
    pub struct WindowsCredentials;

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// The target name of `key`. A NUL would cut it short, so it is refused.
    fn target(key: &str) -> Result<Vec<u16>, MailError> {
        if key.contains('\0') {
            return Err(MailError::CredentialStore);
        }
        Ok(wide(&format!("{TARGET_PREFIX}{key}")))
    }

    /// Whether the call that just failed did so because nothing is there.
    fn not_found() -> bool {
        // SAFETY: reads the calling thread's last error.
        unsafe { GetLastError() == ERROR_NOT_FOUND }
    }

    /// # Safety
    /// `text` is null or a NUL-terminated UTF-16 string.
    unsafe fn string_at(text: *const u16) -> String {
        if text.is_null() {
            return String::new();
        }
        let mut length = 0;
        // SAFETY: every unit up to and including the NUL is readable.
        unsafe {
            while *text.add(length) != 0 {
                length += 1;
            }
            String::from_utf16_lossy(std::slice::from_raw_parts(text, length))
        }
    }

    impl CredentialStore for WindowsCredentials {
        fn set(&self, key: &str, secret: &Secret) -> Result<(), MailError> {
            let mut name = target(key)?;
            let blob = secret.expose().as_bytes();
            let credential = CREDENTIALW {
                Type: CRED_TYPE_GENERIC,
                TargetName: name.as_mut_ptr(),
                CredentialBlobSize: u32::try_from(blob.len())
                    .map_err(|_| MailError::InvalidPassword)?,
                // The API only reads the blob.
                CredentialBlob: blob.as_ptr().cast_mut(),
                Persist: CRED_PERSIST_LOCAL_MACHINE,
                ..Default::default()
            };
            // SAFETY: `name` and `blob` outlive the call.
            if unsafe { CredWriteW(&credential, 0) } == 0 {
                return Err(MailError::CredentialStore);
            }
            Ok(())
        }

        fn get(&self, key: &str) -> Result<Option<Secret>, MailError> {
            let name = target(key)?;
            let mut found: *mut CREDENTIALW = ptr::null_mut();
            // SAFETY: `name` is NUL-terminated; `found` receives a buffer that
            // is freed below.
            if unsafe { CredReadW(name.as_ptr(), CRED_TYPE_GENERIC, 0, &mut found) } == 0 {
                return if not_found() {
                    Ok(None)
                } else {
                    Err(MailError::CredentialStore)
                };
            }
            // SAFETY: after success `found` points at one credential whose blob
            // holds `CredentialBlobSize` bytes.
            let text = unsafe {
                let credential = &*found;
                let bytes = if credential.CredentialBlob.is_null() {
                    &[][..]
                } else {
                    std::slice::from_raw_parts(
                        credential.CredentialBlob,
                        credential.CredentialBlobSize as usize,
                    )
                };
                let text = std::str::from_utf8(bytes).map(str::to_string);
                CredFree(found.cast_const().cast());
                text
            };
            // A blob that is not UTF-8 was not written by this app.
            text.map(|text| Some(Secret::new(text)))
                .map_err(|_| MailError::CredentialStore)
        }

        fn delete(&self, key: &str) -> Result<(), MailError> {
            let name = target(key)?;
            // SAFETY: `name` is NUL-terminated.
            if unsafe { CredDeleteW(name.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 && !not_found() {
                return Err(MailError::CredentialStore);
            }
            Ok(())
        }

        fn keys(&self) -> Result<Vec<String>, MailError> {
            let filter = wide(&format!("{TARGET_PREFIX}*"));
            let mut count = 0;
            let mut list: *mut *mut CREDENTIALW = ptr::null_mut();
            // SAFETY: `filter` is NUL-terminated; `list` receives a buffer that
            // is freed below.
            if unsafe { CredEnumerateW(filter.as_ptr(), 0, &mut count, &mut list) } == 0 {
                return if not_found() {
                    Ok(Vec::new())
                } else {
                    Err(MailError::CredentialStore)
                };
            }
            // SAFETY: after success `list` holds `count` pointers to
            // credentials with NUL-terminated target names.
            let keys = unsafe {
                let keys = std::slice::from_raw_parts(list, count as usize)
                    .iter()
                    .map(|&credential| &*credential)
                    .filter(|credential| credential.Type == CRED_TYPE_GENERIC)
                    .filter_map(|credential| {
                        let name = string_at(credential.TargetName);
                        name.strip_prefix(TARGET_PREFIX).map(str::to_string)
                    })
                    .collect();
                CredFree(list.cast_const().cast());
                keys
            };
            Ok(keys)
        }
    }
}

#[cfg(any(test, feature = "test-support"))]
pub use fake::FakeCredentials;

#[cfg(any(test, feature = "test-support"))]
mod fake {
    use std::collections::BTreeMap;
    use std::sync::{Mutex, MutexGuard};

    use super::{CredentialStore, Secret};
    use crate::mail::MailError;

    /// The in-memory store of the tests.
    #[derive(Default)]
    pub struct FakeCredentials {
        entries: Mutex<BTreeMap<String, Secret>>,
        failing: bool,
    }

    impl FakeCredentials {
        /// A store where every call fails.
        pub fn failing() -> Self {
            FakeCredentials {
                failing: true,
                ..Self::default()
            }
        }

        fn entries(&self) -> Result<MutexGuard<'_, BTreeMap<String, Secret>>, MailError> {
            if self.failing {
                return Err(MailError::CredentialStore);
            }
            Ok(self.entries.lock().unwrap_or_else(|p| p.into_inner()))
        }
    }

    impl CredentialStore for FakeCredentials {
        fn set(&self, key: &str, secret: &Secret) -> Result<(), MailError> {
            self.entries()?.insert(key.to_string(), secret.clone());
            Ok(())
        }

        fn get(&self, key: &str) -> Result<Option<Secret>, MailError> {
            Ok(self.entries()?.get(key).cloned())
        }

        fn delete(&self, key: &str) -> Result<(), MailError> {
            self.entries()?.remove(key);
            Ok(())
        }

        fn keys(&self) -> Result<Vec<String>, MailError> {
            Ok(self.entries()?.keys().cloned().collect())
        }
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use serde_json::json;

    use super::*;
    use crate::settings::commands::{
        MailForm, MailboxForm, SaveRequest, SectionInput, SettingsWriteLock, read_view,
        save_section,
    };

    fn secret(text: &str) -> Secret {
        Secret::new(text.to_string())
    }

    #[test]
    fn set_get_and_delete() {
        let store = FakeCredentials::default();
        let key = credential_key("mail.example.test", "anna@example.test");
        assert_eq!(store.get(&key), Ok(None));
        store.set(&key, &secret("first")).unwrap();
        store.set(&key, &secret("second")).unwrap();
        assert_eq!(store.get(&key).unwrap().unwrap().expose(), "second");
        assert_eq!(store.keys().unwrap(), std::slice::from_ref(&key));
        store.delete(&key).unwrap();
        store.delete(&key).unwrap();
        assert_eq!(store.get(&key), Ok(None));
        assert!(store.keys().unwrap().is_empty());
    }

    #[test]
    fn the_key_ignores_case_and_surrounding_spaces() {
        let key = credential_key("mail.example.test", "anna@example.test");
        assert_eq!(key, "anna@example.test@mail.example.test");
        assert_eq!(
            credential_key(" Mail.Example.TEST ", "\tANNA@example.Test "),
            key
        );
        assert_ne!(
            credential_key("mail2.example.test", "anna@example.test"),
            key
        );
        assert_ne!(credential_key("mail.example.test", "jan@example.test"), key);
    }

    #[test]
    fn prune_deletes_only_what_is_not_kept() {
        let store = FakeCredentials::default();
        for key in ["anna@a.example.test", "jan@b.example.test"] {
            store.set(key, &secret("x")).unwrap();
        }
        prune(&store, &["Anna@A.Example.Test".to_string()]).unwrap();
        assert_eq!(store.keys().unwrap(), ["anna@a.example.test"]);
        prune(&store, &[]).unwrap();
        assert!(store.keys().unwrap().is_empty());
        assert_eq!(
            prune(&FakeCredentials::failing(), &[]),
            Err(MailError::CredentialStore)
        );
    }

    fn mailbox_form(host: &str, username: &str) -> MailboxForm {
        serde_json::from_value(json!({
            "label": "",
            "host": host,
            "port": "",
            "username": username,
            "enabled": true,
            "trashFolder": "",
            "deleteRules": [],
            "moveRules": []
        }))
        .unwrap()
    }

    fn save(path: &Path, mailboxes: Vec<MailboxForm>) {
        let fingerprints = read_view(path).unwrap().sections.mail.fingerprints;
        let request = SaveRequest {
            section: SectionInput::Mail(MailForm { mailboxes }),
            fingerprints,
            replace_invalid: false,
        };
        save_section(path, &SettingsWriteLock::default(), &request).unwrap();
    }

    #[test]
    fn after_a_save_the_passwords_of_removed_mailboxes_are_gone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = FakeCredentials::default();
        // Set from the drafts, before any save: as typed, spaces and case.
        let anna = credential_key(" Mail.Example.Test ", "Anna@example.test ");
        let jan = credential_key("mail.example.test", "jan@example.test");
        store.set(&anna, &secret("a")).unwrap();
        store.set(&jan, &secret("j")).unwrap();

        save(
            &path,
            vec![
                mailbox_form(" Mail.Example.Test ", "Anna@example.test "),
                mailbox_form("mail.example.test", "jan@example.test"),
            ],
        );
        prune_to_saved(&store, &path).unwrap();
        assert_eq!(store.keys().unwrap(), [anna.clone(), jan]);

        // Jan removed.
        save(
            &path,
            vec![mailbox_form("mail.example.test", "anna@example.test")],
        );
        prune_to_saved(&store, &path).unwrap();
        assert_eq!(store.keys().unwrap(), std::slice::from_ref(&anna));

        // Another host is another mailbox.
        save(
            &path,
            vec![mailbox_form("mail2.example.test", "anna@example.test")],
        );
        prune_to_saved(&store, &path).unwrap();
        assert!(store.keys().unwrap().is_empty());
    }

    #[test]
    fn a_block_that_cannot_be_read_deletes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = FakeCredentials::default();
        store.set("anna@mail.example.test", &secret("a")).unwrap();
        for text in ["{ not json", r#"{"version":1,"mail":"nope"}"#] {
            fs::write(&path, text).unwrap();
            prune_to_saved(&store, &path).unwrap();
            assert_eq!(store.keys().unwrap().len(), 1, "{text}");
        }
    }

    /// A store holding a password for each of `keys`.
    fn holding(keys: &[&str]) -> FakeCredentials {
        let store = FakeCredentials::default();
        for key in keys {
            store.set(key, &secret("x")).unwrap();
        }
        store
    }

    const ANNA: &str = "anna@example.test@mail.example.test";
    const GONE: &str = "jan@example.test@mail.example.test";

    #[test]
    fn at_start_a_valid_block_forgets_the_passwords_outside_it() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        save(
            &path,
            vec![mailbox_form("mail.example.test", "anna@example.test")],
        );
        let store = holding(&[ANNA, GONE]);
        prune_at_start(&store, &path, &StoredThisRun::new()).unwrap();
        assert_eq!(store.keys().unwrap(), [ANNA]);

        // A saved block with no mailbox is still a block.
        for text in [
            r#"{"version":1,"mail":{"mailboxes":[]}}"#,
            r#"{"version":1,"mail":{}}"#,
        ] {
            fs::write(&path, text).unwrap();
            let store = holding(&[ANNA]);
            prune_at_start(&store, &path, &StoredThisRun::new()).unwrap();
            assert!(store.keys().unwrap().is_empty(), "{text}");
        }

        assert_eq!(
            prune_at_start(&FakeCredentials::failing(), &path, &StoredThisRun::new()),
            Err(MailError::CredentialStore)
        );
    }

    #[test]
    fn at_start_without_a_usable_block_nothing_is_deleted() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let store = holding(&[ANNA, GONE]);
        let check = |what: &str| {
            prune_at_start(&store, &path, &StoredThisRun::new()).unwrap();
            assert_eq!(store.keys().unwrap().len(), 2, "{what}");
        };
        check("no file");
        for text in [
            "{ not json",
            r#"{"mail":{"mailboxes":[]}}"#,
            r#"{"version":2,"mail":{"mailboxes":[]}}"#,
            r#"{"version":1}"#,
            r#"{"version":1,"mail":null}"#,
            r#"{"version":1,"mail":"nope"}"#,
            r#"{"version":1,"mail":{"mailboxes":[{"host":""}]}}"#,
        ] {
            fs::write(&path, text).unwrap();
            check(text);
        }
    }

    #[test]
    fn at_start_a_password_stored_since_the_start_stays() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        fs::write(&path, r#"{"version":1,"mail":{"mailboxes":[]}}"#).unwrap();
        let store = holding(&[GONE]);
        let this_run = StoredThisRun::new();
        // The draft of a new mailbox, as `set_mail_password` stores it.
        this_run
            .storing(ANNA.to_string(), || store.set(ANNA, &secret("a")))
            .unwrap();
        assert_eq!(
            this_run.storing(GONE.to_string(), || Err(MailError::CredentialStore)),
            Err(MailError::CredentialStore)
        );
        prune_at_start(&store, &path, &this_run).unwrap();
        assert_eq!(store.keys().unwrap(), [ANNA]);
    }

    #[test]
    fn debug_of_a_secret_shows_nothing_of_it() {
        let secret: Secret = serde_json::from_value(json!("LEAK-MARKER-SECRET")).unwrap();
        assert_eq!(secret.expose(), "LEAK-MARKER-SECRET");
        assert_eq!(format!("{secret:?}"), "Secret(..)");
        assert_eq!(format!("{:?}", Some(secret)), "Some(Secret(..))");
    }
}
