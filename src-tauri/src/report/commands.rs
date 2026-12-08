//! The report commands. The only file in `report` that imports `tauri`.
//!
//! No emit (the preview changes nothing the UI shows). Errors are logged by
//! kind only, never a title, address or note.

use tauri::AppHandle;

use super::{ReportError, ReportPreview};
use crate::on_store;
use crate::settings_file::settings_path;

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
