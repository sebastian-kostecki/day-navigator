//! The break rules with invented instants and the default settings unless a
//! test says otherwise (micro every 20 min for 20 s, long every 3rd for 5 min).

use super::rules::*;
use crate::settings::BreakSettings;

const MIN: i64 = 60_000;
const SEC: i64 = 1000;
const T0: i64 = 1_000_000;
/// The scheduler never sleeps longer than 15 s between ticks, so a gap of this
/// size or longer counts as idle.
const STEP: i64 = 30 * SEC;

fn work() -> Facts {
    Facts {
        running: true,
        workday: true,
        idle_ms: 0,
    }
}

fn idle(ms: u64) -> Facts {
    Facts {
        idle_ms: ms,
        ..work()
    }
}

struct Sim {
    m: BreakMachine,
    s: BreakSettings,
    now: i64,
    last: i64,
}

impl Sim {
    /// A machine whose cycle started at `T0`.
    fn started() -> Sim {
        Sim::with(BreakSettings::default())
    }

    fn with(s: BreakSettings) -> Sim {
        let mut sim = Sim {
            m: BreakMachine::default(),
            s,
            now: T0,
            last: T0,
        };
        let fx = sim.tick(work());
        assert_eq!(fx, [Effect::Changed]);
        sim
    }

    fn at(&mut self, now: i64) -> &mut Sim {
        self.now = now;
        self
    }

    fn send(&mut self, input: Input) -> Vec<Effect> {
        step(&mut self.m, input, self.now, &self.s)
    }

    fn tick(&mut self, f: Facts) -> Vec<Effect> {
        self.last = self.now;
        self.send(Input::Tick(f))
    }

    /// Ticks at `now`, preceded by calm (not idle) ticks every `STEP` since
    /// the last one, the way the scheduler would. Their effects are included.
    fn tick_at(&mut self, now: i64, f: Facts) -> Vec<Effect> {
        let calm = Facts { idle_ms: 0, ..f };
        let mut fx = Vec::new();
        while self.last + STEP < now {
            self.now = self.last + STEP;
            fx.extend(self.tick(calm));
        }
        self.now = now;
        fx.extend(self.tick(f));
        fx
    }

    /// One tick at `now` with no calm ticks before it: a gap.
    fn tick_after_gap(&mut self, now: i64, f: Facts) -> Vec<Effect> {
        self.now = now;
        self.tick(f)
    }

    fn phase(&self) -> Phase {
        self.m.phase
    }

    /// Ticks to the instant the break is due and checks it opens.
    fn open_break(&mut self) -> Vec<Effect> {
        let due = match self.phase() {
            Phase::Waiting {
                cycle_start_ms,
                postponed_until_ms,
                ..
            } => postponed_until_ms.unwrap_or(cycle_start_ms + 20 * MIN),
            other => panic!("not waiting: {other:?}"),
        };
        let fx = self.tick_at(due, work());
        assert!(fx.contains(&Effect::ShowBreak), "{fx:?}");
        fx
    }

    fn slot(&self) -> u32 {
        match self.phase() {
            Phase::Waiting { slot, .. } => slot,
            other => panic!("not waiting: {other:?}"),
        }
    }

    fn cycle_start(&self) -> i64 {
        match self.phase() {
            Phase::Waiting { cycle_start_ms, .. } => cycle_start_ms,
            other => panic!("not waiting: {other:?}"),
        }
    }

    fn ends(&self) -> i64 {
        match self.phase() {
            Phase::OnBreak { ends_ms, .. } => ends_ms,
            other => panic!("not on break: {other:?}"),
        }
    }
}

fn on_break(kind: BreakKind) -> impl Fn(&Phase) -> bool {
    move |p| matches!(p, Phase::OnBreak { kind: k, .. } if *k == kind)
}

// ---- cycle and slots

#[test]
fn becoming_eligible_starts_a_fresh_cycle_at_slot_zero() {
    let mut sim = Sim::started();
    assert_eq!(
        sim.phase(),
        Phase::Waiting {
            cycle_start_ms: T0,
            slot: 0,
            postponed_until_ms: None,
            heads_up_sent: false
        }
    );
    // Nothing is due before the interval.
    assert_eq!(sim.tick_at(T0 + 5 * MIN, work()), []);
}

#[test]
fn default_cycle_is_micro_micro_long_then_micro() {
    let mut sim = Sim::started();
    let mut kinds = Vec::new();
    for _ in 0..4 {
        let start = sim.cycle_start();
        let due = start + 20 * MIN;
        // Not a second early.
        let early = sim.tick_at(due - SEC, work());
        assert!(!early.contains(&Effect::ShowBreak));
        sim.open_break();
        let Phase::OnBreak { kind, ends_ms, .. } = sim.phase() else {
            panic!()
        };
        let len = match kind {
            BreakKind::Micro => 20 * SEC,
            BreakKind::Long => 5 * MIN,
        };
        assert_eq!(ends_ms, due + len);
        kinds.push(kind);
        sim.tick_at(ends_ms, work());
        assert_eq!(sim.cycle_start(), ends_ms);
    }
    use BreakKind::*;
    assert_eq!(kinds, [Micro, Micro, Long, Micro]);
}

#[test]
fn the_first_micro_break_opens_at_20_minutes() {
    let mut sim = Sim::started();
    let fx = sim.tick_at(T0 + 20 * MIN, work());
    assert_eq!(fx, [Effect::ShowBreak, Effect::Changed]);
    assert!(on_break(BreakKind::Micro)(&sim.phase()));
}

// ---- heads-up

#[test]
fn heads_up_fires_once_ten_seconds_before() {
    let mut sim = Sim::started();
    let due = T0 + 20 * MIN;
    assert_eq!(sim.tick_at(due - 11 * SEC, work()), []);
    assert_eq!(
        sim.tick_at(due - 10 * SEC, work()),
        [Effect::HeadsUp(BreakKind::Micro)]
    );
    assert_eq!(sim.tick_at(due - 5 * SEC, work()), []);
    assert_eq!(sim.tick_at(due - SEC, work()), []);
    let fx = sim.tick_at(due, work());
    assert!(!fx.iter().any(|e| matches!(e, Effect::HeadsUp(_))));
    assert!(fx.contains(&Effect::ShowBreak));
}

#[test]
fn heads_up_names_a_long_break() {
    let mut sim = Sim::started();
    for _ in 0..2 {
        sim.open_break();
        let end = sim.ends();
        sim.tick_at(end, work());
    }
    let due = sim.cycle_start() + 20 * MIN;
    assert_eq!(
        sim.tick_at(due - 10 * SEC, work()),
        [Effect::HeadsUp(BreakKind::Long)]
    );
}

#[test]
fn no_heads_up_when_switched_off() {
    let mut sim = Sim::with(BreakSettings {
        heads_up: false,
        ..BreakSettings::default()
    });
    let due = T0 + 20 * MIN;
    assert_eq!(sim.tick_at(due - 10 * SEC, work()), []);
    assert_eq!(sim.tick_at(due - SEC, work()), []);
    assert!(sim.tick_at(due, work()).contains(&Effect::ShowBreak));
}

#[test]
fn a_late_tick_past_the_heads_up_just_shows_the_break() {
    let mut sim = Sim::started();
    let due = T0 + 20 * MIN;
    assert_eq!(sim.tick_at(due - 20 * SEC, work()), []);
    let fx = sim.tick_after_gap(due + 3 * SEC, work());
    assert_eq!(fx, [Effect::ShowBreak, Effect::Changed]);
}

#[test]
fn a_postponed_re_show_has_its_own_heads_up() {
    let mut sim = Sim::started();
    sim.open_break();
    let t = sim.now;
    sim.send(Input::Postpone);
    let due = t + 5 * MIN;
    assert_eq!(
        sim.tick_at(due - 10 * SEC, work()),
        [Effect::HeadsUp(BreakKind::Micro)]
    );
    assert!(sim.tick_at(due, work()).contains(&Effect::ShowBreak));
}

// ---- done, skip, postpone

#[test]
fn done_exactly_at_ends_ms_and_not_before() {
    let mut sim = Sim::started();
    sim.open_break();
    let end = sim.ends();
    assert_eq!(sim.tick_at(end - 1, work()), []);
    let fx = sim.tick_at(end, work());
    assert_eq!(
        fx,
        [
            Effect::Chime,
            Effect::HideBreak,
            Effect::Record(BreakRecord::MicroDone),
            Effect::Changed
        ]
    );
    assert_eq!(sim.cycle_start(), end);
    assert_eq!(sim.slot(), 1);
}

#[test]
fn a_long_break_done_records_long_and_returns_to_slot_zero() {
    let mut sim = Sim::started();
    for _ in 0..2 {
        sim.open_break();
        let end = sim.ends();
        sim.tick_at(end, work());
    }
    assert_eq!(sim.slot(), 2);
    sim.open_break();
    assert!(on_break(BreakKind::Long)(&sim.phase()));
    let end = sim.ends();
    let fx = sim.tick_at(end, work());
    assert!(fx.contains(&Effect::Record(BreakRecord::LongDone)));
    assert_eq!(sim.slot(), 0);
}

#[test]
fn skip_records_and_advances_the_slot() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.at(sim.now + 3 * SEC);
    let fx = sim.send(Input::Skip);
    assert_eq!(
        fx,
        [
            Effect::HideBreak,
            Effect::Record(BreakRecord::MicroSkipped),
            Effect::Changed
        ]
    );
    assert_eq!(sim.slot(), 1);
    assert_eq!(sim.cycle_start(), sim.now);
}

#[test]
fn skipping_a_long_break_records_long_skipped() {
    let mut sim = Sim::started();
    for _ in 0..2 {
        sim.open_break();
        sim.send(Input::Skip);
    }
    sim.open_break();
    let fx = sim.send(Input::Skip);
    assert!(fx.contains(&Effect::Record(BreakRecord::LongSkipped)));
    assert_eq!(sim.slot(), 0);
}

#[test]
fn postpone_hides_without_a_record_and_re_shows_the_same_slot() {
    let mut sim = Sim::started();
    sim.open_break();
    let t = sim.now;
    let fx = sim.send(Input::Postpone);
    assert_eq!(fx, [Effect::HideBreak, Effect::Changed]);
    assert_eq!(sim.slot(), 0);
    assert_eq!(sim.tick_at(t + 5 * MIN - 11 * SEC, work()), []);
    let fx = sim.tick_at(t + 5 * MIN, work());
    assert!(fx.contains(&Effect::ShowBreak));
    let Phase::OnBreak { can_postpone, .. } = sim.phase() else {
        panic!()
    };
    assert!(!can_postpone);
}

#[test]
fn postpone_only_once_per_slot() {
    let mut sim = Sim::started();
    sim.open_break();
    assert!(
        matches!(
            sim.phase(),
            Phase::OnBreak {
                can_postpone: true,
                ..
            }
        ),
        "first show can postpone"
    );
    sim.send(Input::Postpone);
    let due = sim.now + 5 * MIN;
    sim.tick_at(due, work());
    let before = sim.phase();
    assert_eq!(sim.send(Input::Postpone), []);
    assert_eq!(sim.phase(), before);
    // The flag resets with the next slot.
    sim.send(Input::Skip);
    sim.open_break();
    assert!(matches!(
        sim.phase(),
        Phase::OnBreak {
            can_postpone: true,
            ..
        }
    ));
}

#[test]
fn postpone_and_skip_are_ignored_outside_a_break() {
    let mut sim = Sim::started();
    let before = sim.phase();
    assert_eq!(sim.send(Input::Postpone), []);
    assert_eq!(sim.send(Input::Skip), []);
    assert_eq!(sim.phase(), before);
    sim.send(Input::Pause {
        minutes: PauseLength::M30,
    });
    let paused = sim.phase();
    assert_eq!(sim.send(Input::Postpone), []);
    assert_eq!(sim.send(Input::Skip), []);
    assert_eq!(sim.phase(), paused);
    let mut off = BreakMachine::default();
    assert_eq!(step(&mut off, Input::Skip, T0, &sim.s), []);
    assert_eq!(step(&mut off, Input::Postpone, T0, &sim.s), []);
}

#[test]
fn a_postponed_break_keeps_its_slot_across_the_next_cycle() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    assert_eq!(sim.slot(), 1);
    sim.open_break();
    sim.send(Input::Postpone);
    assert_eq!(sim.slot(), 1);
}

// ---- eligibility

#[test]
fn stop_during_a_break_closes_it_with_no_record() {
    let mut sim = Sim::started();
    sim.open_break();
    let stopped = Facts {
        running: false,
        ..work()
    };
    let fx = sim.tick_at(sim.now + 2 * SEC, stopped);
    assert_eq!(fx, [Effect::HideBreak, Effect::Changed]);
    assert_eq!(sim.phase(), Phase::Off(OffReason::TimerStopped));
}

#[test]
fn losing_eligibility_drops_the_cycle_in_every_phase() {
    let stopped = Facts {
        running: false,
        ..work()
    };
    // Waiting
    let mut sim = Sim::started();
    sim.tick_at(T0 + MIN, stopped);
    assert_eq!(sim.phase(), Phase::Off(OffReason::TimerStopped));
    // Restart: a fresh cycle at slot 0 from that instant.
    sim.tick_after_gap(T0 + 10 * MIN, work());
    assert_eq!(
        sim.phase(),
        Phase::Waiting {
            cycle_start_ms: T0 + 10 * MIN,
            slot: 0,
            postponed_until_ms: None,
            heads_up_sent: false
        }
    );
    // A slot carried before STOP does not survive.
    sim.open_break();
    sim.send(Input::Skip);
    assert_eq!(sim.slot(), 1);
    sim.tick_at(sim.now + MIN, stopped);
    sim.tick_at(sim.now + MIN, work());
    assert_eq!(sim.slot(), 0);
}

#[test]
fn weekend_day_off_and_holiday_are_never_eligible() {
    // Each of these arrives as `workday: false`.
    let mut sim = Sim::started();
    let off_day = Facts {
        workday: false,
        ..work()
    };
    sim.tick_at(T0 + 20 * MIN, off_day);
    assert_eq!(sim.phase(), Phase::Off(OffReason::NotWorkday));
    for i in 1..10 {
        let fx = sim.tick_at(T0 + 20 * MIN + i * 30 * MIN, off_day);
        assert_eq!(fx, []);
    }
    let mut fresh = BreakMachine::default();
    let fx = step(
        &mut fresh,
        Input::Tick(off_day),
        T0,
        &BreakSettings::default(),
    );
    assert_eq!(fx, [Effect::Changed]);
    assert_eq!(fresh.phase, Phase::Off(OffReason::NotWorkday));
    // A half day off is a workday fact: breaks run.
    let mut half = BreakMachine::default();
    step(
        &mut half,
        Input::Tick(work()),
        T0,
        &BreakSettings::default(),
    );
    assert!(matches!(half.phase, Phase::Waiting { .. }));
}

#[test]
fn the_day_kind_changing_to_a_day_off_closes_an_open_break() {
    let mut sim = Sim::started();
    sim.open_break();
    let off_day = Facts {
        workday: false,
        ..work()
    };
    let fx = sim.tick_at(sim.now + SEC, off_day);
    assert_eq!(fx, [Effect::HideBreak, Effect::Changed]);
    assert_eq!(sim.phase(), Phase::Off(OffReason::NotWorkday));
}

#[test]
fn off_reason_follows_the_facts_with_a_changed_effect() {
    let mut m = BreakMachine::default();
    let s = BreakSettings::default();
    let off_day = Facts {
        workday: false,
        ..work()
    };
    assert_eq!(
        step(&mut m, Input::Tick(off_day), T0, &s),
        [Effect::Changed]
    );
    assert_eq!(step(&mut m, Input::Tick(off_day), T0 + SEC, &s), []);
    let stopped = Facts {
        running: false,
        ..off_day
    };
    assert_eq!(
        step(&mut m, Input::Tick(stopped), T0 + 2 * SEC, &s),
        [Effect::Changed]
    );
    assert_eq!(m.phase, Phase::Off(OffReason::TimerStopped));
}

// ---- pause

#[test]
fn every_pause_length_pauses_to_a_fixed_instant() {
    for (len, minutes) in [
        (PauseLength::M30, 30),
        (PauseLength::H1, 60),
        (PauseLength::H2, 120),
    ] {
        let mut sim = Sim::started();
        sim.at(T0 + MIN);
        let fx = sim.send(Input::Pause { minutes: len });
        assert_eq!(fx, [Effect::Changed]);
        assert_eq!(
            sim.phase(),
            Phase::Paused {
                until_ms: T0 + MIN + minutes * MIN
            }
        );
    }
    assert_eq!(PauseLength::from_minutes(30), Some(PauseLength::M30));
    assert_eq!(PauseLength::from_minutes(60), Some(PauseLength::H1));
    assert_eq!(PauseLength::from_minutes(120), Some(PauseLength::H2));
    for bad in [0, 1, 29, 45, 90, 121, u32::MAX] {
        assert_eq!(PauseLength::from_minutes(bad), None);
    }
}

#[test]
fn pause_closes_an_open_break_without_a_record() {
    let mut sim = Sim::started();
    sim.open_break();
    let fx = sim.send(Input::Pause {
        minutes: PauseLength::M30,
    });
    assert_eq!(fx, [Effect::HideBreak, Effect::Changed]);
    assert!(matches!(sim.phase(), Phase::Paused { .. }));
}

#[test]
fn a_pause_ends_at_its_instant_with_a_fresh_cycle_at_slot_zero() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    assert_eq!(sim.slot(), 1);
    sim.send(Input::Pause {
        minutes: PauseLength::M30,
    });
    let until = T0 + 30 * MIN;
    let Phase::Paused { until_ms } = sim.phase() else {
        panic!()
    };
    let until = until_ms.max(until);
    assert_eq!(sim.tick_at(until - SEC, work()), []);
    let fx = sim.tick_at(until, work());
    assert_eq!(fx, [Effect::Changed]);
    assert_eq!(
        sim.phase(),
        Phase::Waiting {
            cycle_start_ms: until,
            slot: 0,
            postponed_until_ms: None,
            heads_up_sent: false
        }
    );
}

#[test]
fn resume_starts_a_fresh_cycle_at_slot_zero() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    sim.send(Input::Pause {
        minutes: PauseLength::H1,
    });
    sim.at(sim.now + 5 * MIN);
    let fx = sim.send(Input::Resume);
    assert_eq!(fx, [Effect::Changed]);
    assert_eq!(sim.slot(), 0);
    assert_eq!(sim.cycle_start(), sim.now);
}

#[test]
fn resume_is_ignored_unless_paused() {
    let mut sim = Sim::started();
    let before = sim.phase();
    assert_eq!(sim.send(Input::Resume), []);
    assert_eq!(sim.phase(), before);
    sim.open_break();
    let before = sim.phase();
    assert_eq!(sim.send(Input::Resume), []);
    assert_eq!(sim.phase(), before);
}

#[test]
fn a_pause_survives_stop_and_a_non_workday() {
    let mut sim = Sim::started();
    sim.send(Input::Pause {
        minutes: PauseLength::H2,
    });
    let paused = sim.phase();
    let stopped = Facts {
        running: false,
        ..work()
    };
    let off_day = Facts {
        workday: false,
        ..work()
    };
    assert_eq!(sim.tick_at(T0 + MIN, stopped), []);
    assert_eq!(sim.phase(), paused);
    assert_eq!(sim.tick_at(T0 + 2 * MIN, off_day), []);
    assert_eq!(sim.phase(), paused);
    assert_eq!(sim.tick_at(T0 + 3 * MIN, work()), []);
    assert_eq!(sim.phase(), paused);
}

#[test]
fn a_pause_ending_while_not_eligible_goes_off() {
    let stopped = Facts {
        running: false,
        ..work()
    };
    let off_day = Facts {
        workday: false,
        ..work()
    };
    for (f, reason) in [
        (stopped, OffReason::TimerStopped),
        (off_day, OffReason::NotWorkday),
    ] {
        // By its instant.
        let mut sim = Sim::started();
        sim.send(Input::Pause {
            minutes: PauseLength::M30,
        });
        let fx = sim.tick_at(T0 + 30 * MIN, f);
        assert_eq!(fx, [Effect::Changed]);
        assert_eq!(sim.phase(), Phase::Off(reason));
        // By Resume, from the last facts seen.
        let mut sim = Sim::started();
        sim.send(Input::Pause {
            minutes: PauseLength::M30,
        });
        sim.tick_at(T0 + MIN, f);
        let fx = sim.at(T0 + 2 * MIN).send(Input::Resume);
        assert_eq!(fx, [Effect::Changed]);
        assert_eq!(sim.phase(), Phase::Off(reason));
    }
}

#[test]
fn pause_is_refused_when_disabled_or_invalid_and_accepted_elsewhere() {
    let s = BreakSettings::default();
    for reason in [OffReason::Disabled, OffReason::InvalidSettings] {
        let mut m = BreakMachine::default();
        m.phase = Phase::Off(reason);
        let fx = step(
            &mut m,
            Input::Pause {
                minutes: PauseLength::M30,
            },
            T0,
            &s,
        );
        assert_eq!(fx, []);
        assert_eq!(m.phase, Phase::Off(reason));
    }
    for reason in [OffReason::TimerStopped, OffReason::NotWorkday] {
        let mut m = BreakMachine::default();
        m.phase = Phase::Off(reason);
        step(
            &mut m,
            Input::Pause {
                minutes: PauseLength::M30,
            },
            T0,
            &s,
        );
        assert!(matches!(m.phase, Phase::Paused { .. }));
    }
}

#[test]
fn a_settings_reload_to_disabled_or_invalid_ends_a_pause() {
    for new in [
        Ok(BreakSettings {
            enabled: false,
            ..BreakSettings::default()
        }),
        Err(()),
    ] {
        let mut sim = Sim::started();
        sim.send(Input::Pause {
            minutes: PauseLength::M30,
        });
        let fx = sim.send(Input::Settings(new));
        assert_eq!(fx, [Effect::Changed]);
        let want = if new.is_ok() {
            OffReason::Disabled
        } else {
            OffReason::InvalidSettings
        };
        assert_eq!(sim.phase(), Phase::Off(want));
    }
}

// ---- idle

#[test]
fn idle_boundary_one_fifty_nine_versus_two_minutes() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    assert_eq!(sim.slot(), 1);
    let start = sim.cycle_start();
    // 1:59 is not idle: nothing moves.
    let t = start + 5 * MIN;
    assert_eq!(sim.tick_at(t, idle(119_999)), []);
    assert_eq!(sim.cycle_start(), start);
    // 2:00 restarts the countdown, keeping the slot.
    let t2 = t + 15 * SEC;
    assert_eq!(sim.tick_at(t2, idle(120_000)), [Effect::Changed]);
    assert_eq!(sim.cycle_start(), t2);
    assert_eq!(sim.slot(), 1);
}

#[test]
fn idle_boundary_long_minutes_minus_a_second_versus_long_minutes() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    let t = sim.now + MIN;
    sim.tick_at(t, idle(5 * 60_000 - 1000));
    assert_eq!(sim.slot(), 1, "just under longMinutes keeps the slot");
    sim.tick_at(t + 15 * SEC, idle(5 * 60_000));
    assert_eq!(sim.slot(), 0, "longMinutes resets to slot 0");
}

#[test]
fn idle_is_ignored_during_a_break() {
    let mut sim = Sim::started();
    sim.open_break();
    let before = sim.phase();
    let t = sim.now + 5 * SEC;
    assert_eq!(sim.tick_at(t, idle(30 * 60_000)), []);
    assert_eq!(sim.phase(), before);
    // The break still completes on time.
    let end = sim.ends();
    let fx = sim.tick_at(end, idle(30 * 60_000));
    assert!(fx.contains(&Effect::Record(BreakRecord::MicroDone)));
}

#[test]
fn idle_clears_a_pending_postponement_but_keeps_the_flag() {
    let mut sim = Sim::started();
    sim.open_break();
    let t = sim.now;
    sim.send(Input::Postpone);
    // Away for 2 min: the postponed instant is gone.
    let away = t + 2 * MIN;
    sim.tick_at(away, idle(2 * MIN as u64));
    assert!(matches!(
        sim.phase(),
        Phase::Waiting {
            postponed_until_ms: None,
            ..
        }
    ));
    // Not due at the old postponed instant, not even after returning.
    let fx = sim.tick_at(t + 5 * MIN, work());
    assert!(!fx.contains(&Effect::ShowBreak), "{fx:?}");
    // Due a full interval after the idle ended; the postponed flag stuck.
    let fx = sim.tick_at(away + 20 * MIN, work());
    assert!(fx.contains(&Effect::ShowBreak));
    assert!(matches!(
        sim.phase(),
        Phase::OnBreak {
            can_postpone: false,
            ..
        }
    ));
}

#[test]
fn long_idle_resets_the_postponed_flag_too() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Postpone);
    sim.tick_at(sim.now + MIN, idle(5 * 60_000));
    assert_eq!(sim.slot(), 0);
    sim.tick_at(sim.now + 15 * SEC, work());
    sim.open_break();
    assert!(matches!(
        sim.phase(),
        Phase::OnBreak {
            can_postpone: true,
            ..
        }
    ));
}

#[test]
fn changed_fires_entering_and_leaving_idle_not_on_every_idle_tick() {
    let mut sim = Sim::started();
    let mut t = T0 + 3 * MIN;
    assert_eq!(sim.tick_at(t, idle(2 * MIN as u64)), [Effect::Changed]);
    for i in 1..=6 {
        t += 15 * SEC;
        let fx = sim.tick_at(t, idle(2 * MIN as u64 + 15_000 * i));
        assert_eq!(fx, [], "tick {i}");
        // The countdown keeps restarting while the idle holds.
        assert_eq!(sim.cycle_start(), t);
    }
    t += 15 * SEC;
    assert_eq!(sim.tick_at(t, work()), [Effect::Changed]);
    t += 15 * SEC;
    assert_eq!(sim.tick_at(t, work()), []);
}

#[test]
fn natural_breaks_leave_no_record() {
    let mut sim = Sim::started();
    let mut all = Vec::new();
    all.extend(sim.tick_at(T0 + 10 * MIN, idle(6 * 60_000)));
    all.extend(sim.tick_at(T0 + 10 * MIN + 15 * SEC, work()));
    assert!(!all.iter().any(|e| matches!(e, Effect::Record(_))));
}

#[test]
fn no_break_opens_while_idle() {
    let mut sim = Sim::started();
    sim.tick_at(T0 + 19 * MIN, work());
    let mut t = T0 + 19 * MIN;
    while t < T0 + 25 * MIN {
        t += 15 * SEC;
        let fx = sim.tick_at(t, idle(3 * MIN as u64));
        assert!(!fx.contains(&Effect::ShowBreak), "{fx:?}");
    }
    assert_eq!(sim.cycle_start(), t);
}

// ---- sleep gap

#[test]
fn a_tick_gap_of_long_minutes_counts_as_long_idle() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    assert_eq!(sim.slot(), 1);
    let last = sim.now;
    sim.tick_at(last + SEC, work());
    // The laptop slept 30 min: no break right on wake, slot back to 0.
    let wake = last + SEC + 30 * MIN;
    let fx = sim.tick_after_gap(wake, work());
    assert!(!fx.contains(&Effect::ShowBreak), "{fx:?}");
    assert_eq!(sim.slot(), 0);
    assert_eq!(sim.cycle_start(), wake);
}

#[test]
fn a_tick_gap_under_long_minutes_is_not_idle() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    let last = sim.now;
    sim.tick_at(last + SEC, work());
    sim.tick_after_gap(last + SEC + 5 * MIN - SEC, work());
    assert_eq!(sim.slot(), 1);
    assert_eq!(sim.cycle_start(), last);
}

// ---- settings

#[test]
fn disabling_via_a_settings_reload_closes_the_window() {
    let mut sim = Sim::started();
    sim.open_break();
    let off = BreakSettings {
        enabled: false,
        ..BreakSettings::default()
    };
    let fx = sim.send(Input::Settings(Ok(off)));
    assert_eq!(fx, [Effect::HideBreak, Effect::Changed]);
    assert_eq!(sim.phase(), Phase::Off(OffReason::Disabled));
    // Ticks do not bring it back, only a reload does.
    sim.s = off;
    assert_eq!(sim.tick_at(sim.now + MIN, work()), []);
    sim.s = BreakSettings::default();
    assert_eq!(sim.tick_at(sim.now + MIN, work()), []);
    assert_eq!(sim.phase(), Phase::Off(OffReason::Disabled));
    let fx = sim.send(Input::Settings(Ok(BreakSettings::default())));
    assert_eq!(fx, [Effect::Changed]);
    sim.tick_at(sim.now + MIN, work());
    assert!(matches!(sim.phase(), Phase::Waiting { .. }));
}

#[test]
fn an_invalid_block_gives_off_invalid_settings_and_closes_a_break() {
    let mut sim = Sim::started();
    sim.open_break();
    let fx = sim.send(Input::Settings(Err(())));
    assert_eq!(fx, [Effect::HideBreak, Effect::Changed]);
    assert_eq!(sim.phase(), Phase::Off(OffReason::InvalidSettings));
    assert_eq!(sim.tick_at(sim.now + 25 * MIN, work()), []);
    assert_eq!(sim.phase(), Phase::Off(OffReason::InvalidSettings));
    // Repeating the same reload is silent.
    assert_eq!(sim.send(Input::Settings(Err(()))), []);
}

#[test]
fn an_unchanged_reload_is_silent() {
    let mut sim = Sim::started();
    let before = sim.phase();
    let same = sim.s;
    assert_eq!(sim.send(Input::Settings(Ok(same))), []);
    assert_eq!(sim.phase(), before);
}

#[test]
fn a_new_interval_applies_from_the_current_cycle_start() {
    let mut sim = Sim::started();
    let fast = BreakSettings {
        micro_every_minutes: 2,
        ..BreakSettings::default()
    };
    sim.at(T0 + MIN);
    assert_eq!(sim.send(Input::Settings(Ok(fast))), [Effect::Changed]);
    sim.s = fast;
    assert_eq!(sim.cycle_start(), T0);
    // Due 2 min after the original cycle start, not after the reload.
    assert_eq!(next_deadline(&sim.m, &sim.s), Some(T0 + 2 * MIN - 10 * SEC));
    assert!(
        sim.tick_at(T0 + 2 * MIN, work())
            .contains(&Effect::ShowBreak)
    );
    // And back to a longer one.
    let mut sim = Sim::started();
    let slow = BreakSettings {
        micro_every_minutes: 40,
        ..BreakSettings::default()
    };
    sim.send(Input::Settings(Ok(slow)));
    sim.s = slow;
    assert_eq!(sim.tick_at(T0 + 20 * MIN, work()), []);
    assert!(
        sim.tick_at(T0 + 40 * MIN, work())
            .contains(&Effect::ShowBreak)
    );
}

#[test]
fn a_reload_that_lengthens_the_interval_gives_the_heads_up_again() {
    let mut sim = Sim::started();
    let due = T0 + 20 * MIN;
    assert_eq!(
        sim.tick_at(due - 10 * SEC, work()),
        [Effect::HeadsUp(BreakKind::Micro)]
    );
    let slow = BreakSettings {
        micro_every_minutes: 40,
        ..BreakSettings::default()
    };
    sim.send(Input::Settings(Ok(slow)));
    sim.s = slow;
    assert_eq!(sim.tick_at(due, work()), []);
    assert_eq!(
        sim.tick_at(T0 + 40 * MIN - 10 * SEC, work()),
        [Effect::HeadsUp(BreakKind::Micro)]
    );
}

#[test]
fn custom_break_lengths_and_cadence_are_used() {
    let s = BreakSettings {
        micro_every_minutes: 1,
        micro_seconds: 30,
        long_every: 2,
        long_minutes: 2,
        postpone_minutes: 1,
        ..BreakSettings::default()
    };
    let mut sim = Sim::with(s);
    sim.tick_at(T0 + MIN, work());
    assert_eq!(sim.ends(), T0 + MIN + 30 * SEC);
    sim.send(Input::Skip);
    let due = sim.cycle_start() + MIN;
    sim.tick_at(due, work());
    assert!(on_break(BreakKind::Long)(&sim.phase()));
    assert_eq!(sim.ends(), due + 2 * MIN);
}

// ---- deadlines and status

#[test]
fn next_deadline_is_the_earliest_relevant_instant() {
    let mut sim = Sim::started();
    assert_eq!(
        next_deadline(&sim.m, &sim.s),
        Some(T0 + 20 * MIN - 10 * SEC)
    );
    sim.tick_at(T0 + 20 * MIN - 10 * SEC, work());
    assert_eq!(next_deadline(&sim.m, &sim.s), Some(T0 + 20 * MIN));
    sim.open_break();
    assert_eq!(next_deadline(&sim.m, &sim.s), Some(sim.ends()));
    sim.send(Input::Pause {
        minutes: PauseLength::M30,
    });
    let Phase::Paused { until_ms } = sim.phase() else {
        panic!()
    };
    assert_eq!(next_deadline(&sim.m, &sim.s), Some(until_ms));
    let off = BreakMachine::default();
    assert_eq!(next_deadline(&off, &sim.s), None);
    // No heads-up: the deadline is the due instant.
    let quiet = BreakSettings {
        heads_up: false,
        ..BreakSettings::default()
    };
    let sim = Sim::with(quiet);
    assert_eq!(next_deadline(&sim.m, &sim.s), Some(T0 + 20 * MIN));
}

#[test]
fn status_reports_each_phase() {
    let mut sim = Sim::started();
    let st = status(&sim.m, &sim.s, T0 + 5 * MIN);
    assert_eq!(st.next_kind, Some(BreakKind::Micro));
    assert_eq!(st.next_at_ms, Some(T0 + 20 * MIN));
    assert!(!st.can_postpone);
    // Never in the past.
    let late = status(&sim.m, &sim.s, T0 + 30 * MIN);
    assert_eq!(late.next_at_ms, Some(T0 + 30 * MIN));

    sim.open_break();
    let st = status(&sim.m, &sim.s, sim.now);
    assert_eq!(st.ends_at_ms, Some(sim.ends()));
    assert!(st.can_postpone);
    assert_eq!(st.next_at_ms, None);

    sim.send(Input::Postpone);
    let st = status(&sim.m, &sim.s, sim.now);
    assert_eq!(st.next_at_ms, Some(sim.now + 5 * MIN));

    sim.send(Input::Pause {
        minutes: PauseLength::H1,
    });
    let st = status(&sim.m, &sim.s, sim.now);
    assert_eq!(st.paused_until_ms, Some(sim.now + 60 * MIN));
    assert_eq!(st.next_kind, None);

    let off = status(&BreakMachine::default(), &sim.s, T0);
    assert_eq!(off.phase, Phase::Off(OffReason::TimerStopped));
    assert_eq!(off.next_at_ms, None);
}

#[test]
fn status_names_the_long_break_ahead() {
    let mut sim = Sim::started();
    sim.open_break();
    sim.send(Input::Skip);
    sim.open_break();
    sim.send(Input::Skip);
    let st = status(&sim.m, &sim.s, sim.now);
    assert_eq!(st.next_kind, Some(BreakKind::Long));
}

#[test]
fn done_effect_order_is_chime_hide_record_changed() {
    let mut sim = Sim::started();
    sim.open_break();
    let end = sim.ends();
    let fx = sim.tick_at(end, work());
    let pos = |e: Effect| fx.iter().position(|x| *x == e).unwrap();
    assert!(pos(Effect::Chime) < pos(Effect::HideBreak));
    assert!(pos(Effect::HideBreak) < pos(Effect::Record(BreakRecord::MicroDone)));
    assert!(pos(Effect::Record(BreakRecord::MicroDone)) < pos(Effect::Changed));
}

#[test]
fn a_degenerate_long_every_never_divides_by_zero() {
    let s = BreakSettings {
        long_every: 0,
        ..BreakSettings::default()
    };
    assert_eq!(kind_of(0, &s), BreakKind::Long);
    assert_eq!(kind_of(7, &s), BreakKind::Long);
}
