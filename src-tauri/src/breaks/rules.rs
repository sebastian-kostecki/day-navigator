//! The break rules as one transition function over an in-memory machine. No
//! `tauri` import and no clock: every input carries `now_ms`, and the caller
//! (scheduler, commands, tray) runs the returned effects after releasing its
//! lock.
//!
//! Settings: `step` takes the settings in force. For `Input::Settings(Ok(new))`
//! that argument is the settings in force *before* the change and `new` the
//! ones to apply (the caller uses `new` from then on).

use crate::settings::BreakSettings;

/// The heads-up toast leads the break window by this long (fixed).
pub const HEADS_UP_MS: i64 = 10_000;
/// Idle at least this long restarts the countdown (fixed).
pub const SHORT_IDLE_MS: u64 = 120_000;

const MINUTE_MS: i64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakKind {
    Micro,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OffReason {
    Disabled,
    InvalidSettings,
    TimerStopped,
    NotWorkday,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Off(OffReason),
    Waiting {
        cycle_start_ms: i64,
        slot: u32,
        postponed_until_ms: Option<i64>,
        heads_up_sent: bool,
    },
    OnBreak {
        kind: BreakKind,
        started_ms: i64,
        ends_ms: i64,
        can_postpone: bool,
    },
    Paused {
        until_ms: i64,
    },
}

/// What the scheduler read this round. `workday` is true for Workday and
/// HalfDayOff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    pub running: bool,
    pub workday: bool,
    pub idle_ms: u64,
}

/// The only accepted pause lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PauseLength {
    M30,
    H1,
    H2,
}

impl PauseLength {
    pub fn minutes(self) -> i64 {
        match self {
            PauseLength::M30 => 30,
            PauseLength::H1 => 60,
            PauseLength::H2 => 120,
        }
    }

    /// `30`, `60` or `120`; anything else is `None`.
    pub fn from_minutes(minutes: u32) -> Option<Self> {
        match minutes {
            30 => Some(PauseLength::M30),
            60 => Some(PauseLength::H1),
            120 => Some(PauseLength::H2),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    Tick(Facts),
    Postpone,
    Skip,
    Pause {
        minutes: PauseLength,
    },
    Resume,
    /// A settings reload: the new block, or `Err(())` when it is invalid.
    Settings(Result<BreakSettings, ()>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreakRecord {
    MicroDone,
    LongDone,
    MicroSkipped,
    LongSkipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Effect {
    HeadsUp(BreakKind),
    ShowBreak,
    HideBreak,
    Chime,
    Record(BreakRecord),
    /// The visible state changed: refresh the UI and the tray.
    Changed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakMachine {
    pub phase: Phase,
    /// The slot of the open break, carried across it.
    slot: u32,
    /// The current slot has been postponed once.
    postponed_in_slot: bool,
    last_tick_ms: Option<i64>,
    last_facts: Option<Facts>,
    /// The idle condition currently holds (for the `Changed` edges).
    idle_active: bool,
}

impl Default for BreakMachine {
    fn default() -> Self {
        BreakMachine {
            phase: Phase::Off(OffReason::TimerStopped),
            slot: 0,
            postponed_in_slot: false,
            last_tick_ms: None,
            last_facts: None,
            idle_active: false,
        }
    }
}

/// What the command and the tray show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BreakStatusCore {
    pub phase: Phase,
    /// The kind of the next break while `Waiting`.
    pub next_kind: Option<BreakKind>,
    /// When the next break window appears (never before `now`), while `Waiting`.
    pub next_at_ms: Option<i64>,
    /// When the open break ends, while `OnBreak`.
    pub ends_at_ms: Option<i64>,
    pub can_postpone: bool,
    pub paused_until_ms: Option<i64>,
}

/// Slot `longEvery - 1` is long, every other slot micro.
pub fn kind_of(slot: u32, s: &BreakSettings) -> BreakKind {
    let n = s.long_every.max(1);
    if slot % n == n - 1 {
        BreakKind::Long
    } else {
        BreakKind::Micro
    }
}

fn next_slot(slot: u32, kind: BreakKind, s: &BreakSettings) -> u32 {
    match kind {
        BreakKind::Long => 0,
        BreakKind::Micro => (slot + 1) % s.long_every.max(1),
    }
}

fn break_ms(kind: BreakKind, s: &BreakSettings) -> i64 {
    match kind {
        BreakKind::Micro => i64::from(s.micro_seconds) * 1000,
        BreakKind::Long => i64::from(s.long_minutes) * MINUTE_MS,
    }
}

fn due_ms(cycle_start_ms: i64, postponed_until_ms: Option<i64>, s: &BreakSettings) -> i64 {
    postponed_until_ms.unwrap_or_else(|| {
        cycle_start_ms.saturating_add(i64::from(s.micro_every_minutes) * MINUTE_MS)
    })
}

fn off_reason(f: Facts) -> OffReason {
    if f.running {
        OffReason::NotWorkday
    } else {
        OffReason::TimerStopped
    }
}

fn eligible(f: Facts) -> bool {
    f.running && f.workday
}

/// The one transition function.
pub fn step(m: &mut BreakMachine, input: Input, now_ms: i64, s: &BreakSettings) -> Vec<Effect> {
    let mut out = Vec::new();
    match input {
        Input::Tick(f) => tick(m, f, now_ms, s, &mut out),
        Input::Postpone => postpone(m, now_ms, s, &mut out),
        Input::Skip => skip(m, now_ms, s, &mut out),
        Input::Pause { minutes } => pause(m, minutes, now_ms, &mut out),
        Input::Resume => resume(m, now_ms, &mut out),
        Input::Settings(new) => settings(m, new, s, &mut out),
    }
    out
}

/// The earliest of heads-up, due, break end and pause end.
pub fn next_deadline(m: &BreakMachine, s: &BreakSettings) -> Option<i64> {
    match m.phase {
        Phase::Off(_) => None,
        Phase::Paused { until_ms } => Some(until_ms),
        Phase::OnBreak { ends_ms, .. } => Some(ends_ms),
        Phase::Waiting {
            cycle_start_ms,
            postponed_until_ms,
            heads_up_sent,
            ..
        } => {
            let due = due_ms(cycle_start_ms, postponed_until_ms, s);
            if s.heads_up && !heads_up_sent {
                Some(due - HEADS_UP_MS)
            } else {
                Some(due)
            }
        }
    }
}

pub fn status(m: &BreakMachine, s: &BreakSettings, now_ms: i64) -> BreakStatusCore {
    let mut core = BreakStatusCore {
        phase: m.phase,
        next_kind: None,
        next_at_ms: None,
        ends_at_ms: None,
        can_postpone: false,
        paused_until_ms: None,
    };
    match m.phase {
        Phase::Off(_) => {}
        Phase::Waiting {
            cycle_start_ms,
            slot,
            postponed_until_ms,
            ..
        } => {
            core.next_kind = Some(kind_of(slot, s));
            core.next_at_ms = Some(due_ms(cycle_start_ms, postponed_until_ms, s).max(now_ms));
        }
        Phase::OnBreak {
            ends_ms,
            can_postpone,
            ..
        } => {
            core.ends_at_ms = Some(ends_ms);
            core.can_postpone = can_postpone;
        }
        Phase::Paused { until_ms } => core.paused_until_ms = Some(until_ms),
    }
    core
}

/// Back to `Off(reason)`: an open break closes with no record, the cycle is
/// dropped.
fn go_off(m: &mut BreakMachine, reason: OffReason, out: &mut Vec<Effect>) {
    if matches!(m.phase, Phase::OnBreak { .. }) {
        out.push(Effect::HideBreak);
    }
    if m.phase != Phase::Off(reason) {
        m.phase = Phase::Off(reason);
        out.push(Effect::Changed);
    }
    m.slot = 0;
    m.postponed_in_slot = false;
    m.idle_active = false;
}

/// A fresh cycle at `now_ms`, slot 0.
fn start_cycle(m: &mut BreakMachine, now_ms: i64, out: &mut Vec<Effect>) {
    m.phase = Phase::Waiting {
        cycle_start_ms: now_ms,
        slot: 0,
        postponed_until_ms: None,
        heads_up_sent: false,
    };
    m.slot = 0;
    m.postponed_in_slot = false;
    m.idle_active = false;
    out.push(Effect::Changed);
}

fn tick(m: &mut BreakMachine, f: Facts, now_ms: i64, s: &BreakSettings, out: &mut Vec<Effect>) {
    let gap_ms = m
        .last_tick_ms
        .map_or(0, |t| now_ms.saturating_sub(t).max(0));
    m.last_tick_ms = Some(now_ms);
    m.last_facts = Some(f);
    // Only a settings reload leaves these two.
    if matches!(
        m.phase,
        Phase::Off(OffReason::Disabled | OffReason::InvalidSettings)
    ) {
        return;
    }
    if !s.enabled {
        go_off(m, OffReason::Disabled, out);
        return;
    }
    match m.phase {
        Phase::Off(_) => {
            if eligible(f) {
                start_cycle(m, now_ms, out);
            } else {
                go_off(m, off_reason(f), out);
            }
        }
        Phase::Paused { until_ms } => {
            if now_ms >= until_ms {
                end_pause(m, f, now_ms, out);
            }
        }
        Phase::OnBreak { kind, ends_ms, .. } => {
            if !eligible(f) {
                go_off(m, off_reason(f), out);
            } else if now_ms >= ends_ms {
                let record = match kind {
                    BreakKind::Micro => BreakRecord::MicroDone,
                    BreakKind::Long => BreakRecord::LongDone,
                };
                out.push(Effect::Chime);
                finish_break(m, kind, now_ms, s, record, out);
            }
        }
        Phase::Waiting {
            cycle_start_ms,
            slot,
            postponed_until_ms,
            heads_up_sent,
        } => {
            if !eligible(f) {
                go_off(m, off_reason(f), out);
                return;
            }
            let long_ms = u64::from(s.long_minutes) * 60_000;
            // A gap between ticks (sleep, hibernate) counts only as a long
            // idle; a shorter one is just a late tick.
            let gap = u64::try_from(gap_ms).unwrap_or(0);
            let idle_ms = if gap >= long_ms {
                f.idle_ms.max(gap)
            } else {
                f.idle_ms
            };
            let long_idle = idle_ms >= long_ms;
            if long_idle || idle_ms >= SHORT_IDLE_MS {
                // A natural break: the countdown restarts while it lasts.
                let slot = if long_idle { 0 } else { slot };
                if long_idle {
                    m.postponed_in_slot = false;
                }
                m.phase = Phase::Waiting {
                    cycle_start_ms: now_ms,
                    slot,
                    postponed_until_ms: None,
                    heads_up_sent: false,
                };
                if !m.idle_active {
                    m.idle_active = true;
                    out.push(Effect::Changed);
                }
                return;
            }
            if m.idle_active {
                m.idle_active = false;
                out.push(Effect::Changed);
            }
            let due = due_ms(cycle_start_ms, postponed_until_ms, s);
            let kind = kind_of(slot, s);
            if now_ms >= due {
                let ends_ms = now_ms.saturating_add(break_ms(kind, s));
                m.slot = slot;
                m.phase = Phase::OnBreak {
                    kind,
                    started_ms: now_ms,
                    ends_ms,
                    can_postpone: !m.postponed_in_slot,
                };
                out.push(Effect::ShowBreak);
                out.push(Effect::Changed);
            } else if s.heads_up && !heads_up_sent && now_ms >= due - HEADS_UP_MS {
                m.phase = Phase::Waiting {
                    cycle_start_ms,
                    slot,
                    postponed_until_ms,
                    heads_up_sent: true,
                };
                out.push(Effect::HeadsUp(kind));
            }
        }
    }
}

/// Closes the open break with `record` (after any `Chime` the caller pushed)
/// and starts the next cycle at `now_ms`.
fn finish_break(
    m: &mut BreakMachine,
    kind: BreakKind,
    now_ms: i64,
    s: &BreakSettings,
    record: BreakRecord,
    out: &mut Vec<Effect>,
) {
    let slot = next_slot(m.slot, kind, s);
    m.phase = Phase::Waiting {
        cycle_start_ms: now_ms,
        slot,
        postponed_until_ms: None,
        heads_up_sent: false,
    };
    m.slot = slot;
    m.postponed_in_slot = false;
    m.idle_active = false;
    out.push(Effect::HideBreak);
    out.push(Effect::Record(record));
    out.push(Effect::Changed);
}

fn skip(m: &mut BreakMachine, now_ms: i64, s: &BreakSettings, out: &mut Vec<Effect>) {
    let Phase::OnBreak { kind, .. } = m.phase else {
        return;
    };
    let record = match kind {
        BreakKind::Micro => BreakRecord::MicroSkipped,
        BreakKind::Long => BreakRecord::LongSkipped,
    };
    finish_break(m, kind, now_ms, s, record, out);
}

fn postpone(m: &mut BreakMachine, now_ms: i64, s: &BreakSettings, out: &mut Vec<Effect>) {
    let Phase::OnBreak { can_postpone, .. } = m.phase else {
        return;
    };
    if !can_postpone {
        return;
    }
    m.phase = Phase::Waiting {
        cycle_start_ms: now_ms,
        slot: m.slot,
        postponed_until_ms: Some(now_ms.saturating_add(i64::from(s.postpone_minutes) * MINUTE_MS)),
        heads_up_sent: false,
    };
    m.postponed_in_slot = true;
    m.idle_active = false;
    out.push(Effect::HideBreak);
    out.push(Effect::Changed);
}

fn pause(m: &mut BreakMachine, length: PauseLength, now_ms: i64, out: &mut Vec<Effect>) {
    if matches!(
        m.phase,
        Phase::Off(OffReason::Disabled | OffReason::InvalidSettings)
    ) {
        return;
    }
    if matches!(m.phase, Phase::OnBreak { .. }) {
        out.push(Effect::HideBreak);
    }
    m.phase = Phase::Paused {
        until_ms: now_ms.saturating_add(length.minutes() * MINUTE_MS),
    };
    m.idle_active = false;
    out.push(Effect::Changed);
}

fn resume(m: &mut BreakMachine, now_ms: i64, out: &mut Vec<Effect>) {
    if !matches!(m.phase, Phase::Paused { .. }) {
        return;
    }
    // Resume carries no facts: the last tick's are the freshest known.
    let f = m.last_facts.unwrap_or(Facts {
        running: false,
        workday: false,
        idle_ms: 0,
    });
    end_pause(m, f, now_ms, out);
}

/// The pause is over: slot 0 from `now_ms` when eligible, else the matching
/// `Off` reason.
fn end_pause(m: &mut BreakMachine, f: Facts, now_ms: i64, out: &mut Vec<Effect>) {
    if eligible(f) {
        start_cycle(m, now_ms, out);
    } else {
        go_off(m, off_reason(f), out);
    }
}

fn settings(
    m: &mut BreakMachine,
    new: Result<BreakSettings, ()>,
    before: &BreakSettings,
    out: &mut Vec<Effect>,
) {
    match new {
        Err(()) => go_off(m, OffReason::InvalidSettings, out),
        Ok(new) if !new.enabled => go_off(m, OffReason::Disabled, out),
        Ok(new) => {
            if matches!(
                m.phase,
                Phase::Off(OffReason::Disabled | OffReason::InvalidSettings)
            ) {
                // Usable again; the next tick decides eligibility.
                m.phase = Phase::Off(OffReason::TimerStopped);
                out.push(Effect::Changed);
            } else if *before != new {
                // The interval applies from the current cycle start. A due
                // time moved later gets its heads-up again.
                if let Phase::Waiting {
                    cycle_start_ms,
                    postponed_until_ms,
                    heads_up_sent,
                    ..
                } = &mut m.phase
                    && due_ms(*cycle_start_ms, *postponed_until_ms, &new)
                        > due_ms(*cycle_start_ms, *postponed_until_ms, before)
                {
                    *heads_up_sent = false;
                }
                out.push(Effect::Changed);
            }
        }
    }
}
