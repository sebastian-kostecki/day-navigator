//! The break rhythm. `rules` holds the pure state machine (no `tauri`, no
//! clock); `engine` runs it on a thread and turns its effects into toasts,
//! events and records; `idle` is the only code that reads Windows idle time and
//! plays the chime; `commands` and `view` serve the UI, which shows the break in
//! its own window.

pub mod commands;
pub mod engine;
pub mod idle;
mod rules;
#[cfg(test)]
mod rules_tests;
pub mod view;

pub use engine::{BreakEngine, CHANGED_EVENT, EffectSink, start, wake};
pub use rules::{
    BreakKind, BreakMachine, BreakRecord, BreakStatusCore, Effect, Facts, HEADS_UP_MS, Input,
    OffReason, PauseLength, Phase, SHORT_IDLE_MS, kind_of, next_deadline, status, step,
};
