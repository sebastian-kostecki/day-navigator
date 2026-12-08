//! The sections the settings writer knows: the ten of the settings dialog and
//! `mail`, edited from "Poczta". Which blocks each one owns, what its form
//! holds, how a form is read from the file and how it becomes blocks again.
//! Every block is checked by the validator its loader uses.
//!
//! Numbers travel as strings, so parsing rules live only here. GitLab, GitHub,
//! issue-notes, mail and report form values are work data: their `Debug` is
//! opaque.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::autostart::validate_autostart;
use super::breaks::{BreakSettings, validate_breaks};
use super::document::fingerprint;
use super::issue_notes::validate_issue_notes;
use super::mail::{Mailbox, validate_mail};
use super::report::{DEFAULT_REPORT_SUBJECT, SmtpSecurity, validate_report};
use super::work_time::validate_work_time;
use super::{
    DEFAULT_LONG_RUNNING_HOURS, DEFAULT_REFRESH_MINUTES, FieldError, ReminderSettings,
    validate_github, validate_gitlab, validate_gitlab_filter, validate_notices, validate_refresh,
    validate_reminders, validate_todo,
};
use crate::gitlab::filter::DimensionRule;
use crate::todo::DEFAULT_TODO_LIMIT;
use crate::work_time::holidays::HolidayCalendar;

const NOT_A_NUMBER: &str = "To nie jest liczba.";

macro_rules! opaque_debug {
    ($($name:ident),+) => {$(
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "(..)"))
            }
        }
    )+};
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DimensionForm {
    pub include: Vec<String>,
    pub exclude: Vec<String>,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FilterForm {
    pub projects: DimensionForm,
    pub labels: DimensionForm,
    pub milestones: DimensionForm,
    /// Empty is off.
    pub closed_days: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GitlabForm {
    /// Empty is "not configured".
    pub host: String,
    pub user: String,
    pub refresh_minutes: String,
    pub filter: FilterForm,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubForm {
    /// Empty is "not configured".
    pub repos: Vec<String>,
    pub refresh_minutes: String,
}

/// Both empty is "not configured".
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct IssueNotesForm {
    pub folder: String,
    pub file_name: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteRuleForm {
    pub from: String,
    /// Empty is "whatever the age".
    pub older_than_days: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MoveRuleForm {
    pub from: String,
    pub folder: String,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailboxForm {
    pub label: String,
    pub host: String,
    /// Empty is the default (993).
    pub port: String,
    pub username: String,
    pub enabled: bool,
    /// Empty is the server's own Trash folder.
    pub trash_folder: String,
    pub delete_rules: Vec<DeleteRuleForm>,
    pub move_rules: Vec<MoveRuleForm>,
}

/// No mailboxes is "not configured".
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MailForm {
    pub mailboxes: Vec<MailboxForm>,
}

/// Everything empty (the subject may keep its default) is "not configured".
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportForm {
    pub mailbox_host: String,
    pub mailbox_username: String,
    pub smtp_host: String,
    pub smtp_port: String,
    /// `tls` or `starttls`.
    pub security: String,
    /// Empty is the mailbox username.
    pub from: String,
    pub recipients: Vec<String>,
    pub subject: String,
    pub footer: String,
}

/// A saved "Poczta" mailbox the report can be sent from. The label is shown
/// only, never stored in `report`.
#[derive(Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MailboxOption {
    pub host: String,
    pub username: String,
    pub label: String,
}

opaque_debug!(
    ReportForm,
    MailboxOption,
    DimensionForm,
    FilterForm,
    GitlabForm,
    GithubForm,
    IssueNotesForm,
    DeleteRuleForm,
    MoveRuleForm,
    MailboxForm,
    MailForm
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodoForm {
    pub limit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkTimeForm {
    pub holidays: bool,
    pub daily_norm_hours: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemindersForm {
    pub long_running_on: bool,
    pub long_running_hours: String,
    pub not_running_after_on: bool,
    pub not_running_after: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoticesForm {
    pub new_assignments: bool,
    pub source_problems: bool,
    pub day_summary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AutostartForm {
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BreaksForm {
    pub enabled: bool,
    pub micro_every_minutes: String,
    pub micro_seconds: String,
    pub long_every: String,
    pub long_minutes: String,
    pub postpone_minutes: String,
    pub heads_up: bool,
}

/// One section to save, with its form.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "section", content = "form", rename_all = "camelCase")]
pub enum SectionInput {
    Gitlab(GitlabForm),
    Github(GithubForm),
    Todo(TodoForm),
    WorkTime(WorkTimeForm),
    Reminders(RemindersForm),
    Notices(NoticesForm),
    Autostart(AutostartForm),
    Breaks(BreaksForm),
    IssueNotes(IssueNotesForm),
    Mail(MailForm),
    Report(ReportForm),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionView<F> {
    /// Current values; the defaults where a block is absent or invalid.
    pub form: F,
    /// Keys of the blocks that fail their validator on disk.
    pub invalid_blocks: Vec<String>,
    /// One per block of the section.
    pub fingerprints: BTreeMap<String, String>,
}

/// A [`SectionView`] of `report`, plus the mailboxes to choose from.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportSectionView {
    pub form: ReportForm,
    pub invalid_blocks: Vec<String>,
    pub fingerprints: BTreeMap<String, String>,
    /// Of the saved `mail` block; empty when it is absent or invalid.
    pub mailbox_options: Vec<MailboxOption>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SectionViews {
    pub gitlab: SectionView<GitlabForm>,
    pub github: SectionView<GithubForm>,
    pub todo: SectionView<TodoForm>,
    pub work_time: SectionView<WorkTimeForm>,
    pub reminders: SectionView<RemindersForm>,
    pub notices: SectionView<NoticesForm>,
    pub autostart: SectionView<AutostartForm>,
    pub breaks: SectionView<BreaksForm>,
    pub issue_notes: SectionView<IssueNotesForm>,
    pub mail: SectionView<MailForm>,
    pub report: ReportSectionView,
}

/// Collects the invalid blocks and fingerprints while one section is read.
struct Reader<'a> {
    root: &'a Map<String, Value>,
    invalid_blocks: Vec<String>,
    fingerprints: BTreeMap<String, String>,
}

impl<'a> Reader<'a> {
    fn new(root: &'a Map<String, Value>) -> Self {
        Reader {
            root,
            invalid_blocks: Vec::new(),
            fingerprints: BTreeMap::new(),
        }
    }

    /// The block's settings; an absent block validates as `null` (the
    /// defaults). `None` marks an invalid one.
    fn block<T>(
        &mut self,
        key: &str,
        validate: impl FnOnce(&Value) -> Result<T, Vec<FieldError>>,
    ) -> Option<T> {
        let block = self.root.get(key);
        self.fingerprints
            .insert(key.to_string(), fingerprint(block));
        let result = validate(block.unwrap_or(&Value::Null)).ok();
        if result.is_none() {
            self.invalid_blocks.push(key.to_string());
        }
        result
    }

    fn finish<F>(self, form: F) -> SectionView<F> {
        SectionView {
            form,
            invalid_blocks: self.invalid_blocks,
            fingerprints: self.fingerprints,
        }
    }
}

impl SectionViews {
    pub(super) fn read(root: &Map<String, Value>) -> SectionViews {
        SectionViews {
            gitlab: read_gitlab(root),
            github: read_github(root),
            todo: read_todo(root),
            work_time: read_work_time(root),
            reminders: read_reminders(root),
            notices: read_notices(root),
            autostart: read_autostart(root),
            breaks: read_breaks(root),
            issue_notes: read_issue_notes(root),
            mail: read_mail(root),
            report: read_report(root),
        }
    }
}

fn read_gitlab(root: &Map<String, Value>) -> SectionView<GitlabForm> {
    let mut reader = Reader::new(root);
    let config = reader.block("gitlab", validate_gitlab).flatten();
    let minutes = reader
        .block("gitlabRefresh", |b| validate_refresh(b, "gitlabRefresh"))
        .unwrap_or(DEFAULT_REFRESH_MINUTES);
    let filter = reader
        .block("gitlabFilter", validate_gitlab_filter)
        .unwrap_or_default();
    let dimension = |rule: DimensionRule| DimensionForm {
        include: rule.include,
        exclude: rule.exclude,
    };
    let (host, user) = match config {
        Some(config) => (
            config.host.as_str().to_string(),
            config.user.map(|u| u.as_str().to_string()),
        ),
        None => (String::new(), None),
    };
    reader.finish(GitlabForm {
        host,
        user: user.unwrap_or_default(),
        refresh_minutes: minutes.to_string(),
        filter: FilterForm {
            projects: dimension(filter.projects),
            labels: dimension(filter.labels),
            milestones: dimension(filter.milestones),
            closed_days: filter
                .closed_days
                .map(|d| d.to_string())
                .unwrap_or_default(),
        },
    })
}

fn read_github(root: &Map<String, Value>) -> SectionView<GithubForm> {
    let mut reader = Reader::new(root);
    let config = reader.block("github", validate_github).flatten();
    let minutes = reader
        .block("githubRefresh", |b| validate_refresh(b, "githubRefresh"))
        .unwrap_or(DEFAULT_REFRESH_MINUTES);
    let repos = config
        .map(|c| c.repos.iter().map(|r| r.as_str().to_string()).collect())
        .unwrap_or_default();
    reader.finish(GithubForm {
        repos,
        refresh_minutes: minutes.to_string(),
    })
}

fn read_todo(root: &Map<String, Value>) -> SectionView<TodoForm> {
    let mut reader = Reader::new(root);
    let limit = reader
        .block("todo", validate_todo)
        .unwrap_or(DEFAULT_TODO_LIMIT);
    reader.finish(TodoForm {
        limit: limit.to_string(),
    })
}

fn read_work_time(root: &Map<String, Value>) -> SectionView<WorkTimeForm> {
    let mut reader = Reader::new(root);
    let settings = reader
        .block("workTime", validate_work_time)
        .unwrap_or_default();
    // The norm is whole minutes; the shortest `f64` text parses back to it.
    let hours = (settings.daily_norm_ms / 60_000) as f64 / 60.0;
    reader.finish(WorkTimeForm {
        holidays: settings.holidays == HolidayCalendar::Pl,
        daily_norm_hours: hours.to_string(),
    })
}

fn read_reminders(root: &Map<String, Value>) -> SectionView<RemindersForm> {
    let mut reader = Reader::new(root);
    let settings = reader
        .block("reminders", validate_reminders)
        .map(|(settings, _)| settings)
        .unwrap_or_default();
    // A reminder that is off still shows the default, ready to switch on.
    let default_time = ReminderSettings::default().not_running_after;
    reader.finish(RemindersForm {
        long_running_on: settings.long_running.is_some(),
        long_running_hours: settings
            .long_running
            .map_or(DEFAULT_LONG_RUNNING_HOURS, |d| d.as_secs() / 3600)
            .to_string(),
        not_running_after_on: settings.not_running_after.is_some(),
        not_running_after: settings
            .not_running_after
            .or(default_time)
            .map(|t| t.format("%H:%M").to_string())
            .unwrap_or_default(),
    })
}

fn read_notices(root: &Map<String, Value>) -> SectionView<NoticesForm> {
    let mut reader = Reader::new(root);
    let settings = reader
        .block("notices", validate_notices)
        .unwrap_or_default();
    reader.finish(NoticesForm {
        new_assignments: settings.new_assignments,
        source_problems: settings.source_problems,
        day_summary: settings.day_summary,
    })
}

fn read_autostart(root: &Map<String, Value>) -> SectionView<AutostartForm> {
    let mut reader = Reader::new(root);
    let settings = reader
        .block("autostart", validate_autostart)
        .unwrap_or_default();
    reader.finish(AutostartForm {
        enabled: settings.enabled,
    })
}

fn read_breaks(root: &Map<String, Value>) -> SectionView<BreaksForm> {
    let mut reader = Reader::new(root);
    let settings: BreakSettings = reader.block("breaks", validate_breaks).unwrap_or_default();
    reader.finish(BreaksForm {
        enabled: settings.enabled,
        micro_every_minutes: settings.micro_every_minutes.to_string(),
        micro_seconds: settings.micro_seconds.to_string(),
        long_every: settings.long_every.to_string(),
        long_minutes: settings.long_minutes.to_string(),
        postpone_minutes: settings.postpone_minutes.to_string(),
        heads_up: settings.heads_up,
    })
}

fn read_issue_notes(root: &Map<String, Value>) -> SectionView<IssueNotesForm> {
    let mut reader = Reader::new(root);
    let settings = reader.block("issueNotes", validate_issue_notes).flatten();
    let form = match settings {
        Some(s) => IssueNotesForm {
            folder: s.folder.to_string_lossy().into_owned(),
            file_name: s.file_name,
        },
        None => IssueNotesForm {
            folder: String::new(),
            file_name: String::new(),
        },
    };
    reader.finish(form)
}

fn mailbox_form(mailbox: Mailbox) -> MailboxForm {
    let delete_rules = mailbox
        .rules
        .delete_rules
        .into_iter()
        .map(|rule| DeleteRuleForm {
            from: rule.from,
            older_than_days: rule
                .older_than_days
                .map(|d| d.to_string())
                .unwrap_or_default(),
        })
        .collect();
    let move_rules = mailbox
        .rules
        .move_rules
        .into_iter()
        .map(|rule| MoveRuleForm {
            from: rule.from,
            folder: rule.folder,
        })
        .collect();
    MailboxForm {
        label: mailbox.label,
        host: mailbox.host,
        port: mailbox.port.to_string(),
        username: mailbox.username,
        enabled: mailbox.enabled,
        trash_folder: mailbox.trash_folder.unwrap_or_default(),
        delete_rules,
        move_rules,
    }
}

fn read_mail(root: &Map<String, Value>) -> SectionView<MailForm> {
    let mut reader = Reader::new(root);
    let settings = reader.block("mail", validate_mail).unwrap_or_default();
    reader.finish(MailForm {
        mailboxes: settings.mailboxes.into_iter().map(mailbox_form).collect(),
    })
}

fn read_report(root: &Map<String, Value>) -> ReportSectionView {
    let mut reader = Reader::new(root);
    let settings = reader.block("report", validate_report).flatten();
    let form = match settings {
        Some(s) => ReportForm {
            mailbox_host: s.mailbox_host,
            mailbox_username: s.mailbox_username,
            smtp_host: s.smtp_host,
            smtp_port: s.smtp_port.to_string(),
            security: s.security.as_str().to_string(),
            from: s.from.unwrap_or_default(),
            recipients: s.recipients,
            subject: s.subject,
            footer: s.footer,
        },
        None => ReportForm {
            mailbox_host: String::new(),
            mailbox_username: String::new(),
            smtp_host: String::new(),
            smtp_port: String::new(),
            security: SmtpSecurity::Starttls.as_str().to_string(),
            from: String::new(),
            recipients: Vec::new(),
            subject: DEFAULT_REPORT_SUBJECT.to_string(),
            footer: String::new(),
        },
    };
    // Not a block of this section: no fingerprint and no invalid mark.
    let mail = root.get("mail").and_then(|b| validate_mail(b).ok());
    let mailbox_options = mail
        .unwrap_or_default()
        .mailboxes
        .into_iter()
        .map(|mailbox| MailboxOption {
            host: mailbox.host,
            username: mailbox.username,
            label: mailbox.label,
        })
        .collect();
    let view = reader.finish(form);
    ReportSectionView {
        form: view.form,
        invalid_blocks: view.invalid_blocks,
        fingerprints: view.fingerprints,
        mailbox_options,
    }
}

/// The `report` block as typed. A port that is no number stays as text, so the
/// validator reports the field once.
fn report_block(form: &ReportForm) -> Option<Value> {
    let smtp_host = form.smtp_host.trim();
    let port = form.smtp_port.trim();
    let from = form.from.trim();
    let recipients: Vec<String> = form
        .recipients
        .iter()
        .map(|r| r.trim().to_string())
        .collect();
    // The security mode alone configures nothing, and neither does the subject
    // the empty form starts with.
    let unconfigured = form.mailbox_host.is_empty()
        && form.mailbox_username.is_empty()
        && smtp_host.is_empty()
        && port.is_empty()
        && from.is_empty()
        && recipients.is_empty()
        && form.footer.is_empty()
        && (form.subject.is_empty() || form.subject == DEFAULT_REPORT_SUBJECT);
    if unconfigured {
        return None;
    }
    let smtp_port = port
        .parse::<u64>()
        .ok()
        .map(Value::from)
        .or_else(|| text(port));
    let mailbox = object([
        ("host", text(&form.mailbox_host)),
        ("username", text(&form.mailbox_username)),
    ]);
    object([
        ("mailbox", mailbox),
        ("smtpHost", text(smtp_host)),
        ("smtpPort", smtp_port),
        ("security", text(&form.security)),
        ("from", text(from)),
        ("recipients", list(&recipients)),
        ("subject", text(&form.subject)),
        ("footer", text(&form.footer)),
    ])
}

/// Runs the validator of the block `key`, keeping only its errors.
pub(super) fn check_block(key: &str, block: &Value) -> Result<(), Vec<FieldError>> {
    match key {
        "gitlab" => validate_gitlab(block).map(drop),
        "github" => validate_github(block).map(drop),
        "gitlabRefresh" | "githubRefresh" => validate_refresh(block, key).map(drop),
        "gitlabFilter" => validate_gitlab_filter(block).map(drop),
        "todo" => validate_todo(block).map(drop),
        "workTime" => validate_work_time(block).map(drop),
        "reminders" => validate_reminders(block).map(drop),
        "notices" => validate_notices(block).map(drop),
        "autostart" => validate_autostart(block).map(drop),
        "breaks" => validate_breaks(block).map(drop),
        "issueNotes" => validate_issue_notes(block).map(drop),
        "mail" => validate_mail(block).map(drop),
        "report" => validate_report(block).map(drop),
        _ => Ok(()),
    }
}

/// A block to write; `None` leaves its key out of the file.
pub(super) type Block = (&'static str, Option<Value>);

/// An object in the order given; no keys at all is no block.
fn object<const N: usize>(entries: [(&str, Option<Value>); N]) -> Option<Value> {
    let map: Map<String, Value> = entries
        .into_iter()
        .filter_map(|(key, value)| value.map(|v| (key.to_string(), v)))
        .collect();
    (!map.is_empty()).then_some(Value::Object(map))
}

fn text(value: &str) -> Option<Value> {
    (!value.is_empty()).then(|| Value::from(value))
}

fn list(entries: &[String]) -> Option<Value> {
    (!entries.is_empty()).then(|| Value::from(entries.to_vec()))
}

fn dimension(form: &DimensionForm) -> Option<Value> {
    object([
        ("include", list(&form.include)),
        ("exclude", list(&form.exclude)),
    ])
}

/// A numeric input as a JSON number; empty is `None` (the default). Range and
/// integer rules stay with the validator.
fn number(input: &str, field: &str, errors: &mut Vec<FieldError>) -> Option<Value> {
    let input = input.trim();
    if input.is_empty() {
        return None;
    }
    if let Ok(n) = input.parse::<i64>() {
        return Some(Value::from(n));
    }
    match input.parse::<f64>() {
        Ok(n) if n.is_finite() => Some(Value::from(n)),
        _ => {
            errors.push(FieldError::new(field, NOT_A_NUMBER));
            None
        }
    }
}

/// A numeric input of a mailbox or one of its rules, like `number`, with its
/// place in the nested lists.
fn nested_number(
    input: &str,
    field: &str,
    path: &[usize],
    errors: &mut Vec<FieldError>,
) -> Option<Value> {
    let mut found = Vec::new();
    let value = number(input, field, &mut found);
    errors.extend(found.into_iter().map(|e| FieldError {
        path: path.to_vec(),
        ..e
    }));
    value
}

/// An entry of a list: an object even with no keys, so the validator names its
/// empty fields and no entry is dropped.
fn entry<const N: usize>(entries: [(&str, Option<Value>); N]) -> Value {
    object(entries).unwrap_or_else(|| Value::Object(Map::new()))
}

/// The mailbox at `index` as typed. Surrounding spaces are dropped, except in
/// folder names, which are the server's.
fn mailbox_block(form: &MailboxForm, index: usize, errors: &mut Vec<FieldError>) -> Value {
    let port = nested_number(&form.port, "mail.mailboxes.port", &[index], errors);
    let delete_rules: Vec<Value> = form
        .delete_rules
        .iter()
        .enumerate()
        .map(|(rule_index, rule)| {
            let days = nested_number(
                &rule.older_than_days,
                "mail.mailboxes.deleteRules.olderThanDays",
                &[index, rule_index],
                errors,
            );
            entry([("from", text(rule.from.trim())), ("olderThanDays", days)])
        })
        .collect();
    let move_rules: Vec<Value> = form
        .move_rules
        .iter()
        .map(|rule| {
            entry([
                ("from", text(rule.from.trim())),
                ("folder", text(&rule.folder)),
            ])
        })
        .collect();
    entry([
        ("label", text(form.label.trim())),
        ("host", text(form.host.trim())),
        ("port", port),
        ("username", text(form.username.trim())),
        ("enabled", Some(Value::Bool(form.enabled))),
        ("trashFolder", text(&form.trash_folder)),
        ("deleteRules", Some(Value::Array(delete_rules))),
        ("moveRules", Some(Value::Array(move_rules))),
    ])
}

impl SectionInput {
    /// The section's id, as the UI names it; safe to log.
    pub fn name(&self) -> &'static str {
        match self {
            SectionInput::Gitlab(_) => "gitlab",
            SectionInput::Github(_) => "github",
            SectionInput::Todo(_) => "todo",
            SectionInput::WorkTime(_) => "workTime",
            SectionInput::Reminders(_) => "reminders",
            SectionInput::Notices(_) => "notices",
            SectionInput::Autostart(_) => "autostart",
            SectionInput::Breaks(_) => "breaks",
            SectionInput::IssueNotes(_) => "issueNotes",
            SectionInput::Mail(_) => "mail",
            SectionInput::Report(_) => "report",
        }
    }

    /// The top-level keys this section owns.
    pub(super) fn block_keys(&self) -> &'static [&'static str] {
        match self {
            SectionInput::Gitlab(_) => &["gitlab", "gitlabRefresh", "gitlabFilter"],
            SectionInput::Github(_) => &["github", "githubRefresh"],
            SectionInput::Todo(_) => &["todo"],
            SectionInput::WorkTime(_) => &["workTime"],
            SectionInput::Reminders(_) => &["reminders"],
            SectionInput::Notices(_) => &["notices"],
            SectionInput::Autostart(_) => &["autostart"],
            SectionInput::Breaks(_) => &["breaks"],
            SectionInput::IssueNotes(_) => &["issueNotes"],
            SectionInput::Mail(_) => &["mail"],
            SectionInput::Report(_) => &["report"],
        }
    }

    /// The blocks the form stands for, all validated. The errors cover every
    /// bad field of every block.
    pub(super) fn build(&self) -> Result<Vec<Block>, Vec<FieldError>> {
        let mut errors = Vec::new();
        let blocks = self.blocks(&mut errors);
        for (key, block) in &blocks {
            if let Some(Err(found)) = block.as_ref().map(|b| check_block(key, b)) {
                errors.extend(found);
            }
        }
        if errors.is_empty() {
            Ok(blocks)
        } else {
            Err(errors)
        }
    }

    /// The blocks as typed; a number that does not parse is reported and left
    /// out.
    fn blocks(&self, errors: &mut Vec<FieldError>) -> Vec<Block> {
        match self {
            SectionInput::Gitlab(form) => {
                // No host is "not configured", whatever the user field says.
                let gitlab = if form.host.is_empty() {
                    None
                } else {
                    object([("host", text(&form.host)), ("user", text(&form.user))])
                };
                let minutes = number(&form.refresh_minutes, "gitlabRefresh.minutes", errors);
                let filter = &form.filter;
                let closed_days = number(&filter.closed_days, "gitlabFilter.closedDays", errors);
                let gitlab_filter = object([
                    ("projects", dimension(&filter.projects)),
                    ("labels", dimension(&filter.labels)),
                    ("milestones", dimension(&filter.milestones)),
                    ("closedDays", closed_days),
                ]);
                vec![
                    ("gitlab", gitlab),
                    ("gitlabRefresh", object([("minutes", minutes)])),
                    ("gitlabFilter", gitlab_filter),
                ]
            }
            SectionInput::Github(form) => {
                let minutes = number(&form.refresh_minutes, "githubRefresh.minutes", errors);
                vec![
                    ("github", object([("repos", list(&form.repos))])),
                    ("githubRefresh", object([("minutes", minutes)])),
                ]
            }
            SectionInput::Todo(form) => {
                let limit = number(&form.limit, "todo.limit", errors);
                vec![("todo", object([("limit", limit)]))]
            }
            SectionInput::WorkTime(form) => {
                // `true` is the default (`"pl"`), so only `false` is written.
                let holidays = (!form.holidays).then_some(Value::Bool(false));
                // A decimal comma is accepted for the hours.
                let hours = form.daily_norm_hours.replace(',', ".");
                let norm = number(&hours, "workTime.dailyNormHours", errors);
                let work_time = object([("holidays", holidays), ("dailyNormHours", norm)]);
                vec![("workTime", work_time)]
            }
            SectionInput::Reminders(form) => {
                let off = Some(Value::Bool(false));
                let hours = if form.long_running_on {
                    let field = "reminders.longRunningHours";
                    number(&form.long_running_hours, field, errors)
                } else {
                    off.clone()
                };
                let after = if form.not_running_after_on {
                    text(form.not_running_after.trim())
                } else {
                    off
                };
                let reminders = object([("longRunningHours", hours), ("notRunningAfter", after)]);
                vec![("reminders", reminders)]
            }
            SectionInput::Notices(form) => {
                let notices = object([
                    ("newAssignments", Some(Value::Bool(form.new_assignments))),
                    ("sourceProblems", Some(Value::Bool(form.source_problems))),
                    ("daySummary", Some(Value::Bool(form.day_summary))),
                ]);
                vec![("notices", notices)]
            }
            SectionInput::Autostart(form) => {
                let autostart = object([("enabled", Some(Value::Bool(form.enabled)))]);
                vec![("autostart", autostart)]
            }
            SectionInput::Breaks(form) => {
                // `true` is the default for both switches, so only `false` is
                // written; an empty number is the default and leaves its key out.
                let off = |on: bool| (!on).then_some(Value::Bool(false));
                let mut num =
                    |input: &str, key: &str| number(input, &format!("breaks.{key}"), errors);
                let breaks = object([
                    ("enabled", off(form.enabled)),
                    (
                        "microEveryMinutes",
                        num(&form.micro_every_minutes, "microEveryMinutes"),
                    ),
                    ("microSeconds", num(&form.micro_seconds, "microSeconds")),
                    ("longEvery", num(&form.long_every, "longEvery")),
                    ("longMinutes", num(&form.long_minutes, "longMinutes")),
                    (
                        "postponeMinutes",
                        num(&form.postpone_minutes, "postponeMinutes"),
                    ),
                    ("headsUp", off(form.heads_up)),
                ]);
                vec![("breaks", breaks)]
            }
            SectionInput::IssueNotes(form) => {
                // Both empty is "not configured": no block. One empty is left to
                // the validator, which names the empty field.
                let issue_notes = object([
                    ("folder", text(form.folder.trim())),
                    ("fileName", text(form.file_name.trim())),
                ]);
                vec![("issueNotes", issue_notes)]
            }
            SectionInput::Mail(form) => {
                let mailboxes: Vec<Value> = form
                    .mailboxes
                    .iter()
                    .enumerate()
                    .map(|(index, mailbox)| mailbox_block(mailbox, index, errors))
                    .collect();
                // No mailboxes is no block.
                let mailboxes = (!mailboxes.is_empty()).then_some(Value::Array(mailboxes));
                vec![("mail", object([("mailboxes", mailboxes)]))]
            }
            SectionInput::Report(form) => vec![("report", report_block(form))],
        }
    }
}
