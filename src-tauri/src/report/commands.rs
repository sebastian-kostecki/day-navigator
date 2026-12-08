//! The report commands. The only file in `report` that imports `tauri`.
//!
//! The preview emits nothing (it changes nothing the UI shows); a send tells the
//! event log. Errors are logged by kind only, never a title, address or note.

use chrono::Local;
use tauri::{AppHandle, Manager};

use super::send::{DEADLINE, SENDING, SendContext, send, within};
use super::smtp::SmtpReportTransport;
use super::{ReportError, ReportPreview, SendReportInput, SentReport};
use crate::mail::credentials::WindowsCredentials;
use crate::settings_file::settings_path;
use crate::store::StoreHandle;
use crate::{blocking, events, on_store};

#[tauri::command]
pub async fn report_preview(app: AppHandle) -> Result<ReportPreview, ReportError> {
    let path = settings_path(&app);
    let result = on_store(app, move |store, now| {
        super::preview(store, path.as_deref(), now)
    })
    .await;
    if let Err(e) = &result {
        match e {
            ReportError::Store(_) => log::warn!("report: preview failed: {}", e.kind()),
            _ => log::debug!("report: preview refused: {}", e.kind()),
        }
    }
    result
}

/// Sends today's report on the user's click.
#[tauri::command]
pub async fn send_report(
    app: AppHandle,
    input: SendReportInput,
) -> Result<SentReport, ReportError> {
    let path = settings_path(&app);
    let handle = app.clone();
    let result = blocking(move || {
        within(DEADLINE, move || {
            let store = handle.state::<StoreHandle>();
            let context = SendContext {
                guard: &SENDING,
                store: &store,
                settings_path: path.as_deref(),
                credentials: &WindowsCredentials,
                transport: &SmtpReportTransport,
                clock: &|| Local::now().naive_local(),
            };
            let sent = send(context, &input);
            // Here, so a send that outlived the deadline still shows in the log.
            if sent.is_ok() {
                events::commands::notify(&handle);
            }
            sent
        })
    })
    .await;
    if let Err(e) = &result {
        log::warn!("report: send failed: {}", e.kind());
    }
    result
}
