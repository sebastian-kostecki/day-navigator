//! The top-level `issueNotes` block of `settings.json`: the one folder where the
//! app checks for, and creates, GitLab issue notes, and the pattern of their
//! file names. Read on its own like the `autostart` block.

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::SUPPORTED_VERSION;
use super::field_error::{FieldError, object_with_keys, present};

const FILE_NAME_CHARS_MAX: usize = 120;
const PLACEHOLDERS: [&str; 3] = ["{iid}", "{project}", "{title}"];
/// Characters Windows refuses in a file name, plus the path separators.
const FORBIDDEN: [char; 9] = ['/', '\\', ':', '*', '?', '"', '<', '>', '|'];

/// Where issue notes live and how their files are named. The folder and the
/// pattern are work data: `Debug` shows neither.
#[derive(Clone, PartialEq, Eq)]
pub struct IssueNotesSettings {
    /// An absolute Windows path. Existence is checked at use time only.
    pub folder: PathBuf,
    /// A pattern over `{iid}`, `{project}` and `{title}`; the app appends `.md`.
    pub file_name: String,
}

impl fmt::Debug for IssueNotesSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("IssueNotesSettings(..)")
    }
}

/// The `issueNotes` block (or the file around it) is invalid. Carries no
/// detail: serde errors can quote the value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssueNotesInvalid;

/// Reads only the top-level `issueNotes` block, on its own. Shape:
///
/// ```json
/// "issueNotes": { "folder": "C:\\Notes\\Issues", "fileName": "{iid} {title}" }
/// ```
///
/// A missing file, an absent or `null` block is `Ok(None)` (not configured).
/// Anything else wrong, a file-level problem included, is `IssueNotesInvalid`.
pub fn load_issue_notes(path: &Path) -> Result<Option<IssueNotesSettings>, IssueNotesInvalid> {
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(IssueNotesInvalid),
    };
    let bytes = bytes
        .strip_prefix(&[0xEF, 0xBB, 0xBF][..])
        .unwrap_or(&bytes);
    let text = std::str::from_utf8(bytes).map_err(|_| IssueNotesInvalid)?;
    parse_issue_notes(text)
}

fn parse_issue_notes(text: &str) -> Result<Option<IssueNotesSettings>, IssueNotesInvalid> {
    let value: Value = serde_json::from_str(text).map_err(|_| IssueNotesInvalid)?;
    if value.get("version").and_then(|v| v.as_u64()) != Some(SUPPORTED_VERSION) {
        return Err(IssueNotesInvalid);
    }
    let Some(block) = value.get("issueNotes") else {
        return Ok(None);
    };
    validate_issue_notes(block).map_err(|_| IssueNotesInvalid)
}

/// Checks an `issueNotes` block, reporting every bad field. `null` is
/// `Ok(None)` (not configured); a block holds both keys or is invalid. No
/// message carries a value.
pub fn validate_issue_notes(block: &Value) -> Result<Option<IssueNotesSettings>, Vec<FieldError>> {
    if block.is_null() {
        return Ok(None);
    }
    let map =
        object_with_keys(block, "issueNotes", &["folder", "fileName"]).map_err(|e| vec![e])?;
    let mut errors = Vec::new();
    let folder = match present(map, "folder") {
        None => Err("Podaj folder notatek albo wyczyść oba pola."),
        Some(Value::String(text)) => check_folder(text),
        Some(_) => Err("Folder musi być tekstem."),
    };
    let folder = match folder {
        Ok(path) => Some(path),
        Err(message) => {
            errors.push(FieldError::new("issueNotes.folder", message));
            None
        }
    };
    let file_name = match present(map, "fileName") {
        None => Err("Podaj wzór nazwy pliku albo wyczyść oba pola."),
        Some(Value::String(text)) => check_file_name(text).map(|()| text.clone()),
        Some(_) => Err("Wzór nazwy pliku musi być tekstem."),
    };
    let file_name = match file_name {
        Ok(name) => Some(name),
        Err(message) => {
            errors.push(FieldError::new("issueNotes.fileName", message));
            None
        }
    };
    match (folder, file_name) {
        (Some(folder), Some(file_name)) if errors.is_empty() => {
            Ok(Some(IssueNotesSettings { folder, file_name }))
        }
        _ => Err(errors),
    }
}

/// An absolute Windows path: `C:\dir` (or `C:/dir`) or `\\server\share`.
fn check_folder(text: &str) -> Result<PathBuf, &'static str> {
    if text.is_empty() {
        return Err("Podaj folder notatek albo wyczyść oba pola.");
    }
    if text.chars().any(char::is_control) {
        return Err("Folder zawiera niedozwolone znaki sterujące.");
    }
    let b = text.as_bytes();
    let drive =
        b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && matches!(b[2], b'\\' | b'/');
    let unc = text.starts_with("\\\\") && !text.starts_with("\\\\?\\") && text.len() > 2;
    if !(drive || unc) {
        return Err("Podaj pełną ścieżkę, na przykład C:\\Notatki\\Zgłoszenia.");
    }
    Ok(PathBuf::from(text))
}

/// The pattern rules; the first one broken is the message.
fn check_file_name(text: &str) -> Result<(), &'static str> {
    if text.is_empty() {
        return Err("Podaj wzór nazwy pliku albo wyczyść oba pola.");
    }
    if text.chars().count() > FILE_NAME_CHARS_MAX {
        return Err("Wzór może mieć najwyżej 120 znaków.");
    }
    if text.to_lowercase().ends_with(".md") {
        return Err("Wzór nie może kończyć się na .md, aplikacja dopisuje to sama.");
    }
    let mut rest = text;
    let mut literal = String::new();
    while let Some(start) = rest.find(['{', '}']) {
        literal.push_str(&rest[..start]);
        let tail = &rest[start..];
        let Some(placeholder) = PLACEHOLDERS.iter().find(|p| tail.starts_with(**p)) else {
            return Err("Dozwolone znaczniki to {iid}, {project} i {title}.");
        };
        rest = &tail[placeholder.len()..];
    }
    literal.push_str(rest);
    if literal
        .chars()
        .any(|c| c.is_control() || FORBIDDEN.contains(&c))
    {
        return Err("Wzór zawiera znak niedozwolony w nazwie pliku.");
    }
    if !text.contains("{iid}") && !text.contains("{title}") {
        return Err("Wzór musi zawierać {iid} albo {title}.");
    }
    Ok(())
}
