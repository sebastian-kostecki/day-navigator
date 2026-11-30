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

/// The pattern with its placeholders filled in, as is.
fn render(pattern: &str, iid: u64, project: &str, title: &str) -> String {
    pattern
        .replace("{iid}", &iid.to_string())
        .replace("{project}", project)
        .replace("{title}", title)
}

/// Cuts the title so that the rendered pattern fits `STEM_CHARS_MAX`; a
/// repeated `{title}` splits the room left. Trailing spaces and dots of the cut
/// are dropped.
fn shorten_title<'a>(pattern: &str, fields: NoteFields<'_>, title: &'a str) -> &'a str {
    let uses = pattern.matches("{title}").count();
    let fixed = render(pattern, fields.iid, fields.project, "")
        .chars()
        .count();
    let Some(room) = STEM_CHARS_MAX.saturating_sub(fixed).checked_div(uses) else {
        return title;
    };
    match title.char_indices().nth(room) {
        Some((end, _)) => title[..end].trim_end_matches([' ', '.']),
        None => title,
    }
}

/// The file name (without `.md`) the pattern gives for these fields. The title
/// is sanitised first, then shortened when the stem would be over 200
/// characters. The stem is an error when empty, still over 200 characters (the
/// other parts alone are too long) or a reserved Windows name. Leading and
/// trailing spaces and dots of the whole stem are dropped (Windows would drop
/// the trailing ones anyway), so `{iid} {title}` with an empty title gives
/// `<iid>`.
pub fn file_stem(pattern: &str, fields: NoteFields<'_>) -> Result<String, StemError> {
    let title = sanitize_title(fields.title);
    let title = shorten_title(pattern, fields, &title);
    let rendered = render(pattern, fields.iid, fields.project, title);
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

/// Find-by-iid is on only for a pattern that starts with `{iid}`.
pub fn finds_by_iid(pattern: &str) -> bool {
    pattern.starts_with("{iid}")
}

/// True for a `.md` name that the pattern gives for this iid and project with
/// any title: `{title}` is the only wildcard, everything else must match, and
/// case is ignored as Windows does. The name for an empty title counts too
/// (`{iid} {title}` takes `12.md`). A `{title}` right after `{iid}` is not a
/// wildcard, so that a longer iid is never taken. Always false when find-by-iid
/// is off.
pub fn matches_any_title(file_name: &str, pattern: &str, iid: u64, project: &str) -> bool {
    if !finds_by_iid(pattern) {
        return false;
    }
    let name = file_name.to_lowercase();
    let Some(stem) = name.strip_suffix(".md") else {
        return false;
    };
    let untitled = render(pattern, iid, project, "").to_lowercase();
    if stem == untitled.trim_matches([' ', '.']) {
        return true;
    }
    if pattern.starts_with("{iid}{title}") {
        return false;
    }
    // The text around the titles; without a `{title}` only the name above fits.
    let parts: Vec<String> = pattern
        .split("{title}")
        .map(|part| render(part, iid, project, "").to_lowercase())
        .collect();
    let [first, middle @ .., last] = parts.as_slice() else {
        return false;
    };
    let Some(mut rest) = stem.strip_prefix(first.as_str()) else {
        return false;
    };
    for part in middle {
        let Some(at) = rest.find(part.as_str()) else {
            return false;
        };
        rest = &rest[at + part.len()..];
    }
    rest.ends_with(last.trim_end_matches([' ', '.']))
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
    fn reserved_names_are_refused() {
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
    }

    #[test]
    fn a_long_title_is_shortened_to_fit() {
        let long = "a".repeat(255);
        assert_eq!(
            file_stem("{iid} {title}", fields(12, "p", &long)).unwrap(),
            format!("12 {}", "a".repeat(197))
        );
        assert_eq!(
            file_stem("{title}", fields(12, "p", &long)).unwrap(),
            "a".repeat(200)
        );
        // A repeated title splits the room.
        assert_eq!(
            file_stem("{title} {title}", fields(12, "p", &long)).unwrap(),
            format!("{0} {0}", "a".repeat(99))
        );
        // The cut leaves no trailing space or dot.
        let spaced = format!("{} . {}", "a".repeat(194), "b".repeat(50));
        assert_eq!(
            file_stem("{iid} {title}", fields(12, "p", &spaced)).unwrap(),
            format!("12 {}", "a".repeat(194))
        );
        let exact = "a".repeat(200);
        assert_eq!(file_stem("{title}", fields(1, "p", &exact)).unwrap(), exact);
    }

    #[test]
    fn a_long_non_ascii_title_is_cut_between_characters() {
        let long = "ż".repeat(255);
        assert_eq!(
            file_stem("{iid} {title}", fields(12, "p", &long)).unwrap(),
            format!("12 {}", "ż".repeat(197))
        );
    }

    #[test]
    fn fixed_parts_that_are_too_long_are_refused() {
        let project = "p".repeat(201);
        assert_eq!(
            file_stem("{project} {title}", fields(1, &project, "t")),
            Err(StemError::TooLong)
        );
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
    fn find_by_iid_is_on_for_a_leading_iid_only() {
        assert!(finds_by_iid("{iid} {title}"));
        assert!(finds_by_iid("{iid}"));
        assert!(!finds_by_iid("{title} {iid}"));
        assert!(!finds_by_iid("{project}-{iid}"));
        assert!(!matches_any_title(
            "shop-123.md",
            "{project}-{iid}",
            123,
            "shop"
        ));
    }

    #[test]
    fn any_title_matches_after_the_iid() {
        let m = |name: &str, pattern: &str| matches_any_title(name, pattern, 123, "shop");
        assert!(m("123 x.md", "{iid} {title}"));
        assert!(m("123.md", "{iid} {title}"));
        assert!(m("123.MD", "{iid}"));
        assert!(!m("1234 x.md", "{iid} {title}"));
        assert!(!m("123x.md", "{iid} {title}"));
        assert!(!m("123 x.txt", "{iid} {title}"));
        assert!(!m("123 x.md", "{iid}"));
        assert!(!m("md", "{iid} {title}"));
        assert!(!m("żż.md", "{iid} {title}"));
        assert!(m("123.md", "{iid}{title}"));
        assert!(!m("1234.md", "{iid}{title}"));
    }

    #[test]
    fn the_project_and_every_literal_must_match() {
        let m = |name: &str, pattern: &str| matches_any_title(name, pattern, 12, "shop");
        assert!(m("12-shop.md", "{iid}-{project}"));
        assert!(m("12-Shop.md", "{iid}-{project}"));
        assert!(!m("12-blog.md", "{iid}-{project}"));
        assert!(!m("12-shop old.md", "{iid}-{project}"));

        let three = "{iid} {project} {title}";
        assert!(m("12 shop Old title.md", three));
        assert!(m("12 SHOP Old title.md", three));
        assert!(m("12 shop.md", three));
        assert!(!m("12 blog Old title.md", three));
        assert!(!m("12 shopping Old title.md", three));
        assert!(!m("12.md", three));

        let tail = "{iid} - {title} ({project}).";
        assert!(m("12 - Old title (shop).md", tail));
        assert!(!m("12 - Old title (blog).md", tail));
        assert!(!m("12 Old title (shop).md", tail));

        let twice = "{iid} {title} @ {title}";
        assert!(m("12 a @ b.md", twice));
        assert!(!m("12 a b.md", twice));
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
