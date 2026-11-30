//! Pure rules of the issue notes: the file name, the stub, the Obsidian URI and
//! the find-by-iid fallback. No IO, no `tauri`; every function is unit-tested on
//! invented data.

use std::path::Path;

/// The longest file stem (without `.md`) the app will create.
const STEM_CHARS_MAX: usize = 200;

/// Characters removed from a title: the ones Windows refuses in a file name,
/// plus the ones Obsidian cannot link (`# ^ [ ]`).
const TITLE_REMOVED: [char; 13] = [
    '\\', '/', ':', '*', '?', '"', '<', '>', '|', '#', '^', '[', ']',
];

/// Device names Windows reserves (with or without an extension).
const RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// What fills a file-name pattern. `project` is the last segment of the
/// project path (`group/sub/proj#12` gives `proj`).
#[derive(Clone, Copy)]
pub struct NoteFields<'a> {
    pub iid: u64,
    pub project: &'a str,
    pub title: &'a str,
}

/// Why a pattern did not give a usable file name. Carries no value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemError {
    Empty,
    TooLong,
    Reserved,
}

/// What goes into the stub of a new note.
#[derive(Clone)]
pub struct StubFields<'a> {
    pub title: &'a str,
    pub web_url: Option<&'a str>,
    pub labels: Vec<&'a str>,
    pub milestone: Option<&'a str>,
}

/// Removes the characters a file name or a link cannot hold, collapses
/// whitespace runs to one space and trims leading and trailing spaces and dots.
fn sanitize_title(title: &str) -> String {
    let kept: String = title
        .chars()
        .filter(|c| c.is_whitespace() || !(TITLE_REMOVED.contains(c) || c.is_control()))
        .collect();
    let collapsed = kept.split_whitespace().collect::<Vec<_>>().join(" ");
    collapsed.trim_matches([' ', '.']).to_string()
}

/// The file name (without `.md`) the pattern gives for these fields. The title
/// is sanitised first. The stem is an error when empty, over 200 characters or
/// a reserved Windows name. Leading and trailing spaces and dots of the whole
/// stem are dropped (Windows would drop the trailing ones anyway), so
/// `{iid} {title}` with an empty title gives `<iid>`.
pub fn file_stem(pattern: &str, fields: NoteFields<'_>) -> Result<String, StemError> {
    let title = sanitize_title(fields.title);
    let rendered = pattern
        .replace("{iid}", &fields.iid.to_string())
        .replace("{project}", fields.project)
        .replace("{title}", &title);
    let stem = rendered.trim_matches([' ', '.']);
    if stem.is_empty() {
        return Err(StemError::Empty);
    }
    if stem.chars().count() > STEM_CHARS_MAX {
        return Err(StemError::TooLong);
    }
    let device = stem.split('.').next().unwrap_or(stem).trim_end();
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(device)) {
        return Err(StemError::Reserved);
    }
    Ok(stem.to_string())
}

/// The iid and the last project segment of an issue reference
/// (`group/sub/proj#12` gives `(12, "proj")`). `None` for a merge request
/// (`!`), a missing or zero iid, or an empty project.
pub fn parse_issue_reference(reference: &str) -> Option<(u64, String)> {
    let (project_path, iid) = reference.rsplit_once('#')?;
    if iid.is_empty() || !iid.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let iid: u64 = iid.parse().ok().filter(|n| *n > 0)?;
    let project = project_path.rsplit('/').next().unwrap_or_default();
    if project.is_empty() || project.contains('!') {
        return None;
    }
    Some((iid, project.to_string()))
}

/// A YAML double-quoted string: `\` and `"` escaped, line breaks flattened.
fn yaml_quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            c if c.is_control() => out.push(' '),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// The text of a new note: Helper App's frontmatter (`Status`, `Milestone`,
/// `Priority`, `Labels`, `Today`, in this order), then the title and, when
/// there is one, the web URL. Line endings are `\n`.
pub fn stub(fields: &StubFields<'_>) -> String {
    let mut out = String::from("---\nStatus: []\n");
    match fields.milestone {
        Some(m) => out.push_str(&format!("Milestone: {}\n", yaml_quoted(m))),
        None => out.push_str("Milestone:\n"),
    }
    out.push_str("Priority:\n");
    if fields.labels.is_empty() {
        out.push_str("Labels: []\n");
    } else {
        out.push_str("Labels:\n");
        for label in &fields.labels {
            out.push_str(&format!("  - {}\n", yaml_quoted(label)));
        }
    }
    out.push_str("Today:\n---\n\n");
    let title: String = fields
        .title
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    out.push_str(&format!("# {}\n", title.trim()));
    if let Some(url) = fields.web_url {
        out.push_str(&format!("\n{url}\n"));
    }
    out
}

/// `obsidian://open?path=` and the path's UTF-8 bytes, percent-encoded. Only
/// RFC 3986 unreserved characters are kept.
pub fn obsidian_open_uri(abs_path: &Path) -> String {
    let mut uri = String::from("obsidian://open?path=");
    for b in abs_path.to_string_lossy().bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri
}

/// When the pattern starts with `{iid}`: the literal text between it and the
/// next placeholder (`{iid} {title}` gives `" "`). Otherwise `None`, and
/// find-by-iid is off.
pub fn iid_prefix(pattern: &str) -> Option<String> {
    let rest = pattern.strip_prefix("{iid}")?;
    let end = rest.find('{').unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// True for a name ending in `.md` (any case) whose stem is exactly `<iid>`, or
/// starts with `<iid><sep>` when `sep` is not empty.
pub fn matches_iid(file_name: &str, iid: u64, sep: &str) -> bool {
    let Some(ext_at) = file_name.len().checked_sub(3) else {
        return false;
    };
    match file_name.get(ext_at..) {
        Some(ext) if ext.eq_ignore_ascii_case(".md") => {}
        _ => return false,
    }
    let stem = &file_name[..ext_at];
    let id = iid.to_string();
    stem == id || (!sep.is_empty() && stem.starts_with(&format!("{id}{sep}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields<'a>(iid: u64, project: &'a str, title: &'a str) -> NoteFields<'a> {
        NoteFields {
            iid,
            project,
            title,
        }
    }

    #[test]
    fn stem_follows_the_pattern() {
        let f = fields(123, "shop", "Fix login: timeout");
        assert_eq!(file_stem("{iid}", f).unwrap(), "123");
        assert_eq!(
            file_stem("{iid} {title}", f).unwrap(),
            "123 Fix login timeout"
        );
        assert_eq!(file_stem("{project}-{iid}", f).unwrap(), "shop-123");
    }

    #[test]
    fn title_loses_forbidden_characters_and_edge_dots() {
        let f = fields(7, "shop", "  ..a\\b/c:d*e?f\"g<h>i|j#k^l[m]n\to  p..  ");
        assert_eq!(
            file_stem("{iid} {title}", f).unwrap(),
            "7 abcdefghijklmn o p"
        );
    }

    #[test]
    fn title_that_sanitises_to_empty_is_invalid_for_a_title_only_pattern() {
        let f = fields(7, "shop", " ?:* ..");
        assert_eq!(file_stem("{title}", f), Err(StemError::Empty));
        // With an iid in the pattern the stem is the iid alone.
        assert_eq!(file_stem("{iid} {title}", f).unwrap(), "7");
    }

    #[test]
    fn reserved_names_and_long_stems_are_refused() {
        assert_eq!(
            file_stem("{title}", fields(1, "p", "con")),
            Err(StemError::Reserved)
        );
        assert_eq!(
            file_stem("{title}", fields(1, "p", "Nul")),
            Err(StemError::Reserved)
        );
        assert_eq!(
            file_stem("{project}", fields(1, "COM1", "t")),
            Err(StemError::Reserved)
        );
        assert!(file_stem("{title}", fields(1, "p", "console")).is_ok());
        let long = "a".repeat(201);
        assert_eq!(
            file_stem("{title}", fields(1, "p", &long)),
            Err(StemError::TooLong)
        );
        let ok = "a".repeat(200);
        assert!(file_stem("{title}", fields(1, "p", &ok)).is_ok());
    }

    #[test]
    fn stub_with_everything() {
        let text = stub(&StubFields {
            title: "Fix login: timeout",
            web_url: Some("https://gitlab.example.invalid/shop/-/issues/123"),
            labels: vec!["bug", "ui"],
            milestone: Some("Sprint 4"),
        });
        assert_eq!(
            text,
            "---\nStatus: []\nMilestone: \"Sprint 4\"\nPriority:\nLabels:\n  - \"bug\"\n  - \"ui\"\n\
             Today:\n---\n\n# Fix login: timeout\n\nhttps://gitlab.example.invalid/shop/-/issues/123\n"
        );
    }

    #[test]
    fn stub_without_optional_parts() {
        let text = stub(&StubFields {
            title: "Fix",
            web_url: None,
            labels: vec![],
            milestone: None,
        });
        assert_eq!(
            text,
            "---\nStatus: []\nMilestone:\nPriority:\nLabels: []\nToday:\n---\n\n# Fix\n"
        );
    }

    #[test]
    fn stub_escapes_quotes_and_backslashes() {
        let text = stub(&StubFields {
            title: "t",
            web_url: None,
            labels: vec!["a\"b\\c"],
            milestone: Some("m\"1"),
        });
        assert!(text.contains("  - \"a\\\"b\\\\c\"\n"));
        assert!(text.contains("Milestone: \"m\\\"1\"\n"));
    }

    #[test]
    fn uri_encodes_everything_but_unreserved() {
        let uri = obsidian_open_uri(Path::new("C:\\My Notes\\Zgłoszenia\\1 a-b_c.d~e.md"));
        assert_eq!(
            uri,
            "obsidian://open?path=C%3A%5CMy%20Notes%5CZg%C5%82oszenia%5C1%20a-b_c.d~e.md"
        );
    }

    #[test]
    fn iid_prefix_is_the_literal_after_the_iid() {
        assert_eq!(iid_prefix("{iid} {title}"), Some(" ".to_string()));
        assert_eq!(iid_prefix("{iid}"), Some(String::new()));
        assert_eq!(iid_prefix("{iid}-{title}"), Some("-".to_string()));
        assert_eq!(iid_prefix("{title} {iid}"), None);
        assert_eq!(iid_prefix("{project}-{iid}"), None);
    }

    #[test]
    fn matches_iid_by_stem() {
        assert!(matches_iid("123 x.md", 123, " "));
        assert!(matches_iid("123.md", 123, " "));
        assert!(matches_iid("123.MD", 123, ""));
        assert!(!matches_iid("1234 x.md", 123, " "));
        assert!(!matches_iid("123x.md", 123, " "));
        assert!(!matches_iid("123 x.txt", 123, " "));
        assert!(!matches_iid("123 x.md", 123, ""));
        assert!(!matches_iid("md", 123, " "));
        assert!(!matches_iid("żż.md", 123, " "));
    }

    #[test]
    fn issue_reference_parsing() {
        assert_eq!(
            parse_issue_reference("group/sub/proj#12"),
            Some((12, "proj".to_string()))
        );
        assert_eq!(parse_issue_reference("group/proj!12"), None);
        assert_eq!(parse_issue_reference("group/proj#0"), None);
        assert_eq!(parse_issue_reference("group/proj#"), None);
        assert_eq!(parse_issue_reference("group/proj12"), None);
        assert_eq!(parse_issue_reference("group/proj#+5"), None);
        assert_eq!(parse_issue_reference("#12"), None);
        assert_eq!(parse_issue_reference("group/#12"), None);
    }
}
