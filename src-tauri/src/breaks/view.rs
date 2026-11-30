//! The status as the UI gets it: the machine's `BreakStatusCore` plus the
//! settings it needs and today's counts, in camelCase. No `tauri` import.

use serde::Serialize;

use super::{BreakKind, BreakStatusCore, OffReason, Phase};
use crate::events::BreakCounts;
use crate::settings::BreakSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum PhaseName {
    Off,
    Waiting,
    OnBreak,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum OffReasonName {
    Disabled,
    InvalidSettings,
    TimerStopped,
    NotWorkday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum KindName {
    Micro,
    Long,
}

impl From<BreakKind> for KindName {
    fn from(kind: BreakKind) -> Self {
        match kind {
            BreakKind::Micro => KindName::Micro,
            BreakKind::Long => KindName::Long,
        }
    }
}

impl From<OffReason> for OffReasonName {
    fn from(reason: OffReason) -> Self {
        match reason {
            OffReason::Disabled => OffReasonName::Disabled,
            OffReason::InvalidSettings => OffReasonName::InvalidSettings,
            OffReason::TimerStopped => OffReasonName::TimerStopped,
            OffReason::NotWorkday => OffReasonName::NotWorkday,
        }
    }
}

/// Mirrors `src/breaks/types.ts` `BreakStatus`. Absent fields are left out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BreakStatus {
    pub phase: PhaseName,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub off_reason: Option<OffReasonName>,
    /// The kind of the next break, while `waiting`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_kind: Option<KindName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub next_at_ms: Option<i64>,
    /// The kind of the open break, while `onBreak`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<KindName>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub started_at_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ends_at_ms: Option<i64>,
    pub can_postpone: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paused_until_ms: Option<i64>,
    pub postpone_minutes: u32,
    /// `null` when the store could not be read.
    pub today: Option<BreakCounts>,
}

impl BreakStatus {
    pub fn from_core(core: BreakStatusCore, s: &BreakSettings, today: Option<BreakCounts>) -> Self {
        let (phase, off_reason, kind, started_at_ms) = match core.phase {
            Phase::Off(reason) => (PhaseName::Off, Some(reason.into()), None, None),
            Phase::Waiting { .. } => (PhaseName::Waiting, None, None, None),
            Phase::OnBreak {
                kind, started_ms, ..
            } => (
                PhaseName::OnBreak,
                None,
                Some(KindName::from(kind)),
                Some(started_ms),
            ),
            Phase::Paused { .. } => (PhaseName::Paused, None, None, None),
        };
        BreakStatus {
            phase,
            off_reason,
            next_kind: core.next_kind.map(Into::into),
            next_at_ms: core.next_at_ms,
            kind,
            started_at_ms,
            ends_at_ms: core.ends_at_ms,
            can_postpone: core.can_postpone,
            paused_until_ms: core.paused_until_ms,
            postpone_minutes: s.postpone_minutes,
            today,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn core(phase: Phase) -> BreakStatusCore {
        BreakStatusCore {
            phase,
            next_kind: None,
            next_at_ms: None,
            ends_at_ms: None,
            can_postpone: false,
            paused_until_ms: None,
        }
    }

    fn view(core: BreakStatusCore) -> serde_json::Value {
        let counts = BreakCounts {
            done: 2,
            skipped: 1,
        };
        serde_json::to_value(BreakStatus::from_core(
            core,
            &BreakSettings::default(),
            Some(counts),
        ))
        .unwrap()
    }

    #[test]
    fn unreadable_counts_serialize_as_null_and_keep_the_phase_fields() {
        let mut c = core(Phase::OnBreak {
            kind: BreakKind::Micro,
            started_ms: 1_000,
            ends_ms: 21_000,
            can_postpone: true,
        });
        c.ends_at_ms = Some(21_000);
        let v = serde_json::to_value(BreakStatus::from_core(c, &BreakSettings::default(), None))
            .unwrap();
        assert!(v["today"].is_null());
        assert_eq!(v["phase"], "onBreak");
        assert_eq!(v["endsAtMs"], 21_000);
    }

    #[test]
    fn off_carries_its_reason_and_nothing_else() {
        let v = view(core(Phase::Off(OffReason::NotWorkday)));
        assert_eq!(
            v,
            json!({
                "phase": "off", "offReason": "notWorkday", "canPostpone": false,
                "postponeMinutes": 5, "today": { "done": 2, "skipped": 1 }
            })
        );
    }

    #[test]
    fn waiting_carries_the_next_break() {
        let mut c = core(Phase::Waiting {
            cycle_start_ms: 0,
            slot: 2,
            postponed_until_ms: None,
            heads_up_sent: false,
        });
        c.next_kind = Some(BreakKind::Long);
        c.next_at_ms = Some(1_200_000);
        let v = view(c);
        assert_eq!(v["phase"], "waiting");
        assert_eq!(v["nextKind"], "long");
        assert_eq!(v["nextAtMs"], 1_200_000);
        assert!(v.get("offReason").is_none() && v.get("endsAtMs").is_none());
    }

    #[test]
    fn an_open_break_carries_kind_start_and_end() {
        let mut c = core(Phase::OnBreak {
            kind: BreakKind::Micro,
            started_ms: 1_000,
            ends_ms: 21_000,
            can_postpone: true,
        });
        c.ends_at_ms = Some(21_000);
        c.can_postpone = true;
        let v = view(c);
        assert_eq!(v["phase"], "onBreak");
        assert_eq!(v["kind"], "micro");
        assert_eq!(v["startedAtMs"], 1_000);
        assert_eq!(v["endsAtMs"], 21_000);
        assert_eq!(v["canPostpone"], true);
    }

    #[test]
    fn a_pause_carries_its_end() {
        let mut c = core(Phase::Paused { until_ms: 9_000 });
        c.paused_until_ms = Some(9_000);
        let v = view(c);
        assert_eq!(v["phase"], "paused");
        assert_eq!(v["pausedUntilMs"], 9_000);
    }
}
