//! The top-level `report` block of `settings.json`: where the day report is sent
//! from and to whom. Read on its own like the `issueNotes` block. It holds no
//! password.
//!
//! Everything in it (hosts, addresses, subject, footer) is work data: no message
//! carries a value and `Debug` shows none.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use super::SUPPORTED_VERSION;
use super::field_error::{FieldError, checked, object_with_keys, present};
use super::mail::{is_host, is_name};
use crate::report::smtp::parses_as_address;

pub const DEFAULT_REPORT_SUBJECT: &str = "Raport: {date}";
const RECIPIENTS_MAX: usize = 20;
const ADDRESS_CHARS_MAX: usize = 254;
const SUBJECT_CHARS_MAX: usize = 200;
const FOOTER_CHARS_MAX: usize = 1000;
const DATE_PLACEHOLDER: &str = "{date}";

const NOT_AN_ADDRESS: &str = "To nie jest poprawny adres e-mail.";

/// How the SMTP connection is secured. There is no plaintext mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpSecurity {
    /// TLS from the first byte.
    Tls,
    /// STARTTLS, required.
    Starttls,
}

impl SmtpSecurity {
    /// The value in `settings.json`.
    pub fn as_str(self) -> &'static str {
        match self {
            SmtpSecurity::Tls => "tls",
            SmtpSecurity::Starttls => "starttls",
        }
    }

    fn parse(text: &str) -> Option<SmtpSecurity> {
        match text {
            "tls" => Some(SmtpSecurity::Tls),
            "starttls" => Some(SmtpSecurity::Starttls),
            _ => None,
        }
    }
}

/// The report's configuration. `mailbox_host` and `mailbox_username` name a
/// mailbox of the `mail` block; whether it is there is checked at use time.
#[derive(Clone, PartialEq, Eq)]
pub struct ReportSettings {
    pub mailbox_host: String,
    pub mailbox_username: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub security: SmtpSecurity,
    /// `None` is the mailbox username.
    pub from: Option<String>,
    pub recipients: Vec<String>,
    /// May hold `{date}`.
    pub subject: String,
    /// Plain text.
    pub footer: String,
}

impl fmt::Debug for ReportSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ReportSettings(..)")
    }
}

/// The `report` block (or the file around it) is invalid. Carries no detail:
/// serde errors can quote the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReportSettingsInvalid;

/// Reads only the top-level `report` block, on its own. Shape:
///
/// ```json
/// "report": {
///   "mailbox": { "host": "imap.example.test", "username": "anna@example.test" },
///   "smtpHost": "smtp.example.test", "smtpPort": 587, "security": "starttls",
///   "from": null, "recipients": ["lead@example.test"],
///   "subject": "Raport: {date}", "footer": "Anna\nZespół"
/// }
/// ```
///
/// A missing file, an absent or `null` block is `Ok(None)` (not configured).
/// Anything else wrong, a file-level problem included, is
/// `ReportSettingsInvalid`.
pub fn load_report(path: &Path) -> Result<Option<ReportSettings>, ReportSettingsInvalid> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(ReportSettingsInvalid),
    };
    let bytes = bytes
        .strip_prefix(&[0xEF, 0xBB, 0xBF][..])
        .unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| ReportSettingsInvalid)?;
    let value: Value = serde_json::from_str(text).map_err(|_| ReportSettingsInvalid)?;
    if value.get("version").and_then(|v| v.as_u64()) != Some(SUPPORTED_VERSION) {
        return Err(ReportSettingsInvalid);
    }
    let Some(block) = value.get("report") else {
        return Ok(None);
    };
    validate_report(block).map_err(|_| ReportSettingsInvalid)
}

/// Checks a `report` block, reporting every bad field; `null` is `Ok(None)`
/// (not configured). No message carries a value.
pub fn validate_report(block: &Value) -> Result<Option<ReportSettings>, Vec<FieldError>> {
    if block.is_null() {
        return Ok(None);
    }
    let keys = [
        "mailbox",
        "smtpHost",
        "smtpPort",
        "security",
        "from",
        "recipients",
        "subject",
        "footer",
    ];
    let map = object_with_keys(block, "report", &keys).map_err(|e| vec![e])?;
    let mut errors = Vec::new();
    let mailbox = mailbox(map, &mut errors);
    let smtp_host = present(map, "smtpHost")
        .and_then(Value::as_str)
        .filter(|t| is_host(t));
    if smtp_host.is_none() {
        errors.push(FieldError::new(
            "report.smtpHost",
            "Podaj samą nazwę serwera, bez protokołu, ścieżki i spacji.",
        ));
    }
    let smtp_port = present(map, "smtpPort")
        .and_then(Value::as_u64)
        .and_then(|n| u16::try_from(n).ok())
        .filter(|&n| n > 0);
    if smtp_port.is_none() {
        errors.push(FieldError::new(
            "report.smtpPort",
            "Podaj port od 1 do 65535.",
        ));
    }
    let security = present(map, "security")
        .and_then(Value::as_str)
        .and_then(SmtpSecurity::parse);
    if security.is_none() {
        errors.push(FieldError::new(
            "report.security",
            "Wybierz tls albo starttls.",
        ));
    }
    let from = match present(map, "from") {
        None => None,
        Some(v) => {
            let from = v.as_str().filter(|t| is_address(t));
            if from.is_none() {
                errors.push(FieldError::new("report.from", NOT_AN_ADDRESS));
            }
            from.map(str::to_string)
        }
    };
    // Without a From the mailbox username is the sender, so it must be one.
    let username_sends = present(map, "from").is_none();
    if username_sends
        && mailbox
            .as_ref()
            .is_some_and(|(_, username)| !is_address(username.trim()))
    {
        errors.push(FieldError::new(
            "report.from",
            "Nazwa użytkownika skrzynki nie jest adresem — podaj adres nadawcy.",
        ));
    }
    let recipients = recipients(present(map, "recipients"), &mut errors);
    let subject = present(map, "subject")
        .and_then(Value::as_str)
        .map_or(Err("Podaj temat."), |t| check_subject(t).map(|()| t))
        .map_err(|message| errors.push(FieldError::new("report.subject", message)))
        .ok();
    let footer = match present(map, "footer") {
        None => String::new(),
        Some(Value::String(text)) if text.chars().count() <= FOOTER_CHARS_MAX => text.clone(),
        Some(_) => {
            errors.push(FieldError::new(
                "report.footer",
                "Stopka może mieć najwyżej 1000 znaków.",
            ));
            String::new()
        }
    };
    match (mailbox, smtp_host, smtp_port, security, subject) {
        (
            Some((mailbox_host, mailbox_username)),
            Some(smtp_host),
            Some(smtp_port),
            Some(security),
            Some(subject),
        ) => checked(
            Some(ReportSettings {
                mailbox_host,
                mailbox_username,
                smtp_host: smtp_host.to_string(),
                smtp_port,
                security,
                from,
                recipients,
                subject: subject.to_string(),
                footer,
            }),
            errors,
        ),
        _ => Err(errors),
    }
}

/// The `(host, username)` under `mailbox`; one error covers both, as the dialog
/// picks them together.
fn mailbox(map: &Map<String, Value>, errors: &mut Vec<FieldError>) -> Option<(String, String)> {
    const FIELD: &str = "report.mailbox";
    let found = present(map, "mailbox").map(|v| object_with_keys(v, FIELD, &["host", "username"]));
    let pair = match found {
        Some(Err(e)) => {
            errors.push(e);
            return None;
        }
        Some(Ok(mailbox)) => {
            let name = |key| {
                present(mailbox, key)
                    .and_then(Value::as_str)
                    .filter(|t| is_name(t))
                    .map(str::to_string)
            };
            name("host").zip(name("username"))
        }
        None => None,
    };
    if pair.is_none() {
        errors.push(FieldError::new(FIELD, "Wybierz skrzynkę."));
    }
    pair
}

/// 1 to 20 addresses, none twice ignoring case.
fn recipients(value: Option<&Value>, errors: &mut Vec<FieldError>) -> Vec<String> {
    const FIELD: &str = "report.recipients";
    let entries = match value {
        None => &[][..],
        Some(Value::Array(entries)) => entries.as_slice(),
        Some(_) => {
            errors.push(FieldError::new(FIELD, "Oczekiwano listy."));
            return Vec::new();
        }
    };
    if entries.is_empty() {
        errors.push(FieldError::new(
            FIELD,
            "Podaj co najmniej jednego odbiorcę.",
        ));
    }
    if entries.len() > RECIPIENTS_MAX {
        errors.push(FieldError::new(FIELD, "Najwyżej 20 odbiorców."));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        match entry.as_str().filter(|t| is_address(t)) {
            Some(text) if seen.insert(text.to_lowercase()) => out.push(text.to_string()),
            Some(_) => errors.push(FieldError::at(
                FIELD,
                index,
                "Ten adres jest już na liście.",
            )),
            None => errors.push(FieldError::at(FIELD, index, NOT_AN_ADDRESS)),
        }
    }
    out
}

/// One `@` with something on both sides, no whitespace or control characters
/// (so nothing can break out of a mail header), at most 254 characters, and
/// accepted by the sender.
fn is_address(text: &str) -> bool {
    text.chars().count() <= ADDRESS_CHARS_MAX
        && !text.chars().any(|c| c.is_whitespace() || c.is_control())
        && text.split_once('@').is_some_and(|(local, domain)| {
            !local.is_empty() && !domain.is_empty() && !domain.contains('@')
        })
        && parses_as_address(text)
}

/// The subject template rules; the first one broken is the message.
fn check_subject(text: &str) -> Result<(), &'static str> {
    if text.trim().is_empty() {
        return Err("Podaj temat.");
    }
    if text.chars().count() > SUBJECT_CHARS_MAX {
        return Err("Temat może mieć najwyżej 200 znaków.");
    }
    // CR and LF among them: the subject becomes a mail header.
    if text.chars().any(char::is_control) {
        return Err("Temat musi być jedną linią.");
    }
    if text.replace(DATE_PLACEHOLDER, "").contains(['{', '}']) {
        return Err("Jedyny dozwolony znacznik to {date}.");
    }
    Ok(())
}
