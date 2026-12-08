//! Pure rules of the day report: today's "To do" list becomes rows, and the
//! rows with the user's "Dziś" selection become the message.
//!
//! No `tauri`, store or clock: the day is a parameter. Every title, reference,
//! note, URL and footer goes into the HTML through `escape`.

use std::collections::{BTreeSet, HashMap};

use chrono::NaiveDate;
use serde::Serialize;

use super::ReportError;
use crate::events::ItemSource;
use crate::settings::ReportSettings;
use crate::space::Space;
use crate::todo::{TodoEntry, TodoList};

const DATE_PLACEHOLDER: &str = "{date}";
const DATE_FORMAT: &str = "%d.%m.%Y";
const TODAY_HEADING: &str = "Dziś";
const NEXT_HEADING: &str = "Dalej";
const NO_ROWS: &str = "Brak pozycji.";

const TABLE_STYLE: &str = "border-collapse:collapse;margin:0 0 16px 0";
const CELL_STYLE: &str =
    "border:1px solid #cccccc;padding:4px 8px;text-align:left;vertical-align:top";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowStatus {
    Done,
    ClosedInSource,
    Open,
}

impl RowStatus {
    fn label(self) -> &'static str {
        match self {
            RowStatus::Done => "Zrobione",
            RowStatus::ClosedInSource => "Zamknięte w źródle",
            RowStatus::Open => "W toku",
        }
    }
}

/// One entry of today's list that may go into the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportRow {
    pub todo_id: i64,
    pub source: ItemSource,
    pub reference: Option<String>,
    pub title: String,
    pub web_url: Option<String>,
    /// An own task's note, never blank.
    pub note: Option<String>,
    pub status: RowStatus,
}

/// The composed message and its counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReportMail {
    pub subject: String,
    pub html: String,
    pub text: String,
    /// Finished entries in "Dziś" (done or closed in the source).
    pub done_count: u32,
    /// Entries in "Dalej".
    pub next_count: u32,
}

/// The list's entries in list order, without own tasks of the private space.
/// `notes` maps an own task id to its note.
pub fn candidates(list: &TodoList, notes: &HashMap<i64, String>) -> Vec<ReportRow> {
    list.items
        .iter()
        .filter_map(|item| {
            let (source, reference, title, web_url, note, closed_in_source) = match &item.entry {
                TodoEntry::Own {
                    space: Space::Private,
                    ..
                } => return None,
                TodoEntry::Own {
                    task_id,
                    space: Space::Work,
                    title,
                } => {
                    let note = notes.get(task_id).filter(|n| !n.trim().is_empty()).cloned();
                    (ItemSource::Own, None, title, None, note, false)
                }
                TodoEntry::Gitlab {
                    reference,
                    title,
                    web_url,
                    closed_in_source,
                    ..
                } => (
                    ItemSource::Gitlab,
                    Some(reference.clone()),
                    title,
                    web_url.clone(),
                    None,
                    *closed_in_source,
                ),
                TodoEntry::Github {
                    reference,
                    title,
                    web_url,
                    closed_in_source,
                } => (
                    ItemSource::Github,
                    Some(reference.clone()),
                    title,
                    web_url.clone(),
                    None,
                    *closed_in_source,
                ),
            };
            let status = match (item.ticked, closed_in_source) {
                (false, _) => RowStatus::Open,
                (true, true) => RowStatus::ClosedInSource,
                (true, false) => RowStatus::Done,
            };
            Some(ReportRow {
                todo_id: item.id,
                source,
                reference,
                title: title.clone(),
                web_url,
                note,
                status,
            })
        })
        .collect()
}

/// The subject template with `{date}` filled in.
pub fn render_subject(template: &str, day: NaiveDate) -> String {
    template.replace(DATE_PLACEHOLDER, &date_text(day))
}

/// "Dziś" is the rows named by `today_ids`, "Dalej" every open row, both in
/// the order of `rows`. `StaleSelection` when an id is not among the rows,
/// `Empty` when both sections are empty.
pub fn compose(
    day: NaiveDate,
    rows: &[ReportRow],
    today_ids: &BTreeSet<i64>,
    settings: &ReportSettings,
) -> Result<ReportMail, ReportError> {
    let known: BTreeSet<i64> = rows.iter().map(|r| r.todo_id).collect();
    if !today_ids.is_subset(&known) {
        return Err(ReportError::StaleSelection);
    }
    let today: Vec<&ReportRow> = rows
        .iter()
        .filter(|r| today_ids.contains(&r.todo_id))
        .collect();
    let next: Vec<&ReportRow> = rows
        .iter()
        .filter(|r| r.status == RowStatus::Open)
        .collect();
    if today.is_empty() && next.is_empty() {
        return Err(ReportError::Empty);
    }
    let heading = format!("Raport: {}", date_text(day));
    Ok(ReportMail {
        subject: render_subject(&settings.subject, day),
        html: html(&heading, &today, &next, &settings.footer),
        text: text(&heading, &today, &next, &settings.footer),
        done_count: today.iter().filter(|r| r.status != RowStatus::Open).count() as u32,
        next_count: next.len() as u32,
    })
}

fn date_text(day: NaiveDate) -> String {
    day.format(DATE_FORMAT).to_string()
}

/// The one HTML escape, safe in text and in a quoted attribute.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            other => out.push(other),
        }
    }
    out
}

/// Escaped text with its line breaks kept.
fn escape_lines(text: &str) -> String {
    text.lines().map(escape).collect::<Vec<_>>().join("<br>")
}

/// The URL to link or print; anything but `https` is left out.
fn https_url(row: &ReportRow) -> Option<&str> {
    row.web_url.as_deref().filter(|u| u.starts_with("https://"))
}

fn html(heading: &str, today: &[&ReportRow], next: &[&ReportRow], footer: &str) -> String {
    let mut out = String::from(
        "<!DOCTYPE html><html><head><meta charset=\"utf-8\"></head>\
         <body style=\"font-family:Segoe UI,Arial,sans-serif;font-size:14px\">",
    );
    out.push_str(&format!("<h2>{}</h2>", escape(heading)));
    html_section(&mut out, TODAY_HEADING, today, true);
    html_section(&mut out, NEXT_HEADING, next, false);
    if !footer.trim().is_empty() {
        out.push_str(&format!("<p>{}</p>", escape_lines(footer)));
    }
    out.push_str("</body></html>");
    out
}

fn html_section(out: &mut String, heading: &str, rows: &[&ReportRow], with_status: bool) {
    out.push_str(&format!("<h3>{heading}</h3>"));
    if rows.is_empty() {
        out.push_str(&format!("<p>{NO_ROWS}</p>"));
        return;
    }
    out.push_str(&format!("<table style=\"{TABLE_STYLE}\"><tr>"));
    let status_header = with_status.then_some("Status");
    for header in ["No", "Zadanie"].into_iter().chain(status_header) {
        out.push_str(&format!("<th style=\"{CELL_STYLE}\">{header}</th>"));
    }
    out.push_str("</tr>");
    for (index, row) in rows.iter().enumerate() {
        out.push_str(&format!(
            "<tr><td style=\"{CELL_STYLE}\">{}</td><td style=\"{CELL_STYLE}\">",
            index + 1
        ));
        if let Some(reference) = &row.reference {
            out.push_str(&escape(reference));
            out.push(' ');
        }
        match https_url(row) {
            Some(url) => out.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                escape(url),
                escape(&row.title)
            )),
            None => out.push_str(&escape(&row.title)),
        }
        if let Some(note) = &row.note {
            out.push_str(&format!("<div>{}</div>", escape_lines(note)));
        }
        out.push_str("</td>");
        if with_status {
            out.push_str(&format!(
                "<td style=\"{CELL_STYLE}\">{}</td>",
                row.status.label()
            ));
        }
        out.push_str("</tr>");
    }
    out.push_str("</table>");
}

fn text(heading: &str, today: &[&ReportRow], next: &[&ReportRow], footer: &str) -> String {
    let mut out = format!("{heading}\n");
    text_section(&mut out, TODAY_HEADING, today, true);
    text_section(&mut out, NEXT_HEADING, next, false);
    if !footer.trim().is_empty() {
        out.push('\n');
        for line in footer.lines() {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn text_section(out: &mut String, heading: &str, rows: &[&ReportRow], with_status: bool) {
    out.push_str(&format!("\n{heading}\n"));
    if rows.is_empty() {
        out.push_str(&format!("{NO_ROWS}\n"));
        return;
    }
    for (index, row) in rows.iter().enumerate() {
        out.push_str(&format!("{}. ", index + 1));
        if let Some(reference) = &row.reference {
            out.push_str(reference);
            out.push(' ');
        }
        out.push_str(&row.title);
        if with_status {
            out.push_str(&format!(" ({})", row.status.label()));
        }
        out.push('\n');
        if let Some(url) = https_url(row) {
            out.push_str(&format!("   {url}\n"));
        }
        if let Some(note) = &row.note {
            for line in note.lines() {
                out.push_str(&format!("   {line}\n"));
            }
        }
    }
}
