//! The top-level `mail` block of `settings.json`: the mailboxes of "Poczta" and
//! their rules. Read on its own like the `autostart` block. It holds no
//! password.
//!
//! Everything in it (labels, hosts, usernames, folder names, sender patterns)
//! is work data: no message carries a value and `Debug` shows none.

use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use super::SUPPORTED_VERSION;
use super::document::fingerprint;
use super::field_error::{FieldError, NOT_TRUE_OR_FALSE, checked, object_with_keys, present};
use crate::mail::rules::{DeleteRule, MoveRule, Rules};

pub const DEFAULT_MAIL_PORT: u16 = 993;
const MAILBOXES_MAX: usize = 10;
const RULES_MAX: usize = 50;
const LABEL_CHARS_MAX: usize = 60;
const FROM_CHARS_MAX: usize = 254;
const OLDER_THAN_DAYS_MAX: u64 = 3650;

const NOT_A_LIST: &str = "Oczekiwano listy.";

/// One mailbox with its rules. `(username, host)`, ignoring case, is unique
/// within the block.
#[derive(Clone, PartialEq, Eq)]
pub struct Mailbox {
    pub label: String,
    pub host: String,
    pub port: u16,
    pub username: String,
    pub enabled: bool,
    /// `None` is the server's own Trash folder.
    pub trash_folder: Option<String>,
    pub rules: Rules,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct MailSettings {
    pub mailboxes: Vec<Mailbox>,
}

impl fmt::Debug for Mailbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Mailbox(..)")
    }
}

impl fmt::Debug for MailSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("MailSettings(..)")
    }
}

/// The `mail` block (or the file around it) is invalid. Carries no detail:
/// serde errors can quote the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MailSettingsInvalid;

/// Reads only the top-level `mail` block, on its own. Shape:
///
/// ```json
/// "mail": { "mailboxes": [ {
///   "label": "Praca", "host": "mail.example.test", "port": 993,
///   "username": "anna@example.test", "enabled": true, "trashFolder": null,
///   "deleteRules": [ { "from": "*@shop.example.test", "olderThanDays": 30 } ],
///   "moveRules": [ { "from": "jan@example.test", "folder": "Foldery/Testy" } ]
/// } ] }
/// ```
///
/// A missing file, an absent or `null` block is no mailboxes. Anything else
/// wrong, a file-level problem included, is `MailSettingsInvalid`.
pub fn load_mail(path: &Path) -> Result<MailSettings, MailSettingsInvalid> {
    load_mail_marked(path).map(|(settings, _)| settings)
}

/// [`load_mail`] plus the fingerprint of the block that was read, the same mark
/// the settings view gives for `mail`.
pub fn load_mail_marked(path: &Path) -> Result<(MailSettings, String), MailSettingsInvalid> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((MailSettings::default(), fingerprint(None)));
        }
        Err(_) => return Err(MailSettingsInvalid),
    };
    let value = parse_file(&bytes)?;
    let block = value.get("mail");
    let settings = match block {
        None => MailSettings::default(),
        Some(block) => validate_mail(block).map_err(|_| MailSettingsInvalid)?,
    };
    Ok((settings, fingerprint(block)))
}

/// The whole file, if it is JSON of the supported version.
fn parse_file(bytes: &[u8]) -> Result<Value, MailSettingsInvalid> {
    let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| MailSettingsInvalid)?;
    let value: Value = serde_json::from_str(text).map_err(|_| MailSettingsInvalid)?;
    if value.get("version").and_then(|v| v.as_u64()) != Some(SUPPORTED_VERSION) {
        return Err(MailSettingsInvalid);
    }
    Ok(value)
}

/// The `mail` block only when the file at `path` really holds a valid one. Unlike
/// [`load_mail`], a missing file or block is `None`, not "no mailboxes".
pub fn load_saved_mail(path: &Path) -> Option<MailSettings> {
    let value = parse_file(&fs::read(path).ok()?).ok()?;
    let block = value.get("mail").filter(|block| !block.is_null())?;
    validate_mail(block).ok()
}

/// Checks a `mail` block, reporting every bad field; `null` is no mailboxes.
/// An error inside a mailbox carries its place in `path`: `[mailbox]` or
/// `[mailbox, rule]`.
pub fn validate_mail(block: &Value) -> Result<MailSettings, Vec<FieldError>> {
    const FIELD: &str = "mail.mailboxes";
    if block.is_null() {
        return Ok(MailSettings::default());
    }
    let map = object_with_keys(block, "mail", &["mailboxes"]).map_err(|e| vec![e])?;
    let entries = match present(map, "mailboxes") {
        None => &[][..],
        Some(Value::Array(entries)) => entries.as_slice(),
        Some(_) => return Err(vec![FieldError::new(FIELD, NOT_A_LIST)]),
    };
    let mut errors = Vec::new();
    if entries.len() > MAILBOXES_MAX {
        errors.push(FieldError::new(FIELD, "Najwyżej 10 skrzynek."));
    }
    let mut seen = HashSet::new();
    let mut mailboxes = Vec::with_capacity(entries.len());
    for (index, entry) in entries.iter().enumerate() {
        mailboxes.extend(mailbox(entry, index, &mut seen, &mut errors));
    }
    checked(MailSettings { mailboxes }, errors)
}

/// One mailbox; `None` when any of its single-value fields is bad. `seen` holds
/// the lowercase `(username, host)` pairs of the earlier ones.
fn mailbox(
    value: &Value,
    index: usize,
    seen: &mut HashSet<(String, String)>,
    errors: &mut Vec<FieldError>,
) -> Option<Mailbox> {
    let keys = [
        "label",
        "host",
        "port",
        "username",
        "enabled",
        "trashFolder",
        "deleteRules",
        "moveRules",
    ];
    let path = [index];
    let map = entry_object(value, "mail.mailboxes", &keys, &path, errors)?;
    let mut fail = |field: &str, message| errors.push(FieldError::nested(field, &path, message));

    let label = match present(map, "label") {
        None => Some(String::new()),
        Some(Value::String(text)) if text.chars().count() <= LABEL_CHARS_MAX => Some(text.clone()),
        Some(_) => {
            fail(
                "mail.mailboxes.label",
                "Nazwa może mieć najwyżej 60 znaków.",
            );
            None
        }
    };
    let host = match present(map, "host").and_then(Value::as_str) {
        Some(text) if is_host(text) => Some(text.to_string()),
        _ => {
            fail(
                "mail.mailboxes.host",
                "Podaj samą nazwę serwera, bez protokołu, ścieżki i spacji.",
            );
            None
        }
    };
    let port = match present(map, "port") {
        None => Some(DEFAULT_MAIL_PORT),
        Some(v) => {
            let port = v
                .as_u64()
                .and_then(|n| u16::try_from(n).ok())
                .filter(|&n| n > 0);
            if port.is_none() {
                fail("mail.mailboxes.port", "Podaj port od 1 do 65535.");
            }
            port
        }
    };
    let username = match present(map, "username").and_then(Value::as_str) {
        Some(text) if is_name(text) => Some(text.to_string()),
        _ => {
            fail("mail.mailboxes.username", "Podaj nazwę użytkownika.");
            None
        }
    };
    if let (Some(host), Some(username)) = (&host, &username)
        && !seen.insert((username.to_lowercase(), host.to_lowercase()))
    {
        fail(
            "mail.mailboxes.username",
            "Ta skrzynka (użytkownik i serwer) jest już na liście.",
        );
    }
    let enabled = present(map, "enabled").and_then(Value::as_bool);
    if enabled.is_none() {
        fail("mail.mailboxes.enabled", NOT_TRUE_OR_FALSE);
    }
    let trash_folder = match present(map, "trashFolder") {
        None => Some(None),
        Some(v) => match v.as_str().filter(|t| is_target_folder(t)) {
            Some(text) => Some(Some(text.to_string())),
            None => {
                fail(
                    "mail.mailboxes.trashFolder",
                    "Wybierz folder inny niż INBOX albo zostaw puste.",
                );
                None
            }
        },
    };
    let delete_rules = rule_list(
        present(map, "deleteRules"),
        "mail.mailboxes.deleteRules",
        index,
        errors,
        delete_rule,
    );
    let move_rules = rule_list(
        present(map, "moveRules"),
        "mail.mailboxes.moveRules",
        index,
        errors,
        move_rule,
    );
    Some(Mailbox {
        label: label?,
        host: host?,
        port: port?,
        username: username?,
        enabled: enabled?,
        trash_folder: trash_folder?,
        rules: Rules {
            delete_rules,
            move_rules,
        },
    })
}

/// `value` as an object holding no keys but `keys`, at `path`.
fn entry_object<'a>(
    value: &'a Value,
    field: &str,
    keys: &[&str],
    path: &[usize],
    errors: &mut Vec<FieldError>,
) -> Option<&'a Map<String, Value>> {
    match object_with_keys(value, field, keys) {
        Ok(map) => Some(map),
        Err(e) => {
            errors.push(FieldError {
                path: path.to_vec(),
                ..e
            });
            None
        }
    }
}

/// The valid rules of one list of the mailbox `mailbox`.
fn rule_list<T>(
    value: Option<&Value>,
    field: &str,
    mailbox: usize,
    errors: &mut Vec<FieldError>,
    rule: fn(&Value, &[usize], &mut Vec<FieldError>) -> Option<T>,
) -> Vec<T> {
    let Some(value) = value else {
        return Vec::new();
    };
    let Value::Array(entries) = value else {
        errors.push(FieldError::nested(field, &[mailbox], NOT_A_LIST));
        return Vec::new();
    };
    if entries.len() > RULES_MAX {
        let message = "Najwyżej 50 reguł na liście.";
        errors.push(FieldError::nested(field, &[mailbox], message));
    }
    entries
        .iter()
        .enumerate()
        .filter_map(|(index, entry)| rule(entry, &[mailbox, index], errors))
        .collect()
}

fn delete_rule(value: &Value, path: &[usize], errors: &mut Vec<FieldError>) -> Option<DeleteRule> {
    let keys = ["from", "olderThanDays"];
    let map = entry_object(value, "mail.mailboxes.deleteRules", &keys, path, errors)?;
    let field = "mail.mailboxes.deleteRules.from";
    let mut from = pattern(map, field, path, errors);
    // Such a pattern names no sender, so it would trash the whole INBOX.
    if from.as_deref().is_some_and(is_only_wildcards) {
        let message = "Wzór w regule usuwania musi zawierać coś więcej niż znaki * ? @ i kropkę.";
        errors.push(FieldError::nested(field, path, message));
        from = None;
    }
    let older_than_days = match present(map, "olderThanDays") {
        None => Some(None),
        Some(v) => match v.as_u64() {
            Some(n) if (1..=OLDER_THAN_DAYS_MAX).contains(&n) => Some(Some(n as u32)),
            _ => {
                errors.push(FieldError::nested(
                    "mail.mailboxes.deleteRules.olderThanDays",
                    path,
                    "Podaj liczbę dni od 1 do 3650 albo zostaw puste.",
                ));
                None
            }
        },
    };
    Some(DeleteRule {
        from: from?,
        older_than_days: older_than_days?,
    })
}

fn move_rule(value: &Value, path: &[usize], errors: &mut Vec<FieldError>) -> Option<MoveRule> {
    let keys = ["from", "folder"];
    let map = entry_object(value, "mail.mailboxes.moveRules", &keys, path, errors)?;
    let from = pattern(map, "mail.mailboxes.moveRules.from", path, errors);
    let folder = present(map, "folder")
        .and_then(Value::as_str)
        .filter(|t| is_target_folder(t));
    if folder.is_none() {
        errors.push(FieldError::nested(
            "mail.mailboxes.moveRules.folder",
            path,
            "Wybierz folder docelowy inny niż INBOX.",
        ));
    }
    Some(MoveRule {
        from: from?,
        folder: folder?.to_string(),
    })
}

/// The sender pattern under `from`; the first rule broken is the message.
fn pattern(
    map: &Map<String, Value>,
    field: &str,
    path: &[usize],
    errors: &mut Vec<FieldError>,
) -> Option<String> {
    let found = match present(map, "from").and_then(Value::as_str) {
        None | Some("") => Err("Podaj wzór nadawcy."),
        Some(text) if text.chars().any(|c| c.is_whitespace() || c.is_control()) => {
            Err("Wzór nadawcy nie może zawierać spacji.")
        }
        Some(text) if text.chars().count() > FROM_CHARS_MAX => {
            Err("Wzór nadawcy może mieć najwyżej 254 znaki.")
        }
        Some(text) => Ok(text.to_string()),
    };
    found
        .map_err(|message| errors.push(FieldError::nested(field, path, message)))
        .ok()
}

fn is_only_wildcards(pattern: &str) -> bool {
    pattern.chars().all(|c| matches!(c, '*' | '?' | '@' | '.'))
}

/// A bare server name. `@` is refused too: it separates the user from the host
/// in a mailbox's key. So is `:`: the port has its own field.
pub(crate) fn is_host(text: &str) -> bool {
    !text.is_empty()
        && !text
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\' | '@' | ':'))
}

/// Not blank, and nothing that could break out of an IMAP command.
pub(crate) fn is_name(text: &str) -> bool {
    !text.trim().is_empty() && !text.chars().any(char::is_control)
}

/// A folder the app may move mail into: never the INBOX it reads from.
fn is_target_folder(text: &str) -> bool {
    is_name(text) && !text.eq_ignore_ascii_case("INBOX")
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const MARKER: &str = "LEAK-MARKER-MAIL";

    type Place = (String, Vec<usize>, String);

    fn mailbox_json() -> Value {
        json!({
            "label": "Testowa",
            "host": "mail.example.test",
            "port": 993,
            "username": "anna@example.test",
            "enabled": true,
            "trashFolder": null,
            "deleteRules": [{"from": "*@shop.example.test", "olderThanDays": 30}],
            "moveRules": [{"from": "jan@example.test", "folder": "Foldery/Testy"}]
        })
    }

    /// One valid mailbox with `key` set to `value`.
    fn with(key: &str, value: Value) -> Value {
        let mut mailbox = mailbox_json();
        mailbox[key] = value;
        mailbox
    }

    fn block(mailboxes: Vec<Value>) -> Value {
        json!({ "mailboxes": mailboxes })
    }

    /// `(field, path, message)` of every error. Also checks that none carries
    /// the marker or a list index.
    fn errors(block: &Value) -> Vec<Place> {
        let Err(errors) = validate_mail(block) else {
            panic!("expected field errors for {block}");
        };
        for error in &errors {
            assert_eq!(error.index, None);
            let shown = format!("{error:?} {}", serde_json::to_string(error).unwrap());
            assert!(
                !shown.to_lowercase().contains(&MARKER.to_lowercase()),
                "leak: {shown}"
            );
        }
        errors
            .into_iter()
            .map(|e| (e.field, e.path, e.message))
            .collect()
    }

    fn place(field: &str, path: &[usize], message: &str) -> Place {
        (field.to_string(), path.to_vec(), message.to_string())
    }

    fn valid(block: &Value) -> MailSettings {
        validate_mail(block).unwrap_or_else(|e| panic!("{block}: {e:?}"))
    }

    #[test]
    fn a_full_block_parses() {
        let settings = valid(&block(vec![mailbox_json()]));
        let mailbox = &settings.mailboxes[0];
        assert_eq!(mailbox.label, "Testowa");
        assert_eq!(mailbox.host, "mail.example.test");
        assert_eq!(mailbox.port, 993);
        assert_eq!(mailbox.username, "anna@example.test");
        assert!(mailbox.enabled);
        assert_eq!(mailbox.trash_folder, None);
        assert_eq!(mailbox.rules.delete_rules[0].from, "*@shop.example.test");
        assert_eq!(mailbox.rules.delete_rules[0].older_than_days, Some(30));
        assert_eq!(mailbox.rules.move_rules[0].folder, "Foldery/Testy");
    }

    #[test]
    fn optional_fields_have_defaults() {
        let only = json!({"host": "mail.example.test", "username": "anna", "enabled": false});
        let settings = valid(&block(vec![only]));
        let mailbox = &settings.mailboxes[0];
        assert_eq!((mailbox.label.as_str(), mailbox.port), ("", 993));
        assert!(!mailbox.enabled);
        assert_eq!(mailbox.rules, Rules::default());
        for empty in [
            Value::Null,
            json!({}),
            json!({"mailboxes": null}),
            json!({"mailboxes": []}),
        ] {
            assert!(valid(&empty).mailboxes.is_empty(), "{empty}");
        }
    }

    #[test]
    fn at_most_ten_mailboxes() {
        let many = |n: usize| {
            block(
                (0..n)
                    .map(|i| with("username", json!(format!("user{i}@example.test"))))
                    .collect(),
            )
        };
        assert_eq!(valid(&many(10)).mailboxes.len(), 10);
        assert_eq!(
            errors(&many(11)),
            [place("mail.mailboxes", &[], "Najwyżej 10 skrzynek.")]
        );
    }

    #[test]
    fn at_most_fifty_rules_per_list() {
        for (list, rule) in [
            ("deleteRules", json!({"from": "anna@example.test"})),
            (
                "moveRules",
                json!({"from": "anna@example.test", "folder": "Foldery/Testy"}),
            ),
        ] {
            let sized = |n: usize| block(vec![with(list, json!(vec![rule.clone(); n]))]);
            valid(&sized(50));
            let field = format!("mail.mailboxes.{list}");
            assert_eq!(
                errors(&sized(51)),
                [place(&field, &[0], "Najwyżej 50 reguł na liście.")]
            );
        }
    }

    #[test]
    fn mailbox_fields_are_checked_with_their_message() {
        let host = "Podaj samą nazwę serwera, bez protokołu, ścieżki i spacji.";
        let port = "Podaj port od 1 do 65535.";
        let user = "Podaj nazwę użytkownika.";
        let trash = "Wybierz folder inny niż INBOX albo zostaw puste.";
        let label = "Nazwa może mieć najwyżej 60 znaków.";
        let cases = [
            ("host", json!(""), host),
            ("host", Value::Null, host),
            ("host", json!(5), host),
            ("host", json!(format!("imaps://{MARKER}")), host),
            ("host", json!(format!("{MARKER}/x")), host),
            ("host", json!(format!("{MARKER} x")), host),
            ("host", json!(format!("{MARKER}\n")), host),
            ("host", json!(format!("x@{MARKER}")), host),
            ("host", json!(format!("{MARKER}:993")), host),
            ("port", json!(0), port),
            ("port", json!(65_536), port),
            ("port", json!(-1), port),
            ("port", json!(993.5), port),
            ("port", json!("993"), port),
            ("username", json!(""), user),
            ("username", json!("   "), user),
            ("username", Value::Null, user),
            ("username", json!(format!("{MARKER}\r\n")), user),
            ("enabled", Value::Null, NOT_TRUE_OR_FALSE),
            ("enabled", json!(MARKER), NOT_TRUE_OR_FALSE),
            ("trashFolder", json!(""), trash),
            ("trashFolder", json!("inbox"), trash),
            ("trashFolder", json!(5), trash),
            ("label", json!("a".repeat(61)), label),
            ("label", json!(5), label),
        ];
        for (key, value, message) in cases {
            let field = format!("mail.mailboxes.{key}");
            assert_eq!(
                errors(&block(vec![with(key, value.clone())])),
                [place(&field, &[0], message)],
                "{key} {value}"
            );
        }
    }

    #[test]
    fn mailbox_edges_are_accepted() {
        for (key, value) in [
            ("port", json!(1)),
            ("port", json!(65_535)),
            ("label", json!("ż".repeat(60))),
            ("label", json!("")),
            ("trashFolder", json!("Kosz")),
            ("host", json!("localhost")),
        ] {
            valid(&block(vec![with(key, value)]));
        }
    }

    #[test]
    fn rule_fields_are_checked_with_their_message() {
        let empty = "Podaj wzór nadawcy.";
        let spaces = "Wzór nadawcy nie może zawierać spacji.";
        let long = "Wzór nadawcy może mieć najwyżej 254 znaki.";
        let days = "Podaj liczbę dni od 1 do 3650 albo zostaw puste.";
        let folder = "Wybierz folder docelowy inny niż INBOX.";
        let from_cases = [
            (json!(""), empty),
            (Value::Null, empty),
            (json!(5), empty),
            (json!(format!("{MARKER} x")), spaces),
            (json!(format!("{MARKER}\t")), spaces),
            (json!("a".repeat(255)), long),
        ];
        for (from, message) in from_cases {
            let deleting = json!([{"from": from}]);
            assert_eq!(
                errors(&block(vec![with("deleteRules", deleting)])),
                [place("mail.mailboxes.deleteRules.from", &[0, 0], message)],
                "{from}"
            );
            let moving = json!([{"from": from, "folder": "Foldery/Testy"}]);
            assert_eq!(
                errors(&block(vec![with("moveRules", moving)])),
                [place("mail.mailboxes.moveRules.from", &[0, 0], message)],
                "{from}"
            );
        }
        for value in [json!(0), json!(3651), json!(-1), json!(1.5), json!("30")] {
            let rules = json!([{"from": "anna@example.test", "olderThanDays": value}]);
            let field = "mail.mailboxes.deleteRules.olderThanDays";
            assert_eq!(
                errors(&block(vec![with("deleteRules", rules)])),
                [place(field, &[0, 0], days)],
                "{value}"
            );
        }
        for value in [
            Value::Null,
            json!(""),
            json!("  "),
            json!("INBOX"),
            json!("Inbox"),
            json!(5),
            json!(format!("{MARKER}\n")),
        ] {
            let rules = json!([{"from": "anna@example.test", "folder": value}]);
            assert_eq!(
                errors(&block(vec![with("moveRules", rules)])),
                [place("mail.mailboxes.moveRules.folder", &[0, 0], folder)],
                "{value}"
            );
        }
    }

    #[test]
    fn rule_edges_are_accepted() {
        for rules in [
            json!([{"from": "a".repeat(254)}]),
            json!([{"from": "*a*", "olderThanDays": 1}]),
            json!([{"from": "?@example.test", "olderThanDays": 3650}]),
            json!([{"from": "*@*.test"}]),
            json!([{"from": "anna@example.test", "olderThanDays": null}]),
        ] {
            valid(&block(vec![with("deleteRules", rules)]));
        }
        // Only INBOX itself is refused, not what lies under it.
        let rules = json!([{"from": "*", "folder": "INBOX/Testy"}]);
        valid(&block(vec![with("moveRules", rules)]));
    }

    #[test]
    fn a_delete_pattern_of_wildcards_alone_is_refused() {
        let message = "Wzór w regule usuwania musi zawierać coś więcej niż znaki * ? @ i kropkę.";
        for from in ["*", "**", "?", "?*", "*@*", "*@*.*", "@", "."] {
            for older in [Value::Null, json!(30)] {
                let rules = json!([{"from": from, "olderThanDays": older}]);
                assert_eq!(
                    errors(&block(vec![with("deleteRules", rules)])),
                    [place("mail.mailboxes.deleteRules.from", &[0, 0], message)],
                    "{from} {older}"
                );
            }
            // A move loses nothing, so it stays allowed.
            let rules = json!([{"from": from, "folder": "Foldery/Testy"}]);
            valid(&block(vec![with("moveRules", rules)]));
        }
    }

    #[test]
    fn the_same_user_and_host_twice_is_an_error_on_the_second() {
        let again = with("username", json!("ANNA@Example.Test"));
        let mut again = again;
        again["host"] = json!("MAIL.example.test");
        assert_eq!(
            errors(&block(vec![mailbox_json(), again])),
            [place(
                "mail.mailboxes.username",
                &[1],
                "Ta skrzynka (użytkownik i serwer) jest już na liście."
            )]
        );
        // The same user on another host, and another user on the same host.
        valid(&block(vec![
            mailbox_json(),
            with("host", json!("mail2.example.test")),
            with("username", json!("jan@example.test")),
        ]));
    }

    #[test]
    fn nested_errors_name_the_mailbox_and_the_rule_and_are_all_reported() {
        let mut third = with("username", json!("jan@example.test"));
        third["port"] = json!(0);
        third["moveRules"] = json!([
            {"from": "jan@example.test", "folder": "Foldery/Testy"},
            {"from": "jan@example.test", "folder": "INBOX"},
        ]);
        third["deleteRules"] = json!([{"from": ""}, {"from": MARKER, MARKER: 1}, MARKER]);
        let second = with("username", json!("ola@example.test"));
        let found = errors(&block(vec![mailbox_json(), second, third]));
        let places: Vec<(&str, &[usize])> = found
            .iter()
            .map(|(field, path, _)| (field.as_str(), path.as_slice()))
            .collect();
        assert_eq!(
            places,
            [
                ("mail.mailboxes.port", &[2][..]),
                ("mail.mailboxes.deleteRules.from", &[2, 0][..]),
                ("mail.mailboxes.deleteRules", &[2, 1][..]),
                ("mail.mailboxes.deleteRules", &[2, 2][..]),
                ("mail.mailboxes.moveRules.folder", &[2, 1][..]),
            ]
        );
    }

    #[test]
    fn bad_shapes_are_errors_without_the_value() {
        for (block, field, path) in [
            (json!(MARKER), "mail", vec![]),
            (json!({ MARKER: 1 }), "mail", vec![]),
            (json!({"mailboxes": MARKER}), "mail.mailboxes", vec![]),
            (json!({"mailboxes": [MARKER]}), "mail.mailboxes", vec![0]),
            (
                json!({"mailboxes": [with(MARKER, json!(1))]}),
                "mail.mailboxes",
                vec![0],
            ),
            (
                json!({"mailboxes": [with("deleteRules", json!(MARKER))]}),
                "mail.mailboxes.deleteRules",
                vec![0],
            ),
            (
                json!({"mailboxes": [with("moveRules", json!({ MARKER: 1 }))]}),
                "mail.mailboxes.moveRules",
                vec![0],
            ),
        ] {
            let found = errors(&block);
            assert_eq!(found.len(), 1, "{block}");
            assert_eq!(
                (found[0].0.as_str(), &found[0].1),
                (field, &path),
                "{block}"
            );
        }
    }

    #[test]
    fn a_path_is_serialized_only_when_there_is_one() {
        let nested = FieldError::nested("mail.mailboxes.host", &[2], "Zła wartość.");
        assert_eq!(
            serde_json::to_value(nested).unwrap(),
            json!({
                "field": "mail.mailboxes.host",
                "index": null,
                "path": [2],
                "message": "Zła wartość."
            })
        );
        let flat = FieldError::at("github.repos", 1, "Zła wartość.");
        assert_eq!(
            serde_json::to_value(flat).unwrap(),
            json!({"field": "github.repos", "index": 1, "message": "Zła wartość."})
        );
    }

    #[test]
    fn the_loader_reads_only_its_block_and_checks_the_version() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        assert_eq!(load_mail(&path), Ok(MailSettings::default()));
        let write = |text: &str| fs::write(&path, text).unwrap();
        for text in [r#"{"version":1}"#, r#"{"version":1,"mail":null}"#] {
            write(text);
            assert_eq!(load_mail(&path), Ok(MailSettings::default()), "{text}");
        }
        let file = json!({"version": 1, "todo": "nope", "mail": block(vec![mailbox_json()])});
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(file.to_string().as_bytes());
        fs::write(&path, bytes).unwrap();
        assert_eq!(load_mail(&path).unwrap().mailboxes.len(), 1);
        for text in [
            "{ not json",
            r#"{"mail":{}}"#,
            r#"{"version":2,"mail":{}}"#,
            r#"{"version":1,"mail":"nope"}"#,
        ] {
            write(text);
            assert_eq!(load_mail(&path), Err(MailSettingsInvalid), "{text}");
        }
        fs::write(&path, [0xFF, 0xFE, 0x00]).unwrap();
        assert_eq!(load_mail(&path), Err(MailSettingsInvalid));
        // A directory where the file should be: unreadable, not "missing".
        assert_eq!(load_mail(dir.path()), Err(MailSettingsInvalid));
    }

    #[test]
    fn debug_of_loaded_settings_is_opaque() {
        let settings = valid(&block(vec![with("label", json!(MARKER))]));
        let shown = format!("{settings:?} {:?}", settings.mailboxes);
        assert!(
            !shown.contains(MARKER) && !shown.contains("example"),
            "{shown}"
        );
    }
}
