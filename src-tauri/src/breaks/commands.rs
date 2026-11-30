//! Tauri commands for the break rhythm: thin async wrappers over the engine.
//! Each runs on the blocking pool; an action goes through
//! `BreakEngine::dispatch` (its effects run there), wakes the thread, then the
//! status is read with today's counts from the store (best effort: a failed
//! read leaves them out). Errors are logged by kind only.

use chrono::Local;
use serde::Serialize;
use tauri::{AppHandle, Manager};

use super::engine::{BreakEngine, now_ms};
use super::view::BreakStatus;
use super::{Input, PauseLength};
use crate::blocking;
use crate::events;
use crate::store::{StoreError, StoreHandle};

/// Why a break command failed. Carries no content.
#[derive(Debug, Clone, thiserror::Error, Serialize)]
#[serde(tag = "kind", content = "detail")]
pub enum BreaksError {
    #[error("app data store error: {0}")]
    Store(StoreError),
    /// Only 30, 60 and 120 minutes are accepted; nothing changed.
    #[error("the pause length is not accepted")]
    InvalidPauseLength,
    /// The engine is not running, or the blocking task could not finish.
    #[error("background task failed")]
    Background,
}

impl From<StoreError> for BreaksError {
    fn from(e: StoreError) -> Self {
        BreaksError::Store(e)
    }
}

impl From<crate::BackgroundFailed> for BreaksError {
    fn from(_: crate::BackgroundFailed) -> Self {
        BreaksError::Background
    }
}

impl BreaksError {
    /// The variant name, for logs (carries no content).
    fn kind(&self) -> &'static str {
        match self {
            BreaksError::Store(e) => e.kind(),
            BreaksError::InvalidPauseLength => "InvalidPauseLength",
            BreaksError::Background => "Background",
        }
    }
}

/// Runs `action` (if any) through the engine, then reads the status.
async fn run(app: AppHandle, action: Option<Input>) -> Result<BreakStatus, BreaksError> {
    let result = blocking(move || {
        let engine = app
            .try_state::<BreakEngine>()
            .ok_or(BreaksError::Background)?;
        let now = now_ms();
        let core = match action {
            Some(input) => {
                let core = engine.dispatch(&app, input, now);
                engine.wake();
                core
            }
            None => engine.status_core(now),
        };
        let settings = engine.settings();
        let today = Local::now().date_naive();
        // Best effort: a store error must not turn a stepped engine into a failure.
        let counts = match app
            .state::<StoreHandle>()
            .with_store(today, |s| s.read(|c| events::break_counts(c, today)))
        {
            Ok(counts) => Some(counts),
            Err(StoreError::Busy) => {
                log::debug!("breaks: counts busy");
                None
            }
            Err(e) => {
                log::warn!("breaks: counts unavailable: {}", e.kind());
                None
            }
        };
        Ok(BreakStatus::from_core(core, &settings, counts))
    })
    .await;
    if let Err(e) = &result {
        if matches!(e, BreaksError::Store(StoreError::Busy)) {
            log::debug!("breaks: command busy");
        } else {
            log::warn!("breaks: command failed: {}", e.kind());
        }
    }
    result
}

/// The phase, the next or open break, and today's counts.
#[tauri::command]
pub async fn break_status(app: AppHandle) -> Result<BreakStatus, BreaksError> {
    run(app, None).await
}

/// "Odłóż": ignored unless a break is open and not yet postponed.
#[tauri::command]
pub async fn postpone_break(app: AppHandle) -> Result<BreakStatus, BreaksError> {
    run(app, Some(Input::Postpone)).await
}

/// "Pomiń": ignored unless a break is open.
#[tauri::command]
pub async fn skip_break(app: AppHandle) -> Result<BreakStatus, BreaksError> {
    run(app, Some(Input::Skip)).await
}

/// Pauses the breaks for 30, 60 or 120 minutes. Any other value is refused and
/// changes nothing.
#[tauri::command]
pub async fn pause_breaks(app: AppHandle, minutes: u32) -> Result<BreakStatus, BreaksError> {
    let length = PauseLength::from_minutes(minutes).ok_or(BreaksError::InvalidPauseLength)?;
    run(app, Some(Input::Pause { minutes: length })).await
}

/// "Wznów": ignored unless paused.
#[tauri::command]
pub async fn resume_breaks(app: AppHandle) -> Result<BreakStatus, BreaksError> {
    run(app, Some(Input::Resume)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_error_serializes_as_a_tagged_kind() {
        assert_eq!(
            serde_json::to_string(&BreaksError::InvalidPauseLength).unwrap(),
            r#"{"kind":"InvalidPauseLength"}"#
        );
        assert_eq!(
            serde_json::to_string(&BreaksError::Background).unwrap(),
            r#"{"kind":"Background"}"#
        );
        let v = serde_json::to_value(BreaksError::Store(StoreError::Busy)).unwrap();
        assert_eq!(v["kind"], "Store");
        assert_eq!(v["detail"]["kind"], "Busy");
    }

    #[test]
    fn kinds_are_value_free_names() {
        assert_eq!(BreaksError::InvalidPauseLength.kind(), "InvalidPauseLength");
        assert_eq!(BreaksError::Background.kind(), "Background");
        assert_eq!(BreaksError::Store(StoreError::Busy).kind(), "Busy");
    }
}
