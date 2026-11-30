//! The break rhythm. Phase 1: the pure rules only (`rules`); the scheduler,
//! commands and window come in later phases.

mod rules;
#[cfg(test)]
mod rules_tests;

pub use rules::{
    BreakKind, BreakMachine, BreakRecord, BreakStatusCore, Effect, Facts, HEADS_UP_MS, Input,
    OffReason, PauseLength, Phase, SHORT_IDLE_MS, kind_of, next_deadline, status, step,
};
