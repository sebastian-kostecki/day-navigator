//! The break engine: one managed `BreakEngine` shared by the "breaks" thread,
//! the commands, the tray and the window events. Every input goes through
//! `BreakEngine::dispatch`, the only place that steps the machine and runs its
//! effects.
//!
//! Locking: `dispatch` takes `effects`, then `machine`, steps, reads the status
//! and releases `machine`, runs the effects, and only then releases `effects`.
//! The machine mutex is never held while the store, a window, the tray or a
//! toast is touched, so the health round (which holds the store lock during
//! reopen and backup) can never wait on it. Callers on the main thread (tray,
//! window events) dispatch from `spawn_blocking`. A poisoned mutex is
//! recovered with `into_inner`; the release profile aborts on panic, so
//! nothing here unwraps.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Mutex, MutexGuard};
use std::time::Duration;

use chrono::{Local, NaiveDateTime, Utc};
use tauri::{AppHandle, Emitter, Manager};

use super::idle::{self, IdleSource, SystemIdle};
use super::{
    BreakKind, BreakMachine, BreakRecord, BreakStatusCore, Effect, Facts, Input, next_deadline,
    status, step,
};
use crate::events::{self, EventError, NewEvent};
use crate::runtime;
use crate::settings::{BreakSettings, load_break_settings};
use crate::store::{Store, StoreError, StoreHandle};
use crate::work_time::DayKind;
use crate::work_time::WorkTimeError;
use crate::work_time::commands::{Policy, work_time_settings};
use crate::work_time::reminders::reminder_facts;

/// Label of the static, hidden break window (declared in `tauri.conf.json`).
pub const BREAK_WINDOW: &str = "break";

/// Emitted (no payload) when the visible break state changed.
pub const CHANGED_EVENT: &str = "breaks-changed";

/// The thread re-reads the timer, the day kind, the settings and idle time at
/// least this often. It also bounds how stale idle detection can be (a tick
/// gap of `longMinutes` counts as a long idle).
const MAX_WAIT_MS: i64 = 15_000;
/// Never spin: a deadline already in the past still waits this long.
const MIN_WAIT_MS: i64 = 250;

/// What the machine plus the settings in force look like.
struct Core {
    machine: BreakMachine,
    /// The settings in force (the last valid block loaded).
    settings: BreakSettings,
    /// The last block the engine was told about; `None` before the first load.
    loaded: Option<Result<BreakSettings, ()>>,
}

/// Where the effects of a step go. The app implementation touches the window,
/// the tray, toasts, the store and the speaker; tests record them instead.
pub trait EffectSink {
    fn heads_up(&self, kind: BreakKind);
    fn show_break(&self);
    fn hide_break(&self);
    fn chime(&self);
    fn record(&self, record: BreakRecord);
    fn changed(&self);
}

pub struct BreakEngine {
    machine: Mutex<Core>,
    /// Held across a whole dispatch so two callers never interleave effects.
    effects: Mutex<()>,
    wake: Sender<()>,
    idle: Box<dyn IdleSource>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|p| p.into_inner())
}

impl BreakEngine {
    /// A fresh engine and the receiver its thread waits on. The machine starts
    /// `Off(TimerStopped)` with the default settings; the first dispatch of
    /// `Input::Settings` loads the real block.
    pub fn new(idle: Box<dyn IdleSource>) -> (Self, Receiver<()>) {
        let (wake, rx) = mpsc::channel();
        let engine = BreakEngine {
            machine: Mutex::new(Core {
                machine: BreakMachine::default(),
                settings: BreakSettings::default(),
                loaded: None,
            }),
            effects: Mutex::new(()),
            wake,
            idle,
        };
        (engine, rx)
    }

    /// Steps the machine with `input` at `now_ms` and runs the effects on
    /// `sink`. A `Settings` input equal to the last one loaded is a no-op.
    /// Returns the status right after the step.
    pub fn dispatch_with(
        &self,
        sink: &dyn EffectSink,
        input: Input,
        now_ms: i64,
    ) -> BreakStatusCore {
        let _effects = lock(&self.effects);
        let (effects, status_core) = {
            let mut core = lock(&self.machine);
            let Core {
                machine,
                settings,
                loaded,
            } = &mut *core;
            let before = *settings;
            let effects = match input {
                Input::Settings(new) if *loaded == Some(new) => Vec::new(),
                Input::Settings(new) => {
                    // `step` gets the settings in force before the change.
                    let effects = step(machine, input, now_ms, &before);
                    *loaded = Some(new);
                    if let Ok(new) = new {
                        *settings = new;
                    }
                    effects
                }
                _ => step(machine, input, now_ms, &before),
            };
            (effects, status(machine, settings, now_ms))
        };
        run_effects(sink, &effects);
        status_core
    }

    /// `dispatch_with` for the app's own sink.
    pub fn dispatch(&self, app: &AppHandle, input: Input, now_ms: i64) -> BreakStatusCore {
        self.dispatch_with(&AppSink { app }, input, now_ms)
    }

    /// The status now, without stepping the machine.
    pub fn status_core(&self, now_ms: i64) -> BreakStatusCore {
        let core = lock(&self.machine);
        status(&core.machine, &core.settings, now_ms)
    }

    /// The settings in force.
    pub fn settings(&self) -> BreakSettings {
        lock(&self.machine).settings
    }

    /// The next instant something is due, if anything is.
    pub fn next_deadline(&self) -> Option<i64> {
        let core = lock(&self.machine);
        next_deadline(&core.machine, &core.settings)
    }

    /// Idle time now; an unreadable source counts as no idle.
    pub fn idle_ms(&self) -> u64 {
        self.idle.idle_ms().unwrap_or(0)
    }

    /// Wakes the thread so it re-reads everything and recomputes its deadline.
    /// A stopped thread is ignored.
    pub fn wake(&self) {
        let _ = self.wake.send(());
    }
}

fn run_effects(sink: &dyn EffectSink, effects: &[Effect]) {
    for effect in effects {
        match *effect {
            Effect::HeadsUp(kind) => sink.heads_up(kind),
            Effect::ShowBreak => sink.show_break(),
            Effect::HideBreak => sink.hide_break(),
            Effect::Chime => sink.chime(),
            Effect::Record(record) => sink.record(record),
            Effect::Changed => sink.changed(),
        }
    }
}

/// The event a break record becomes. Payload-free.
pub fn event_of(record: BreakRecord) -> NewEvent {
    match record {
        BreakRecord::MicroDone => NewEvent::MicroBreakDone,
        BreakRecord::LongDone => NewEvent::LongBreakDone,
        BreakRecord::MicroSkipped => NewEvent::MicroBreakSkipped,
        BreakRecord::LongSkipped => NewEvent::LongBreakSkipped,
    }
}

/// Stores one break record at local time `now`.
pub fn record_break(
    store: &mut Store,
    record: BreakRecord,
    now: NaiveDateTime,
) -> Result<usize, EventError> {
    events::record(store, now.date(), now, &[event_of(record)])
}

fn break_window(app: &AppHandle) -> Option<tauri::WebviewWindow> {
    use std::sync::atomic::{AtomicBool, Ordering};
    static WARNED: AtomicBool = AtomicBool::new(false);
    let window = app.get_webview_window(BREAK_WINDOW);
    if window.is_none() && !WARNED.swap(true, Ordering::Relaxed) {
        log::warn!("breaks: the break window is missing");
    }
    window
}

/// The real effects. The break window is only shown and hidden here; it is
/// never focused, so typing carries on in the app underneath.
struct AppSink<'a> {
    app: &'a AppHandle,
}

impl EffectSink for AppSink<'_> {
    fn heads_up(&self, kind: BreakKind) {
        let title = match kind {
            BreakKind::Micro => "Mikroprzerwa za 10 s",
            BreakKind::Long => "Długa przerwa za 10 s",
        };
        log::info!("breaks: heads-up ({kind:?})");
        runtime::toast(self.app, "breaks", title, "");
    }

    fn show_break(&self) {
        let Some(window) = break_window(self.app) else {
            return;
        };
        // Never `set_focus`: the break must not steal the keyboard.
        for (what, result) in [
            ("center", window.center()),
            ("show", window.show()),
            ("always on top", window.set_always_on_top(true)),
        ] {
            if let Err(e) = result {
                log::warn!("breaks: break window {what} failed: {e}");
            }
        }
    }

    fn hide_break(&self) {
        let Some(window) = break_window(self.app) else {
            return;
        };
        if let Err(e) = window.hide() {
            log::warn!("breaks: break window hide failed: {e}");
        }
    }

    fn chime(&self) {
        idle::chime();
    }

    fn record(&self, record: BreakRecord) {
        let now = Local::now().naive_local();
        let stored = self
            .app
            .state::<StoreHandle>()
            .with_store(now.date(), |s| record_break(s, record, now));
        match stored {
            Ok(_) => events::commands::notify(self.app),
            Err(EventError::Store(StoreError::Busy)) => log::debug!("breaks: record busy"),
            Err(e) => log::warn!("breaks: record failed: {}", e.kind()),
        }
    }

    fn changed(&self) {
        if let Err(e) = self.app.emit(CHANGED_EVENT, ()) {
            log::warn!("breaks: emit failed: {e}");
        }
        runtime::refresh_tray(self.app);
    }
}

pub(crate) fn now_ms() -> i64 {
    Utc::now().timestamp_millis()
}

/// How long the thread waits: until `deadline`, between `MIN_WAIT_MS` and
/// `MAX_WAIT_MS`; `MAX_WAIT_MS` when the round fed no tick.
pub(crate) fn wait_for(deadline: Option<i64>, now_ms: i64, fed_tick: bool) -> Duration {
    // A round that fed no Tick cannot consume a past deadline: wait the maximum.
    let deadline = if fed_tick { deadline } else { None };
    let ms = deadline
        .map_or(MAX_WAIT_MS, |d| d.saturating_sub(now_ms))
        .clamp(MIN_WAIT_MS, MAX_WAIT_MS);
    Duration::from_millis(u64::try_from(ms).unwrap_or(MAX_WAIT_MS as u64))
}

/// Manages the engine and starts the `breaks` thread. `settings_path` is
/// `None` when the app config dir cannot be resolved; the defaults apply then.
/// A failed spawn is only logged.
pub fn start(app: &AppHandle, settings_path: Option<PathBuf>) {
    let (engine, rx) = BreakEngine::new(Box::<SystemIdle>::default());
    if !app.manage(engine) {
        log::error!("breaks: engine already managed");
        return;
    }
    let a = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("breaks".into())
        .spawn(move || run_loop(a, settings_path, rx))
    {
        log::error!("breaks: cannot start thread: {e}");
    }
}

/// Wakes the thread (START/STOP, entry edits, saved settings). Ignored before
/// the engine exists.
pub fn wake(app: &AppHandle) {
    if let Some(engine) = app.try_state::<BreakEngine>() {
        engine.wake();
    }
}

fn run_loop(app: AppHandle, settings_path: Option<PathBuf>, rx: Receiver<()>) {
    // The last timer and day facts read, for a round whose store read fails.
    let mut last: Option<(bool, bool)> = None;
    loop {
        let fed_tick = round(&app, &settings_path, &mut last);
        let wait = {
            let engine = app.state::<BreakEngine>();
            wait_for(engine.next_deadline(), now_ms(), fed_tick)
        };
        match rx.recv_timeout(wait) {
            Ok(()) => while rx.try_recv().is_ok() {},
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// One round: apply the `breaks` block if it changed on disk, read the facts,
/// feed one tick. Returns whether a tick was fed.
fn round(
    app: &AppHandle,
    settings_path: &Option<PathBuf>,
    last: &mut Option<(bool, bool)>,
) -> bool {
    let engine = app.state::<BreakEngine>();
    // An unresolved config dir gives the defaults, like the reminders. An
    // invalid block turns breaks off; the "Przerwy" health source reports it.
    let block = match settings_path {
        Some(path) => load_break_settings(path).map_err(|_| ()),
        None => Ok(BreakSettings::default()),
    };
    engine.dispatch(app, Input::Settings(block), now_ms());

    let Some((running, workday)) = read_facts(app, settings_path, last) else {
        return false;
    };
    let facts = Facts {
        running,
        workday,
        idle_ms: engine.idle_ms(),
    };
    engine.dispatch(app, Input::Tick(facts), now_ms());
    true
}

/// Whether the breaks run on a day of this kind: workdays and half days off.
fn breaks_workday(kind: DayKind) -> bool {
    matches!(kind, DayKind::Workday | DayKind::HalfDayOff)
}

/// `(timer running, today is a Workday or HalfDayOff)`. A failed read falls
/// back to the last good one, so an open break still ends on time; with none
/// yet, the round is skipped.
fn read_facts(
    app: &AppHandle,
    settings_path: &Option<PathBuf>,
    last: &mut Option<(bool, bool)>,
) -> Option<(bool, bool)> {
    // Read before the store lock. An invalid `workTime` block gives the default
    // calendar.
    let work_time =
        work_time_settings(settings_path.as_deref(), Policy::Lenient).unwrap_or_default();
    let now = now_ms();
    let facts = app
        .state::<StoreHandle>()
        .with_store(Local::now().date_naive(), |s| {
            reminder_facts(s, now, &Local, &work_time)
        });
    // The store lock is released here.
    match facts {
        Ok(f) => {
            let read = (f.running.is_some(), breaks_workday(f.day_kind));
            *last = Some(read);
            Some(read)
        }
        Err(e) => {
            // An unopenable store is reported by the health round.
            if matches!(e, WorkTimeError::Store(_)) {
                log::debug!("breaks: facts unavailable: {}", e.kind());
            } else {
                log::warn!("breaks: facts unavailable: {}", e.kind());
            }
            *last
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::breaks::idle::FakeIdle;
    use crate::breaks::{OffReason, Phase};
    use crate::store::schema;
    use chrono::NaiveDate;
    use std::sync::Arc;

    /// What a sink saw, in order.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Seen {
        HeadsUp(BreakKind),
        Show,
        Hide,
        Chime,
        Record(BreakRecord),
        Changed,
    }

    /// Records every effect and writes records to a real test store.
    struct TestSink {
        store: Mutex<Store>,
        seen: Mutex<Vec<Seen>>,
        now: NaiveDateTime,
    }

    impl TestSink {
        fn new(dir: &std::path::Path) -> Self {
            let day = NaiveDate::from_ymd_opt(2026, 11, 23).unwrap();
            TestSink {
                store: Mutex::new(Store::open(dir, schema::MIGRATIONS, day).unwrap()),
                seen: Mutex::new(Vec::new()),
                now: day.and_hms_opt(9, 0, 0).unwrap(),
            }
        }

        fn take(&self) -> Vec<Seen> {
            std::mem::take(&mut *lock(&self.seen))
        }

        fn today(&self) -> NaiveDate {
            self.now.date()
        }

        fn counts(&self) -> events::BreakCounts {
            lock(&self.store)
                .read::<_, StoreError>(|c| events::break_counts(c, self.today()))
                .unwrap()
        }

        fn kinds(&self) -> Vec<events::EventView> {
            let log = events::list_today(&lock(&self.store), self.today()).unwrap();
            log.events.into_iter().map(|e| e.event).collect()
        }
    }

    impl EffectSink for TestSink {
        fn heads_up(&self, kind: BreakKind) {
            lock(&self.seen).push(Seen::HeadsUp(kind));
        }
        fn show_break(&self) {
            lock(&self.seen).push(Seen::Show);
        }
        fn hide_break(&self) {
            lock(&self.seen).push(Seen::Hide);
        }
        fn chime(&self) {
            lock(&self.seen).push(Seen::Chime);
        }
        fn record(&self, record: BreakRecord) {
            record_break(&mut lock(&self.store), record, self.now).unwrap();
            lock(&self.seen).push(Seen::Record(record));
        }
        fn changed(&self) {
            lock(&self.seen).push(Seen::Changed);
        }
    }

    const NONE: [Seen; 0] = [];
    const T0: i64 = 1_000_000_000;
    const MIN: i64 = 60_000;

    fn one_minute() -> BreakSettings {
        BreakSettings {
            micro_every_minutes: 1,
            ..BreakSettings::default()
        }
    }

    fn working(idle_ms: u64) -> Input {
        Input::Tick(Facts {
            running: true,
            workday: true,
            idle_ms,
        })
    }

    struct Rig {
        _dir: tempfile::TempDir,
        engine: BreakEngine,
        sink: TestSink,
        idle: Arc<FakeIdle>,
    }

    /// Lets the engine and the test share one fake idle source.
    struct SharedIdle(Arc<FakeIdle>);

    impl IdleSource for SharedIdle {
        fn idle_ms(&self) -> Option<u64> {
            self.0.idle_ms()
        }
    }

    fn rig(settings: BreakSettings) -> Rig {
        let dir = tempfile::tempdir().unwrap();
        let idle = Arc::new(FakeIdle::new(0));
        let (engine, _rx) = BreakEngine::new(Box::new(SharedIdle(idle.clone())));
        let sink = TestSink::new(&dir.path().join("data"));
        engine.dispatch_with(&sink, Input::Settings(Ok(settings)), T0);
        sink.take();
        Rig {
            _dir: dir,
            engine,
            sink,
            idle,
        }
    }

    impl Rig {
        fn send(&self, input: Input, now: i64) -> Vec<Seen> {
            self.engine.dispatch_with(&self.sink, input, now);
            self.sink.take()
        }
    }

    #[test]
    fn a_tick_past_due_shows_the_break_and_a_skip_is_stored() {
        let r = rig(one_minute());
        assert_eq!(r.send(working(0), T0), [Seen::Changed]);
        // Heads-up 10 s before the break is due.
        assert_eq!(
            r.send(working(0), T0 + MIN - 10_000),
            [Seen::HeadsUp(BreakKind::Micro)]
        );
        assert_eq!(r.send(working(0), T0 + MIN), [Seen::Show, Seen::Changed]);
        let core = r.engine.status_core(T0 + MIN);
        assert!(matches!(core.phase, Phase::OnBreak { .. }));
        assert!(core.can_postpone);

        assert_eq!(
            r.send(Input::Skip, T0 + MIN + 5_000),
            [
                Seen::Hide,
                Seen::Record(BreakRecord::MicroSkipped),
                Seen::Changed
            ]
        );
        assert_eq!(r.sink.kinds(), [events::EventView::MicroBreakSkipped]);
        assert_eq!(
            r.sink.counts(),
            events::BreakCounts {
                done: 0,
                skipped: 1
            }
        );
    }

    #[test]
    fn completion_chimes_hides_records_then_announces() {
        let r = rig(one_minute());
        r.send(working(0), T0);
        r.send(working(0), T0 + MIN);
        // The micro break lasts 20 s.
        assert_eq!(r.send(working(0), T0 + MIN + 19_999), NONE);
        assert_eq!(
            r.send(working(0), T0 + MIN + 20_000),
            [
                Seen::Chime,
                Seen::Hide,
                Seen::Record(BreakRecord::MicroDone),
                Seen::Changed
            ]
        );
        assert_eq!(r.sink.kinds(), [events::EventView::MicroBreakDone]);
        assert_eq!(
            r.sink.counts(),
            events::BreakCounts {
                done: 1,
                skipped: 0
            }
        );
    }

    #[test]
    fn pause_during_a_break_hides_it_without_a_record() {
        let r = rig(one_minute());
        r.send(working(0), T0);
        r.send(working(0), T0 + MIN);
        let seen = r.send(
            Input::Pause {
                minutes: crate::breaks::PauseLength::M30,
            },
            T0 + MIN + 1_000,
        );
        assert_eq!(seen, [Seen::Hide, Seen::Changed]);
        assert!(r.sink.kinds().is_empty());
        let core = r.engine.status_core(T0 + MIN + 1_000);
        assert_eq!(core.paused_until_ms, Some(T0 + MIN + 1_000 + 30 * MIN));
    }

    #[test]
    fn idle_comes_from_the_source() {
        let r = rig(one_minute());
        assert_eq!(r.engine.idle_ms(), 0);
        r.idle.set(180_000);
        assert_eq!(r.engine.idle_ms(), 180_000);
    }

    #[test]
    fn an_unchanged_settings_reload_is_a_no_op_and_a_change_applies() {
        let r = rig(one_minute());
        assert_eq!(r.send(Input::Settings(Ok(one_minute())), T0 + 1), NONE);
        assert_eq!(r.engine.settings(), one_minute());

        let slower = BreakSettings {
            micro_every_minutes: 5,
            ..BreakSettings::default()
        };
        // The step gets the settings in force before the change, and the
        // engine uses the new ones from then on.
        assert_eq!(r.send(Input::Settings(Ok(slower)), T0 + 2), [Seen::Changed]);
        assert_eq!(r.engine.settings(), slower);
        assert_eq!(r.send(Input::Settings(Ok(slower)), T0 + 3), NONE);
    }

    #[test]
    fn an_invalid_block_turns_breaks_off_and_a_valid_one_brings_them_back() {
        let r = rig(one_minute());
        r.send(working(0), T0);
        r.send(working(0), T0 + MIN);
        assert_eq!(
            r.send(Input::Settings(Err(())), T0 + MIN + 1_000),
            [Seen::Hide, Seen::Changed]
        );
        assert_eq!(
            r.engine.status_core(T0 + MIN + 1_000).phase,
            Phase::Off(OffReason::InvalidSettings)
        );
        // The settings in force stay the last valid ones.
        assert_eq!(r.engine.settings(), one_minute());
        // The same invalid block again changes nothing.
        assert_eq!(r.send(Input::Settings(Err(())), T0 + MIN + 2_000), NONE);
        // Valid again: usable, and the next tick decides eligibility.
        assert_eq!(
            r.send(Input::Settings(Ok(one_minute())), T0 + MIN + 3_000),
            [Seen::Changed]
        );
        assert_eq!(
            r.engine.status_core(T0 + MIN + 3_000).phase,
            Phase::Off(OffReason::TimerStopped)
        );
    }

    #[test]
    fn the_deadline_follows_the_phase() {
        let r = rig(one_minute());
        assert_eq!(r.engine.next_deadline(), None);
        r.send(working(0), T0);
        assert_eq!(r.engine.next_deadline(), Some(T0 + MIN - 10_000));
    }

    #[test]
    fn the_wait_is_clamped_between_the_floor_and_fifteen_seconds() {
        let ms = |d, now| wait_for(d, now, true).as_millis();
        assert_eq!(ms(None, 0), 15_000);
        assert_eq!(ms(Some(1_000_000), 0), 15_000);
        assert_eq!(ms(Some(5_000), 0), 5_000);
        assert_eq!(ms(Some(100), 0), 250);
        // A deadline already past never spins.
        assert_eq!(ms(Some(0), 10_000), 250);
        assert_eq!(ms(Some(i64::MIN), i64::MAX), 250);
    }

    #[test]
    fn a_round_without_a_tick_waits_the_maximum_whatever_the_deadline() {
        assert_eq!(wait_for(Some(0), 10_000, false).as_millis(), 15_000);
        assert_eq!(wait_for(Some(5_000), 0, false).as_millis(), 15_000);
        assert_eq!(wait_for(None, 0, false).as_millis(), 15_000);
    }

    #[test]
    fn breaks_run_on_workdays_and_half_days_off_only() {
        for kind in [
            DayKind::Workday,
            DayKind::HalfDayOff,
            DayKind::Weekend,
            DayKind::Holiday,
            DayKind::DayOff,
        ] {
            let expected = matches!(kind, DayKind::Workday | DayKind::HalfDayOff);
            assert_eq!(breaks_workday(kind), expected, "{kind:?}");
        }
    }

    #[test]
    fn a_wake_reaches_the_thread_and_a_stopped_thread_is_ignored() {
        let (engine, rx) = BreakEngine::new(Box::new(FakeIdle::new(0)));
        engine.wake();
        assert!(rx.try_recv().is_ok());
        drop(rx);
        engine.wake();
    }
}
