//! "Raport dnia": today's work from the "To do" list, composed for an e-mail.
//!
//! No `tauri` import (only `commands.rs` has one): `now` is a parameter. The
//! rules are in `rules.rs`; this file reads what they need, `send.rs` sends and
//! `smtp.rs` is the only code that speaks SMTP. Titles, notes and the `report`
//! block are work data: they are never logged.

pub mod commands;
pub mod error;
pub mod rules;
pub mod send;
pub mod smtp;

#[cfg(test)]
mod send_tests;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;

use chrono::{NaiveDate, NaiveDateTime};
use serde::Serialize;

use crate::events;
use crate::own_tasks;
use crate::settings::{ReportSettings, load_report, load_todo_limit};
use crate::store::Store;
use crate::todo::{self, TodoEntry, TodoError};
pub use error::ReportError;
pub use rules::{ReportMail, ReportRow, RowStatus, candidates, compose, render_subject};
pub use send::{SendReportInput, SentReport};

/// What the dialog shows before sending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportPreview {
    /// The list's local day, `YYYY-MM-DD`.
    pub day: String,
    pub rows: Vec<ReportRow>,
    /// Rendered for today.
    pub subject: String,
    pub recipients_count: u32,
    pub footer: String,
    /// Local `HH:MM` of today's last sent report.
    pub last_sent_at: Option<String>,
    /// Sent back with the send, see [`preview_token`].
    pub preview_token: String,
}

/// Stands for what a preview showed. A send makes it again from the current
/// list and settings and refuses a difference, so nothing goes out unseen.
/// Compared only within one run of the app.
fn preview_token(day: NaiveDate, rows: &[ReportRow], settings: &ReportSettings) -> String {
    let shown = (
        day.to_string(),
        rows,
        &settings.subject,
        &settings.footer,
        &settings.recipients,
    );
    let mut hasher = DefaultHasher::new();
    // Strings, numbers and unit variants always serialize.
    serde_json::to_string(&shown)
        .unwrap_or_default()
        .hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

/// The `report` block; `settings_path` is `None` when the config dir cannot be
/// resolved.
fn settings(settings_path: Option<&Path>) -> Result<ReportSettings, ReportError> {
    let path = settings_path.ok_or(ReportError::SettingsInvalid)?;
    load_report(path)
        .map_err(|_| ReportError::SettingsInvalid)?
        .ok_or(ReportError::NotConfigured)
}

/// Today's candidate rows with the list's day. `todo::list` is a write
/// (roll-over): keep this on the blocking pool.
fn today_rows(
    store: &mut Store,
    settings_path: Option<&Path>,
    now: NaiveDateTime,
) -> Result<(String, Vec<ReportRow>), ReportError> {
    let limit = settings_path.map_or(Err(TodoError::ConfigDirUnresolved), load_todo_limit);
    let list = todo::list(store, now.date(), now, limit)?;
    let notes: HashMap<i64, String> = if list
        .items
        .iter()
        .any(|i| matches!(i.entry, TodoEntry::Own { .. }))
    {
        own_tasks::list(store)?
            .into_iter()
            .map(|t| (t.id, t.note))
            .collect()
    } else {
        HashMap::new()
    };
    let rows = candidates(&list, &notes);
    Ok((list.day, rows))
}

/// The preview of today's report.
pub fn preview(
    store: &mut Store,
    settings_path: Option<&Path>,
    now: NaiveDateTime,
) -> Result<ReportPreview, ReportError> {
    let settings = settings(settings_path)?;
    let (day, rows) = today_rows(store, settings_path, now)?;
    let last_sent_at = events::last_report_sent(store, now.date())?;
    let preview_token = preview_token(now.date(), &rows, &settings);
    Ok(ReportPreview {
        day,
        rows,
        subject: render_subject(&settings.subject, now.date()),
        recipients_count: settings.recipients.len() as u32,
        footer: settings.footer,
        last_sent_at,
        preview_token,
    })
}
