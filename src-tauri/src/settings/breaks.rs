//! The top-level `breaks` block of `settings.json`, read on its own like the
//! `autostart` block.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use super::SUPPORTED_VERSION;
use super::field_error::{FieldError, NOT_TRUE_OR_FALSE, checked, object_with_keys, present};

/// The break rhythm. Defaults apply when the block (or a key) is absent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakSettings {
    pub enabled: bool,
    /// Minutes of work before a break is due (1..=120).
    pub micro_every_minutes: u32,
    /// Length of a micro break (10..=300 s).
    pub micro_seconds: u32,
    /// Every Nth break is long (2..=10).
    pub long_every: u32,
    /// Length of a long break (1..=30 min).
    pub long_minutes: u32,
    /// How far "Odłóż" pushes a break (1..=30 min).
    pub postpone_minutes: u32,
    /// A toast 10 s before a break window appears.
    pub heads_up: bool,
}

impl Default for BreakSettings {
    fn default() -> Self {
        BreakSettings {
            enabled: true,
            micro_every_minutes: 20,
            micro_seconds: 20,
            long_every: 3,
            long_minutes: 5,
            postpone_minutes: 5,
            heads_up: true,
        }
    }
}

/// The `breaks` block (or the file around it) is invalid. Carries no detail:
/// serde errors can quote the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreaksInvalid;

/// Reads only the top-level `breaks` block, on its own. Shape:
///
/// ```json
/// "breaks": {
///   "enabled": true, "microEveryMinutes": 20, "microSeconds": 20,
///   "longEvery": 3, "longMinutes": 5, "postponeMinutes": 5, "headsUp": true
/// }
/// ```
///
/// A missing file, an absent or `null` block and absent or `null` fields are
/// the defaults (breaks on). Anything else, a file-level problem included, is
/// `BreaksInvalid`.
pub fn load_break_settings(path: &Path) -> Result<BreakSettings, BreaksInvalid> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(BreakSettings::default());
        }
        Err(_) => return Err(BreaksInvalid),
    };
    let bytes = bytes
        .strip_prefix(&[0xEF, 0xBB, 0xBF][..])
        .unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| BreaksInvalid)?;
    parse_break_settings(text)
}

fn parse_break_settings(text: &str) -> Result<BreakSettings, BreaksInvalid> {
    let value: Value = serde_json::from_str(text).map_err(|_| BreaksInvalid)?;
    if value.get("version").and_then(|v| v.as_u64()) != Some(SUPPORTED_VERSION) {
        return Err(BreaksInvalid);
    }
    let Some(block) = value.get("breaks") else {
        return Ok(BreakSettings::default());
    };
    validate_breaks(block).map_err(|_| BreaksInvalid)
}

const KEYS: [&str; 7] = [
    "enabled",
    "microEveryMinutes",
    "microSeconds",
    "longEvery",
    "longMinutes",
    "postponeMinutes",
    "headsUp",
];

/// Checks a `breaks` block, reporting every bad field. `null` and `{}` are the
/// defaults.
pub fn validate_breaks(block: &Value) -> Result<BreakSettings, Vec<FieldError>> {
    if block.is_null() {
        return Ok(BreakSettings::default());
    }
    let map = object_with_keys(block, "breaks", &KEYS).map_err(|e| vec![e])?;
    let d = BreakSettings::default();
    let mut errors = Vec::new();
    let settings = BreakSettings {
        enabled: flag(map, "enabled", d.enabled, &mut errors),
        micro_every_minutes: number(
            map,
            "microEveryMinutes",
            (1, 120),
            d.micro_every_minutes,
            "Podaj liczbę całkowitą od 1 do 120.",
            &mut errors,
        ),
        micro_seconds: number(
            map,
            "microSeconds",
            (10, 300),
            d.micro_seconds,
            "Podaj liczbę całkowitą od 10 do 300.",
            &mut errors,
        ),
        long_every: number(
            map,
            "longEvery",
            (2, 10),
            d.long_every,
            "Podaj liczbę całkowitą od 2 do 10.",
            &mut errors,
        ),
        long_minutes: number(
            map,
            "longMinutes",
            (1, 30),
            d.long_minutes,
            "Podaj liczbę całkowitą od 1 do 30.",
            &mut errors,
        ),
        postpone_minutes: number(
            map,
            "postponeMinutes",
            (1, 30),
            d.postpone_minutes,
            "Podaj liczbę całkowitą od 1 do 30.",
            &mut errors,
        ),
        heads_up: flag(map, "headsUp", d.heads_up, &mut errors),
    };
    checked(settings, errors)
}

fn flag(map: &Map<String, Value>, key: &str, default: bool, errors: &mut Vec<FieldError>) -> bool {
    match present(map, key) {
        None => default,
        Some(Value::Bool(on)) => *on,
        Some(_) => {
            errors.push(FieldError::new(format!("breaks.{key}"), NOT_TRUE_OR_FALSE));
            default
        }
    }
}

fn number(
    map: &Map<String, Value>,
    key: &str,
    (min, max): (u64, u64),
    default: u32,
    message: &'static str,
    errors: &mut Vec<FieldError>,
) -> u32 {
    match present(map, key) {
        None => default,
        Some(v) => match v.as_u64() {
            Some(n) if (min..=max).contains(&n) => u32::try_from(n).unwrap_or(default),
            _ => {
                errors.push(FieldError::new(format!("breaks.{key}"), message));
                default
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    const MARKER: &str = "LEAK-MARKER-BREAKS";

    fn write(dir: &tempfile::TempDir, text: &str) -> PathBuf {
        let p = dir.path().join("settings.json");
        fs::write(&p, text).unwrap();
        p
    }

    fn load(text: &str) -> Result<BreakSettings, BreaksInvalid> {
        let dir = tempfile::tempdir().unwrap();
        load_break_settings(&write(&dir, text))
    }

    fn fields(block: Value) -> Vec<String> {
        let errors = validate_breaks(&block).unwrap_err();
        for e in &errors {
            let shown = format!("{e:?} {}", serde_json::to_string(e).unwrap());
            assert!(!shown.contains(MARKER), "leak: {shown}");
            assert!(!e.message.is_empty());
        }
        errors.into_iter().map(|e| e.field).collect()
    }

    #[test]
    fn defaults_match_the_documented_table() {
        let d = BreakSettings::default();
        assert!(d.enabled && d.heads_up);
        assert_eq!(
            (
                d.micro_every_minutes,
                d.micro_seconds,
                d.long_every,
                d.long_minutes,
                d.postpone_minutes
            ),
            (20, 20, 3, 5, 5)
        );
    }

    #[test]
    fn missing_file_absent_null_and_empty_block_are_the_defaults() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            load_break_settings(&dir.path().join("settings.json")),
            Ok(BreakSettings::default())
        );
        for text in [
            r#"{"version":1}"#,
            r#"{"version":1,"breaks":null}"#,
            r#"{"version":1,"breaks":{}}"#,
            r#"{"version":1,"breaks":{"enabled":null,"microEveryMinutes":null}}"#,
        ] {
            assert_eq!(load(text), Ok(BreakSettings::default()), "{text}");
        }
        assert_eq!(validate_breaks(&json!({})), Ok(BreakSettings::default()));
        assert_eq!(validate_breaks(&Value::Null), Ok(BreakSettings::default()));
    }

    #[test]
    fn a_full_block_is_read() {
        let text = r#"{"version":1,"breaks":{"enabled":false,"microEveryMinutes":2,
            "microSeconds":30,"longEvery":4,"longMinutes":7,"postponeMinutes":1,"headsUp":false}}"#;
        assert_eq!(
            load(text),
            Ok(BreakSettings {
                enabled: false,
                micro_every_minutes: 2,
                micro_seconds: 30,
                long_every: 4,
                long_minutes: 7,
                postpone_minutes: 1,
                heads_up: false,
            })
        );
    }

    #[test]
    fn every_range_bound_is_accepted_and_one_beyond_is_refused() {
        let cases: [(&str, u64, u64); 5] = [
            ("microEveryMinutes", 1, 120),
            ("microSeconds", 10, 300),
            ("longEvery", 2, 10),
            ("longMinutes", 1, 30),
            ("postponeMinutes", 1, 30),
        ];
        for (key, min, max) in cases {
            for ok in [min, max] {
                let block = json!({ key: ok });
                assert!(validate_breaks(&block).is_ok(), "{key}={ok}");
            }
            for bad in [min - 1, max + 1] {
                let block = json!({ key: bad });
                assert_eq!(fields(block), [format!("breaks.{key}")], "{key}={bad}");
            }
        }
    }

    #[test]
    fn wrong_types_are_refused_and_reported_together() {
        for key in [
            "microEveryMinutes",
            "microSeconds",
            "longEvery",
            "longMinutes",
            "postponeMinutes",
        ] {
            for bad in [
                json!(MARKER),
                json!(true),
                json!(5.5),
                json!(-1),
                json!([5]),
            ] {
                assert_eq!(fields(json!({ key: bad })), [format!("breaks.{key}")]);
            }
        }
        for key in ["enabled", "headsUp"] {
            for bad in [json!(MARKER), json!(1), json!([true])] {
                assert_eq!(fields(json!({ key: bad })), [format!("breaks.{key}")]);
            }
        }
        let mut all = fields(json!({
            "enabled": MARKER, "microEveryMinutes": MARKER, "microSeconds": MARKER,
            "longEvery": MARKER, "longMinutes": MARKER, "postponeMinutes": MARKER,
            "headsUp": MARKER,
        }));
        all.sort();
        assert_eq!(all.len(), 7);
    }

    #[test]
    fn unknown_keys_and_non_objects_are_one_error_on_the_block() {
        assert_eq!(fields(json!({ MARKER: 1 })), ["breaks"]);
        assert_eq!(fields(json!({"enabled": true, "other": 1})), ["breaks"]);
        for block in [json!(MARKER), json!([MARKER]), json!(5), json!(true)] {
            assert_eq!(fields(block), ["breaks"]);
        }
    }

    #[test]
    fn invalid_blocks_through_the_loader_carry_no_detail() {
        for text in [
            r#"{"version":1,"breaks":{"longEvery":1}}"#,
            r#"{"version":1,"breaks":"nope"}"#,
            r#"{"version":1,"breaks":{"bogus":1}}"#,
        ] {
            assert_eq!(load(text), Err(BreaksInvalid), "{text}");
        }
    }

    #[test]
    fn file_level_problems_are_refused() {
        for text in [
            "{ not json",
            r#"{"breaks":{}}"#,
            r#"{"version":2}"#,
            r#"{"version":"1"}"#,
        ] {
            assert_eq!(load(text), Err(BreaksInvalid), "{text}");
        }
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        fs::write(&p, [0xFF, 0xFE, 0x00]).unwrap();
        assert_eq!(load_break_settings(&p), Err(BreaksInvalid));
        // A directory where the file should be: unreadable, not "missing".
        assert_eq!(load_break_settings(dir.path()), Err(BreaksInvalid));
    }

    #[test]
    fn bom_is_accepted() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("settings.json");
        let mut bytes = vec![0xEF, 0xBB, 0xBF];
        bytes.extend_from_slice(br#"{"version":1,"breaks":{"microEveryMinutes":7}}"#);
        fs::write(&p, bytes).unwrap();
        assert_eq!(load_break_settings(&p).unwrap().micro_every_minutes, 7);
    }

    #[test]
    fn a_broken_breaks_block_leaves_the_other_blocks_alone() {
        use crate::settings::{load_autostart_settings, load_reminder_settings};
        let dir = tempfile::tempdir().unwrap();
        let p = write(&dir, r#"{"version":1,"breaks":{"longEvery":1}}"#);
        assert!(load_break_settings(&p).is_err());
        assert!(load_autostart_settings(&p).is_ok());
        assert!(load_reminder_settings(&p).is_ok());
        let p = write(
            &dir,
            r#"{"version":1,"autostart":{"enabled":"x"},"breaks":{"longEvery":4}}"#,
        );
        assert_eq!(load_break_settings(&p).unwrap().long_every, 4);
    }
}
