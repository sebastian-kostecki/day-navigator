# Break rhythm (Stretchly-style micro and long breaks) Implementation Plan

## Overview

The user wants the app to set a rhythm of breaks while they work, closer to Stretchly than to pomodoro: short micro breaks on a fixed interval and a longer break every few micro breaks. While the work timer runs on a working day, a small always-on-top "break window" appears when a break is due. It shows a countdown and a break idea and has "Odłóż" (postpone once) and "Pomiń" (skip). It closes by itself with a chime when the break ends. A timed pause ("nie teraz", 30 min / 1 h / 2 h) is available from the tray and from a header indicator. Time away from the keyboard counts as a natural break and resets the cycle. Done and skipped breaks go into today's event log, and "Czas pracy" shows today's count. The rhythm is configured in a new settings section "Przerwy".

No PRD FR covers breaks today: the PRD (`context/foundation/prd.md:234`) and the roadmap (`roadmap.md:218`) park "przerwy i pomodoro" as considered but unbuilt. This change builds the break rhythm only. The pomodoro focus block and the distraction blocker stay parked. The change id `focus-bloker` is historical; the content is the break rhythm.

## Current State Analysis

- **Reminder precedent.** A named `std::thread` "work-reminders" (`src-tauri/src/work_reminders.rs:29-49`) sleeps 60 s per round. Each round reads the `reminders` block (an invalid block skips the round), reads `workTime` leniently, builds `reminder_facts(store, now, &Local, &settings)` and asks the pure `due_reminders(&facts, &settings, now, &Local, memory)` (`src-tauri/src/work_time/reminders.rs`, "No `tauri` import and no clock") what to toast. It is started from `lib.rs:180`. Tests inject `now: i64` and a `TimeZone`; there is no fake clock trait.
- **Work timer.** Running means a `work_entries` row without an end (`work_time/mod.rs:51-70`). START and STOP have single paths, `start_timer` / `stop_timer` (`work_time/commands.rs` ~138-160), and both end in `notify(app)` (`commands.rs` ~109). `notify` emits `work-time-changed` with no payload and wakes the tray. The tray's START/STOP goes through the same functions (`runtime.rs:204-229`). The day kind (Workday, Weekend, DayOff, HalfDayOff, holiday) comes from `report::day_kind` (`work_time/report.rs` ~117-134).
- **Toasts.** The only send site is `runtime::toast(app, area, title, body)` (`runtime.rs` ~373-380). It sends a plain title and body; there are no action buttons or click handlers anywhere. Postpone and skip therefore need a window. `notices` gates exactly three toasts (`settings/notices.rs`); `Reminder` toasts are deliberately ungated. `health::notices_allowed()` (`health/mod.rs:401-406`) is a stub that always returns `true`.
- **Windows.** Only `main` exists, declared in `tauri.conf.json:12-24` (hidden at start, Dark, `backgroundColor` `#0f1115`). No `WebviewWindowBuilder` is used. `capabilities/default.json` lists only `"windows": ["main"]`. The window-state plugin saves every window except the `VISIBLE` flag (`lib.rs:147-151`), with no denylist. `on_window_event` handles `CloseRequested` only for `main` (`lib.rs:190-200`). CSP is `default-src 'self'; connect-src ipc: http://ipc.localhost; …` (`tauri.conf.json:26`), so a second same-origin HTML page needs no policy change.
- **Frontend entry.** `index.html` → `src/main.tsx` renders `<SettingsDialogProvider><App/></SettingsDialogProvider>`. `vite.config.ts` has a single entry.
- **Settings.** There are seven dialog sections (`settings/sections.rs:137-145`; TS `SECTION_IDS` in `src/settings/useSettings.ts:51-59`, `LABELS` in `SettingsDialog.tsx:18-26`). The minimal block template is `settings/autostart.rs` (`validate_<x>`, `load_<x>_settings`, `object_with_keys`, static Polish `FieldError`). Adding a section touches the form struct, the `SectionInput` variant, `SectionViews`, `read_<x>`, the `check_block` / `name` / `block_keys` / `blocks` arms (`sections.rs:323-501`) and the `pub use` list (`commands.rs:18-21`). `apply_saved` (`commands.rs:254-289`) has a per-section arm for live effects.
- **Health sources.** A block source has a fixed-text status function, `reminders_status` / `REMINDERS_INVALID_PL` (`health/probe.rs:136-156`), and is assembled in `probe_round` (`runtime.rs`). A new `SourceId` must also be added to `events::source_from_key` (`events/mod.rs:167-178`), to the TS `EventSourceId` union (`src/events/types.ts`) and to `tests/events.rs` `every_source_id_round_trips`. Otherwise today's event list fails as `Damaged`.
- **Event log.** `events` has CHECK lists on `kind` and `source_id` (last rebuilt in v13, `store/schema.rs:264-285`). The latest migration is v16, so the next one is v17. `NewEvent` and `EventView` are at `events/mod.rs:72,112`, `columns_of` is at `:207` and `record_in` (deletes past days, then inserts) is at `:254`. The UI labels are in `src/todo/EventLogPanel.tsx` (~25-50).
- **Tray.** `runtime::build_tray` (`runtime.rs:233-288`) builds work / separator / Otwórz / Sprawdź teraz / Zakończ and matches menu ids in `on_menu_event`. A dynamic item's text is held through a managed wrapper (`TrayWorkItem`, `runtime.rs:180-205`) and updated from the health thread.
- **Header.** `App.tsx:72-83` renders `<AppHeader>` with `<WorkTimerHeader/>` and the settings gear in its children slot. `useNow` (`src/components/useNow.ts`) provides ticking. `useSettingsDialog().openAt(section)` opens settings.
- **Platform.** `windows-sys 0.61` is already a Windows dependency (`Cargo.toml`, features `Win32_Foundation` only). The release profile has `panic = "abort"`, so a panic on any thread ends the app.
- No `context/foundation/lessons.md`.

## Desired End State

- `settings.json` accepts an optional `breaks` block. Absent, `null` or `{}` gives the defaults below (breaks **on**). An invalid block turns breaks off and shows a red source "Przerwy" in "Źródła" with a fixed message.

  | Key | Default | Range |
  | --- | --- | --- |
  | `enabled` | `true` | bool |
  | `microEveryMinutes` | 20 | 1–120 |
  | `microSeconds` | 20 | 10–300 |
  | `longEvery` (every Nth break is long) | 3 | 2–10 |
  | `longMinutes` | 5 | 1–30 |
  | `postponeMinutes` | 5 | 1–30 |
  | `headsUp` (toast 10 s before) | `true` | bool |

- The rhythm runs only while it is **eligible**: the block is valid with `enabled: true`, the work timer runs, and today is a Workday or a HalfDayOff (not a Weekend, a DayOff or a holiday). When it becomes eligible, a fresh cycle starts at that instant. When it stops being eligible (STOP, a day-kind change, disabled), the cycle is dropped and any open break window closes with no record.
- **Cycle.** A break is due `microEveryMinutes` after the cycle start. Break slots are counted from 0, and slot `longEvery − 1` is a long break (`longMinutes`); every other slot is a micro break (`microSeconds`). With the defaults that is micro at 20 and 40 min and long at 60 min. After a break is done or skipped, the cycle start becomes "now". The slot advances: after a long break it goes back to 0, after a micro break it goes up by one.
- **Heads-up.** With `headsUp: true`, a Windows toast "Mikroprzerwa za 10 s" / "Długa przerwa za 10 s" fires 10 s before each break window appears. It is not gated by `notices`.
- **Break window.** A window labelled `break` (about 480×300, centered, no decorations, always on top, not in the taskbar) shows the title "Mikroprzerwa" or "Długa przerwa", an mm:ss countdown, one Polish break idea, and the buttons "Odłóż o N min" (only if this slot has not been postponed yet) and "Pomiń". No element takes keyboard focus, so a keystroke meant for another app cannot press a button.
  - At zero the app plays a system chime (`MessageBeep`), hides the window and records the break as done.
  - "Pomiń" or closing the window (Alt+F4) hides it and records the break as skipped.
  - "Odłóż" hides the window, records nothing and makes the same slot due again `postponeMinutes` later; the second time only "Pomiń" remains.
- **Pause.** "Wstrzymaj na 30 min / 1 h / 2 h" (tray submenu "Przerwy" and the header indicator) closes any open break with no record and pauses until a fixed instant. The tray and the header show "Przerwy wstrzymane do HH:MM". At that instant, or on "Wznów", a fresh cycle starts at slot 0. A pause outlives STOP/START but not an app restart.
  - While `Paused`, ticks do not change the phase: losing eligibility (STOP, a day-kind change) keeps the pause. Only a settings reload to `Disabled` or `InvalidSettings` ends it (to `Off`).
  - When the pause ends (its instant or "Wznów"), the phase becomes `Waiting` at slot 0 with the cycle start at that instant if eligible, otherwise the matching `Off` reason.
- **Idle (natural break).** Idle time is read from Windows (`GetLastInputInfo`) and ignored while a break window is open.
  - Idle ≥ `longMinutes` resets the cycle to slot 0 and drops a pending postponement.
  - Idle ≥ 2 min (fixed) restarts the countdown to the next break, keeping the slot. It also clears a pending postponement (`postponed_until_ms`), so a postponed break never fires while the user is away or right after they return. The "postponed in this slot" flag is kept.
  - While the idle condition holds, the cycle start keeps moving to "now", so the countdown effectively starts when the user returns.
  - `Changed` fires when the idle condition starts and when it ends, not on every idle tick. The header and tray therefore show the restarted countdown after the user returns, without a refetch every 15 s.
  - A wall-clock gap between scheduler ticks of ≥ `longMinutes` (sleep or hibernate) counts as a long idle.
  - Natural breaks are not recorded.
- **Records.** The event log gains four kinds: `microBreakDone`, `longBreakDone`, `microBreakSkipped` and `longBreakSkipped`. The event log panel labels them "Mikroprzerwa", "Długa przerwa", "Pominięta mikroprzerwa" and "Pominięta długa przerwa". "Czas pracy" shows "Przerwy dziś: X zrobione · Y pominięte", counted from today's events. Postponements and natural breaks leave no trace.
- **Header indicator.** Between the work timer and the settings gear, while eligible or paused, the header shows "Przerwa za 12 min" / "Długa przerwa za 12 min", "Przerwa trwa" or "Przerwy wstrzymane do HH:MM". Clicking it opens a dialog with the three pause buttons, "Wznów" and "Ustawienia przerw" (`openAt("breaks")`). Otherwise it is hidden.
- **Tray.** A submenu "Przerwy" sits under the work item. It holds a disabled status line ("Następna przerwa: HH:MM" / "Przerwa trwa" / "Wstrzymane do HH:MM" / "Wyłączone"), the three pause items and "Wznów".
- AGENTS.md, README and the PRD/roadmap parking lines describe the new behaviour.

### Key Discoveries:

- The reminder thread and its pure rules are the pattern to copy (`work_reminders.rs:29-89`, `work_time/reminders.rs`), with injected `now` and in-process memory.
- Toasts cannot carry buttons (`runtime.rs` ~373-380), so the window is required for postpone and skip.
- A static window in `tauri.conf.json` avoids creating windows from threads and keeps `backgroundColor` next to the other copy. Window-state must deny it (`lib.rs:147-151`).
- A new `SourceId` must be added in three places, or today's event list breaks (`events/mod.rs:167-178`; see the autostart plan, `context/archive/2026-11-26-windows-autostart/plan.md`).
- Adding event kinds requires a table rebuild (v13 precedent, `store/schema.rs:259-285`).
- `panic = "abort"` in release means the scheduler must never `unwrap` and must survive a poisoned mutex.

## What We're NOT Doing

- No pomodoro / focus block on a task. That is a later change.
- No distraction blocker (blocking sites or programs), despite the change id.
- No fullscreen overlay and no window per monitor. The break window appears centered on the primary screen.
- No break window for the private space or outside work time. The rhythm is tied to the running timer.
- No persistence of the cycle or pause across app restarts (in memory only), no new store table and no break statistics beyond today.
- No buttons in Windows toasts and no change to the `notices` block or its three gated toasts.
- No "strict mode" and no limit on skips. Skips are only counted.
- No configurable idle thresholds (2 min is fixed; the long reset follows `longMinutes`) and no configurable heads-up lead time (10 s fixed).
- No custom sounds or bundled audio files. The chime is the Windows system sound.
- No change to the existing work-time reminders or to `health::notices_allowed()`.

## Implementation Approach

The rules are a pure state machine in a new Rust module `src-tauri/src/breaks/`, unit-tested with injected `now` and idle values. One managed `BreakEngine` (a `Mutex` around the machine plus a `wake` sender) is shared by a scheduler thread and the commands. Every input goes through `step(machine, input, now, settings) -> Vec<Effect>`: a tick with facts (timer running, day kind, idle), postpone, skip, pause, resume, or a settings reload. The caller runs the effects after releasing the lock: record an event, show or hide the window, toast, chime, emit `breaks-changed`, update the tray. The thread sleeps on `recv_timeout` until the next deadline (heads-up, due, break end, pause end), capped at 15 s so idle and the timer are re-read. START/STOP (`work_time::commands::notify`), `apply_saved` and the commands wake it. The break window is a static hidden window with its own Vite entry `break.html`. It reads `break_status` and listens to `breaks-changed`, exactly like the main views. The UI only displays status and sends actions; all rules stay in Rust.

## Critical Implementation Details

- **State sequencing.** Never hold the `machine` mutex while touching the store, a window, the tray or a toast. The health round holds the store lock during reopen and backup, and the commands are `async`. Collect the effects under the lock, then run them. Recover a poisoned mutex with `into_inner` instead of panicking.
- **Effect ordering.** Four callers feed the machine: the "breaks" thread, the async commands, the tray menu and Alt+F4. They must not interleave their effects; otherwise a `HideBreak` from a pause can run before the thread's `ShowBreak` and leave the window visible while `Paused`. Every input therefore goes through one `BreakEngine::dispatch(app, input, now)`:
  1. take the `effects` mutex;
  2. take `machine`, run `step`, read the status, release `machine`;
  3. run the effects;
  4. release `effects`.
  The tray (`on_menu_event`) and `on_window_event` run on the main thread, so they call `dispatch` inside `tauri::async_runtime::spawn_blocking` and never write to the store on the main thread.
- **Timing & lifecycle.** Treat a gap between consecutive scheduler ticks of ≥ `longMinutes` as a long idle before evaluating due breaks. Otherwise a laptop waking from sleep shows a break immediately. `GetTickCount` and `LASTINPUTINFO.dwTime` wrap after 49.7 days, so compute idle with `wrapping_sub`.
- **User experience spec.** The break window must not take the user's typing. The window is declared with `"focusable": false`, which is supported by tauri-utils 2.10.4 `WindowConfig.focusable` and tauri 2.12.7 `set_focusable`, so showing it does not steal keystrokes from the editor. As a fallback in case activation still happens, there is no `autofocus` and no Enter/Space handler, and the buttons get `tabIndex={-1}`. If `focusable: false` makes the buttons unclickable, drop it, keep the fallback, and record the change in the plan.
- **Debug & observability.** The CSP applies only in a built app. Check the break window in `npm run tauri build -- --debug --no-bundle`: the DevTools console of both windows must show no CSP violation and no "IPC custom protocol failed".

## Phase 1: Break rules and settings block

### Overview

Pure Rust: the `breaks` settings block with validation and defaults, and the break state machine with all rules. No thread, no window, no UI. Everything is covered by unit tests.

### Changes Required:

#### 1. Settings block

**File**: `src-tauri/src/settings/breaks.rs` (new), `src-tauri/src/settings.rs`

**Intent**: Declare the `breaks` block following `settings/autostart.rs`: a validator with Polish field errors that never echo values, and a standalone loader. Missing file, absent block, `null` and `{}` give the defaults. Anything else invalid (wrong type, out of range, unknown key) is `Err`.

**Contract**: `BreakSettings { enabled: bool, micro_every_minutes: u32, micro_seconds: u32, long_every: u32, long_minutes: u32, postpone_minutes: u32, heads_up: bool }` with `Default` = the table in Desired End State. `validate_breaks(&Value) -> Result<BreakSettings, Vec<FieldError>>`, `load_break_settings(path) -> Result<BreakSettings, BreaksInvalid>`. Field keys in errors are `breaks.<camelKey>`. Wired with one `mod` and one `pub use` in `settings.rs`.

#### 2. Break state machine

**File**: `src-tauri/src/breaks/mod.rs`, `src-tauri/src/breaks/rules.rs` (new; no `tauri` import, no clock)

**Intent**: Encode every rule from Desired End State (eligibility, cycle and slots, heads-up, due, done, skip, postpone once, pause and resume, idle and sleep gap) as one transition function over an in-memory machine. The scheduler and commands only feed it inputs and run its effects.

**Contract**:
- `BreakKind { Micro, Long }`.
- `Phase { Off(OffReason), Waiting { cycle_start_ms, slot, postponed_until_ms: Option<i64>, heads_up_sent: bool }, OnBreak { kind, started_ms, ends_ms, can_postpone }, Paused { until_ms } }`, with `OffReason { Disabled, InvalidSettings, TimerStopped, NotWorkday }`. `BreakMachine` holds the phase, the slot carried across a break, a "postponed in this slot" flag and `last_tick_ms`.
- `Facts { running: bool, workday: bool, idle_ms: u64 }`; `workday` is true for Workday and HalfDayOff.
- `Input { Tick(Facts), Postpone, Skip, Pause { minutes: PauseLength }, Resume, Settings(Result<BreakSettings, ()>) }`, with `PauseLength { M30, H1, H2 }`, the only accepted lengths.
- `Effect { HeadsUp(BreakKind), ShowBreak, HideBreak, Chime, Record(BreakRecord), Changed }`, with `BreakRecord { MicroDone, LongDone, MicroSkipped, LongSkipped }`.
- `fn step(m: &mut BreakMachine, input: Input, now_ms: i64, s: &BreakSettings) -> Vec<Effect>`.
- `fn next_deadline(m, s) -> Option<i64>`: the earliest of heads-up, due, break end and pause end.
- `fn status(m, s, now_ms) -> BreakStatusCore`: the phase, next kind, `next_at_ms`, `ends_at_ms`, `can_postpone` and `paused_until_ms`, for the command and the tray.
- Postpone and Skip are ignored unless the phase is `OnBreak`. Resume is ignored unless the phase is `Paused`. Pause is accepted in any phase except `Off(Disabled | InvalidSettings)`. A `Changed` effect accompanies every visible state change.

#### 3. Tests

**File**: `src-tauri/src/breaks/rules_tests.rs`, `src-tauri/src/settings/` validator tests (next to existing `validator_tests.rs`)

**Intent**: Pin the rules with invented times.

**Contract**: These cases are covered by the tests (see Testing Strategy):
- default cycle: micro at 20/40 min, long at 60 min, back to micro;
- the heads-up fires once, 10 s before, and not when `heads_up` is false;
- done at the end time records and resets the cycle start;
- skip records and advances the slot;
- postpone once, then `can_postpone == false`;
- pause closes the break without a record and resumes at slot 0;
- STOP during a break closes it with no record;
- a weekend, day off or holiday is never eligible;
- idle ≥ 2 min keeps the slot, idle ≥ `longMinutes` resets to slot 0, idle during a break is ignored;
- idle ≥ 2 min clears a pending postponement, so the break is not due at the old `postponed_until_ms`;
- `Changed` is emitted on entering and on leaving idle, not on every idle tick;
- a pause survives a tick with `running: false` and a non-workday. It ends as `Waiting` (slot 0) when eligible and as `Off` otherwise. A settings reload to disabled or invalid ends it;
- a tick gap ≥ `longMinutes` counts as long idle;
- disabling via a settings reload closes the window;
- an invalid block gives `Off(InvalidSettings)`;
- settings validation covers each range bound, unknown keys, `null` and `{}`.

### Success Criteria:

#### Automated Verification:

- Rules and settings unit tests pass: `cargo test breaks` and `cargo test settings` in `src-tauri/`
- Full Rust suite passes: `cargo test`
- Formatting and lints pass: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings`

**Implementation Note**: After automated verification passes, pause for the human to confirm before Phase 2.

---

## Phase 2: Scheduler, idle and records

### Overview

The machine comes alive: a scheduler thread, the Windows idle source, the commands and the `breaks-changed` event. Migration v17 makes the event log accept break records and the new source, and the health source "Przerwy" is added. The window effects are stubs until Phase 3; they only log at debug level.

### Changes Required:

#### 1. Idle source and chime

**File**: `src-tauri/src/breaks/idle.rs` (new), `src-tauri/Cargo.toml`

**Intent**: Keep the only code that reads Windows input idle time and plays the system chime in one place, behind a trait with an in-memory fake for tests (as `autostart/hkcu.rs` does for the registry).

**Contract**: `trait IdleSource { fn idle_ms(&self) -> Option<u64>; }`, with the real impl using `GetLastInputInfo` + `GetTickCount` and `wrapping_sub`. `None` on failure is treated as 0 idle and logged once. `fn chime()` calls `MessageBeep(MB_OK)`. Add the needed `windows-sys` features (check the exact feature paths for 0.61 on docs.rs: `Win32_UI_Input_KeyboardAndMouse`, `Win32_System_SystemInformation`, and the one holding `MessageBeep`). Non-Windows builds return `Some(0)` and a no-op chime.

#### 2. Engine, thread and wake

**File**: `src-tauri/src/breaks/engine.rs` (new), `src-tauri/src/lib.rs`, `src-tauri/src/work_time/commands.rs`, `src-tauri/src/settings/commands.rs`

**Intent**: Manage one `BreakEngine` and run a named thread "breaks" that reads the settings and facts, calls `step(Tick)`, runs the effects outside the lock and sleeps until `next_deadline`, capped at 15 s. START/STOP and saving the "breaks" section wake it immediately.

**Contract**:
- `BreakEngine { machine: Mutex<BreakMachine>, effects: Mutex<()>, wake: Sender<()> }` is managed in `setup`. `dispatch(app, input, now) -> BreakStatusCore` is the only entry point that steps the machine and runs effects (see "Effect ordering"). The thread, the commands, the tray and `on_window_event` all use it.
- `breaks::start(app, settings_path)` is called after `work_reminders::start`.
- `breaks::wake(app)` is called from `work_time::commands::notify` and from a new `"breaks"` arm in `apply_saved`. `notify` already covers START/STOP, entry edits, `set_day_off` and work-time settings saves. Nothing calls it at midnight, so a day-kind change at midnight is picked up by the 15 s tick.
- Facts come from the store via `with_store`, reusing `work_time::reminders::reminder_facts` as-is. It already returns `running` and `day_kind` (`reminders.rs:28-34`). `report::day_kind` is `pub(super)`, and `report::is_workday` returns false for HalfDayOff, so neither is called from `breaks/`. `workday` is `matches!(day_kind, Workday | HalfDayOff)`. Idle comes from `IdleSource::idle_ms()`.
- Effect runner: `Record` writes the event with `events::record` and then calls `events::commands::notify`. `HeadsUp` calls `runtime::toast(app, "breaks", …)`. `Chime` calls `idle::chime()`. `Changed` emits `breaks-changed` (no payload) and refreshes the tray. `ShowBreak` / `HideBreak` are no-ops until Phase 3.

#### 3. Commands

**File**: `src-tauri/src/breaks/commands.rs` (new), `src-tauri/src/lib.rs`, `src/breaks/api.ts`, `src/breaks/types.ts` (new)

**Intent**: Let the UI read the status and send actions. Each action goes through `step`, runs its effects and wakes the thread.

**Contract**:
- `break_status() -> BreakStatus` returns, in camelCase, `{ phase: "off"|"waiting"|"onBreak"|"paused", offReason?, nextKind?, nextAtMs?, kind?, startedAtMs?, endsAtMs?, canPostpone, pausedUntilMs?, postponeMinutes, today: { done, skipped } }`. `today` is counted from today's events via a new `events::break_counts(conn)`.
- `postpone_break()`, `skip_break()`, `pause_breaks(minutes: 30|60|120)` and `resume_breaks()` return `BreakStatus`. Any other minutes value is a `BreaksError` and changes nothing.
- All commands are `async` and run the store work inside `spawn_blocking`, following `on_store` / `blocking`.
- `BreaksError` derives `thiserror::Error` + `Serialize`, tagged `kind`/`detail`, and wraps `StoreError`.
- Register the commands in `generate_handler!`.
- The TS mirrors and one typed function per command go in `src/breaks/api.ts`. `BREAKS_CHANGED = "breaks-changed"`.

#### 4. Event log kinds and migration v17

**File**: `src-tauri/src/store/schema.rs`, `src-tauri/src/events/mod.rs`, `src/events/types.ts`, `src/todo/EventLogPanel.tsx`

**Intent**: Store done and skipped breaks as payload-free events and accept the new health source key, by rebuilding `events` as v13 did.

**Contract**:
- Append `Migration { version: 17 }`. It creates `events_v17`, a distinct name, because `tests/events.rs:102-104,174-183` find the v13 rebuild by the first `"CREATE TABLE events_new"`. The table gets the v13 column list, the `kind` CHECK extended by `'microBreakDone','longBreakDone','microBreakSkipped','longBreakSkipped'` and the `source_id` CHECK extended by `'breaks'`. The migration then runs `INSERT INTO events_v17 SELECT <v13 columns> FROM events`, drops `events` and renames the new table to `events`. `events` has no indexes or triggers to recreate (v14–v16 do not touch it). Comment the migration with the change id.
- `NewEvent` (`events/mod.rs:71-92`) and `EventView` (`:106-131`) get the four unit variants. `columns_of` and `view_of` (`:362-385`, decoding with `_ => damaged`) are updated.
- The TS `EventEntry` union (`src/events/types.ts:19-28`) gets the four members, and the `EventLogPanel` switch gets their Polish labels.
- A new v17 upgrade test sits next to the existing migration tests in `tests/events.rs`.

#### 5. Health source "Przerwy"

**File**: `src-tauri/src/health/mod.rs`, `src-tauri/src/health/probe.rs`, `src-tauri/src/runtime.rs`, `src-tauri/src/events/mod.rs`, `src/events/types.ts`, `src-tauri/tests/events.rs`

**Intent**: Make an invalid `breaks` block visible instead of silently having no breaks, following `reminders_status`.

**Contract**:
- `SourceId::Breaks` with key `"breaks"`, label "Przerwy".
- `breaks_status(path)` returns `Ok` when the block parses, otherwise `Error { kind: "SettingsInvalid", message: BREAKS_INVALID_PL }`. The fixed text names the accepted shape and never echoes values.
- Add the source to the source list assembled in `health/probe.rs` / `probe_round`.
- Add `SourceId::Breaks` in:
  - `source_from_key`;
  - the TS `EventSourceId` (`src/events/types.ts:8-9`);
  - `every_source_id_round_trips`;
  - the key tests at `health/mod.rs:500-505`.
- `filter_transitions` (`health/mod.rs:223-235`, an exhaustive match) puts `Breaks` on the **ungated** side, like Reminders and Autostart. `notices.sourceProblems` gates GitLab/GitHub only (AGENTS.md). Extend the test `source_problems_off_drops_only_the_gitlab_and_github_transitions` (`:446-462`).
- `short_reason` (`:198-219`) already maps `SettingsInvalid`; no new error kind is added.

### Success Criteria:

#### Automated Verification:

- Migration test: v17 applies on a v16 database with existing events kept, and the four new kinds and source `breaks` insert and read back: `cargo test` (store/events tests)
- Engine test with a fake idle source and invented times: a tick past due yields `ShowBreak` and a skip writes `microBreakSkipped` to today's events: `cargo test breaks`
- `every_source_id_round_trips` passes with `Breaks`: `cargo test --test events`
- Full checks pass: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run lint`, `npm run format:check`, `npm run build`

#### Manual Verification:

- With `"breaks": { "microEveryMinutes": 1 }` in `settings.json` and the timer running on a workday, the app log (debug) shows a heads-up toast after ~50 s and a break due at ~1 min
- A broken `breaks` block (e.g. `"longEvery": 1`) shows a red "Przerwy" in "Źródła" with the fixed message, and no break or toast fires

**Implementation Note**: Back up `day-navigator.db` before the first dev run with migration v17 (memory rule). After automated verification passes, pause for the human to confirm before Phase 3.

---

## Phase 3: Break window

### Overview

The break becomes visible: a static hidden window `break` with its own page shows the countdown, the idea and the buttons. Rust shows and hides it on the machine's effects. The chime plays on completion, and Alt+F4 counts as a skip.

### Changes Required:

#### 1. Window declaration and capability

**File**: `src-tauri/tauri.conf.json`, `src-tauri/capabilities/break.json` (new), `src-tauri/src/lib.rs`

**Intent**: Declare the window once, hidden, so Rust only calls `show` / `hide`. Its capability grants only the plugin event permissions. App commands need no permission: there is no app ACL manifest (`build.rs:6`), so Tauri 2.12.7 allows them in every local-origin window, as it does for `main`. Keep the window out of window-state.

**Contract**:
- A second entry in `app.windows` with these properties:
  - `label: "break"`, `url: "break.html"`, `title: "Przerwa"`, about 480×300;
  - `resizable: false`, `decorations: false`, `alwaysOnTop: true`, `skipTaskbar: true`;
  - `visible: false`, `center: true`, `focus: false`, `focusable: false`;
  - `theme: "Dark"`, and `backgroundColor` equal to `main`'s (`#0f1115`).
- `capabilities/break.json` contains `windows: ["break"]` and only `core:event:allow-listen` / `core:event:allow-unlisten`.
- Window-state builder `.with_denylist(&["break"])`.
- `on_window_event`: `CloseRequested` on `break` calls `prevent_close` and then calls `engine.dispatch(Input::Skip)` inside `spawn_blocking`, never on the main thread.

#### 2. Show/hide effects

**File**: `src-tauri/src/breaks/engine.rs`

**Intent**: Turn `ShowBreak` into center + show and `HideBreak` into hide on the `break` window. Log a window error and keep the rhythm going; never panic.

**Contract**: `ShowBreak` → `get_webview_window("break")` → `center()`, `show()`, `set_always_on_top(true)`. `HideBreak` → `hide()`. A missing window logs a warning once.

#### 3. Break page

**File**: `break.html` (new, repo root next to `index.html`), `vite.config.ts`, `src/break-window/main.tsx`, `src/break-window/BreakWindow.tsx`, `src/break-window/BreakWindow.css`, `src/breaks/ideas.ts`, `src/breaks/useBreakStatus.ts` (new)

**Intent**: Render the break from `break_status`, refetching on `breaks-changed`, with a local 1 s countdown from `endsAtMs`. "Odłóż o N min" is shown only when `canPostpone`, and "Pomiń" calls the command. No providers from the main app.

**Contract**:
- Vite multi-page `build.rollupOptions.input: { main: "index.html", break: "break.html" }`.
- The page imports `styles/tokens.css` and uses shared `Button` components with `tabIndex={-1}`, no autofocus and no key handlers.
- `ideas.ts` exports two short Polish lists: micro (eyes: look into the distance for 20 s, blink, roll the eyes; posture; breathing) and long (stand up, walk, water, stretch the back, neck and wrists). The pick is deterministic from `startedAtMs`, so it stays stable across re-renders.
- `useBreakStatus()` returns a loading/error/data state and follows the `useWorkTimer` subscription pattern (`src/worktime/useWorkTimer.ts:83-123`: listen first, then fetch; refetch on focus and visibility). The break window uses it directly; in Phase 5 the main window reads it through one provider.
- Component CSS uses the `dn-` prefix and tokens only.

#### 4. Heads-up and chime wiring check

**File**: `src-tauri/src/breaks/engine.rs`

**Intent**: Confirm the Phase 2 effects run in the right order on completion: `Chime` → `HideBreak` → `Record` → `Changed`.

**Contract**: Order as listed. Pinned by an engine test with a recording effect sink.

### Success Criteria:

#### Automated Verification:

- Effect-order test passes: `cargo test breaks`
- Full checks pass: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run lint`, `npm run format:check`, `npm run build` (the build emits `dist/break.html`)

#### Manual Verification:

- With `microEveryMinutes: 1`: the heads-up toast appears, then the break window appears on top of an editor, centered, with the countdown and an idea. Typing in the editor continues uninterrupted while the window appears (no keystroke goes to the break window or presses a button), and the mouse still presses the buttons
- At zero a chime sounds, the window disappears, and the event log shows "Mikroprzerwa"
- "Pomiń" and Alt+F4 each close the window and log "Pominięta mikroprzerwa"
- "Odłóż o 5 min" (set `postponeMinutes: 1` to test) brings the break back after 1 min with only "Pomiń" shown
- The third break is "Długa przerwa" with a 5:00 countdown
- STOP during a break closes the window with no log entry
- After restarting the app, the main window keeps its saved size and the break window is still centered (window-state ignores it)
- In `npm run tauri build -- --debug --no-bundle`, the DevTools consoles of both windows show no CSP violation and no "IPC custom protocol failed"

**Implementation Note**: After automated verification passes, pause for the human to confirm before Phase 4.

---

## Phase 4: Settings section "Przerwy"

### Overview

The `breaks` block becomes editable in the settings dialog as an eighth section, saved through `save_settings_section` like the others. Saving wakes the scheduler.

### Changes Required:

#### 1. Rust section

**File**: `src-tauri/src/settings/sections.rs`, `src-tauri/src/settings/commands.rs`

**Intent**: Add the `breaks` section with one block, following the autostart and notices sections. Numbers travel as strings, and empty means default.

**Contract**:
- `BreaksForm { enabled: bool, micro_every_minutes: String, micro_seconds: String, long_every: String, long_minutes: String, postpone_minutes: String, heads_up: bool }`.
- A `SectionInput::Breaks` variant and a `SectionViews.breaks` field.
- A `read_breaks` reader and the arms in `check_block` / `name` / `block_keys` / `blocks`.
- The `pub use` entry.
- `apply_saved` gets a `breaks` arm that calls `breaks::wake`.
- Update the "seven sections" doc comment and the section tests.

#### 2. UI section

**File**: `src/settings/types.ts`, `src/settings/useSettings.ts`, `src/settings/SettingsDialog.tsx`, `src/settings/sections/BreaksSection.tsx` (new)

**Intent**: A form with a switch "Przerwy włączone" and the numeric fields with Polish labels and units: "Mikroprzerwa co (min)", "Długość mikroprzerwy (s)", "Co która przerwa jest długa", "Długość długiej przerwy (min)", "Odłożenie o (min)". It also has a switch "Powiadomienie 10 s przed przerwą". A one-line hint shows the resulting rhythm, e.g. "Długa przerwa co 60 min".

**Contract**:
- `SectionId` gains `"breaks"`, plus a `BreaksForm` type, the `SECTION_IDS` / `fresh()` entries and the `LABELS` entry "Przerwy".
- A `<SectionShell>` block uses the `SwitchSetting` and number controls from `sections/controls.tsx`.
- Errors are read with `errors.field("breaks.<key>")`.

### Success Criteria:

#### Automated Verification:

- Section save tests cover `breaks` (valid save, out-of-range rejected with field errors, conflict when changed on disk, unknown top-level keys and order kept): `cargo test settings`
- Full checks pass: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run lint`, `npm run format:check`, `npm run build`

#### Manual Verification:

- "Przerwy" appears as the eighth tab. Defaults are shown when the block is absent. Saving `microEveryMinutes: 2` takes effect without a restart (the header and tray in Phase 5, or the next break, at the new interval)
- Entering `longEvery: 1` shows a field error and nothing is written
- Turning "Przerwy włączone" off during a break closes the window

**Implementation Note**: After automated verification passes, pause for the human to confirm before Phase 5.

---

## Phase 5: Header, pause, tray and docs

### Overview

The rhythm becomes visible and controllable outside the break: the header indicator with the pause dialog, the tray submenu, today's count in "Czas pracy", and the documentation.

### Changes Required:

#### 1. Header indicator and pause dialog

**File**: `src/breaks/BreakStatusProvider.tsx`, `src/breaks/BreakIndicator.tsx`, `src/breaks/BreakIndicator.css`, `src/breaks/PauseBreaksDialog.tsx` (new), `src/App.tsx`

**Intent**: Show the next break or the pause state between `<WorkTimerHeader/>` and the settings gear, with a minute-level countdown via `useNow`. Clicking opens a shared `Dialog` with "Wstrzymaj na 30 min", "1 h", "2 h", "Wznów" (when paused) and "Ustawienia przerw".

**Contract**:
- One `BreakStatusProvider` (a React context around the header and the views in `App.tsx`, like `WorkTimerProvider`) holds the single `useBreakStatus()` subscription of the main window. `BreakIndicator` and `BreaksToday` read it through `useBreakStatusContext()` and never subscribe a second time.
- The indicator is hidden for `phase: "off"`.
- The texts are "Przerwa za N min" / "Długa przerwa za N min" / "Przerwa za <1 min" / "Przerwa trwa" / "Przerwy wstrzymane do HH:MM".
- Actions call `pause_breaks` / `resume_breaks`.
- "Ustawienia przerw" calls `useSettingsDialog().openAt("breaks")`.

#### 2. Tray submenu

**File**: `src-tauri/src/runtime.rs`, `src-tauri/src/tray_view.rs`, `src-tauri/src/breaks/engine.rs`

**Intent**: Add a "Przerwy" submenu under the work item with a disabled status line and the pause/resume items. Update its text and enabled state on every `Changed` effect, following the `TrayWorkItem` wrapper pattern.

**Contract**:
- Menu ids `breaks-pause-30`, `breaks-pause-60`, `breaks-pause-120` and `breaks-resume`. `on_menu_event` handles them by calling `engine.dispatch(Input::Pause | Input::Resume)` inside `spawn_blocking`, like `run_tray_action` (`runtime.rs:258-274`).
- A pure `tray_view::break_line(status, tz) -> String` produces "Następna przerwa: HH:MM" / "Przerwa trwa" / "Wstrzymane do HH:MM" / "Wyłączone". It is unit-tested.
- "Wznów" is enabled only while paused; the pause items are disabled when breaks are `Off(Disabled | InvalidSettings)`.

#### 3. Today's count in "Czas pracy"

**File**: `src/breaks/BreaksToday.tsx` (new), the "Czas pracy" view in `src/worktime/`

**Intent**: Show "Przerwy dziś: X zrobione · Y pominięte" from `today` in the shared `BreakStatusProvider` context, refreshed on `breaks-changed`.

**Contract**: A small read-only element placed in the work-time view's status area. Loading and error follow the view conventions: errors through `ErrorState`, and an explicit "Przerwy dziś: brak" for zero.

#### 4. Documentation

**File**: `AGENTS.md`, `README.md`, `context/foundation/prd.md`, `context/foundation/roadmap.md`

**Intent**: Record the new structure and rules so future agents keep them.

**Contract**:
- AGENTS.md: the `breaks/` module is the only code that reads Windows idle time and plays the chime (`idle.rs`, fake in tests); the `break` window and `capabilities/break.json`; `break.html` as the second Vite entry; `tauri.conf.json` now holds two copies of `--bg` (change all together); settings has eight sections; the heads-up toast is not gated by `notices`.
- README: a short "Przerwy" section.
- PRD line 234 and roadmap parked line 218: the break rhythm is delivered by change `focus-bloker`, while pomodoro, the distraction blocker and "plan the day" remain parked.

### Success Criteria:

#### Automated Verification:

- `break_line` tests pass: `cargo test tray_view`
- Full checks pass: `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `npm run lint`, `npm run format:check`, `npm run build`

#### Manual Verification:

- With the timer running, the header shows "Przerwa za N min", counting down. After STOP it disappears
- Header → "Wstrzymaj na 30 min" shows "Przerwy wstrzymane do HH:MM" in the header and in the tray status line, and no break appears; "Wznów" restarts the countdown from a full interval
- Tray → "Przerwy" → "Wstrzymaj na 1 h" works with the main window closed
- Leaving the PC idle for ≥ 2 min resets the header countdown to a full interval, and nothing is logged
- "Czas pracy" shows today's done and skipped counts matching the event log
- The settings link in the pause dialog opens the "Przerwy" tab

**Implementation Note**: After automated verification passes, pause for the human to confirm. Then the change is ready for `/10x-impl-review`.

---

## Testing Strategy

### Unit Tests:

- `breaks/rules_tests.rs`, all with invented instants and default settings unless stated:
  - the slot sequence micro → micro → long → micro;
  - the heads-up fires exactly once per show, 10 s before, and also before a postponed re-show;
  - completion at exactly `ends_ms` (the boundary: done at `now == ends_ms`, not before);
  - skip and postpone in each phase where they are ignored;
  - postpone twice (the second is ignored);
  - every pause length and the resume slot;
  - pause during `OnBreak` (no record);
  - eligibility loss in each phase;
  - the HalfDayOff break versus the DayOff/Weekend/holiday no-break;
  - idle at 1:59 versus 2:00, and at `longMinutes − 1 s` versus `longMinutes`;
  - idle ignored during a break;
  - the sleep gap;
  - a settings change mid-cycle (a new interval applies from the current `cycle_start`);
  - an invalid settings reload during a break closes it.
- Settings validator: defaults for absent/`null`/`{}`, each key's min/max and min−1/max+1, wrong types, unknown keys, and messages without values.
- `tray_view::break_line` for each phase.
- Migration v17 keeps existing rows and accepts the new values. `events` round-trip covers the four kinds and `SourceId::Breaks`.

### Integration Tests:

- Engine with a fake `IdleSource`, a test store (`tests/common::test_store_dir()`) and a recording effect sink: tick → show → skip writes the event; completion order Chime → Hide → Record → Changed; the `break_counts` query matches the written events.

### Manual Testing Steps:

1. Back up `day-navigator.db`, set `"breaks": { "microEveryMinutes": 1, "postponeMinutes": 1 }`, run `npm run tauri dev` on a workday and press START.
2. Watch the heads-up toast, then the break window. Type in another app while it is visible to confirm no button reacts.
3. Let one break finish (chime, log entry), skip one, postpone one, and confirm the third slot is long.
4. Pause from the tray, confirm the header and tray texts, then resume.
5. Stay idle for 2+ min, then check the countdown restarted.
6. Mark today as a day off in "Czas pracy" and confirm the rhythm stops.
7. Build with `npm run tauri build -- --debug --no-bundle` and check both DevTools consoles for CSP/IPC errors.

## Performance Considerations

The scheduler wakes at most every 15 s plus at exact deadlines, reads one store row and one Windows call per tick, and never holds the store or engine lock across window or toast calls. The break window is created once at start (hidden) and only shown and hidden later, so no webview is created per break.

## Migration Notes

Migration v17 rebuilds `events` (today's rows only, by the pruning rule) with wider CHECK lists. It is forward-only; a newer database is refused by an older app as today. Back up the database before the first dev run. Existing `settings.json` files without a `breaks` block get the defaults, so breaks are **on** after the update.

## References

- Change notes: `context/changes/focus-bloker/change.md`
- Reminder thread and pure rules: `src-tauri/src/work_reminders.rs:29-89`, `src-tauri/src/work_time/reminders.rs`
- Settings block template: `src-tauri/src/settings/autostart.rs`; sections `src-tauri/src/settings/sections.rs:97-501`
- Health block source: `src-tauri/src/health/probe.rs:136-156`
- Event table rebuild precedent: `src-tauri/src/store/schema.rs:259-285`
- Tray dynamic item: `src-tauri/src/runtime.rs:180-288`
- Previous plan with a new `SourceId` and a Windows-only module: `context/archive/2026-11-26-windows-autostart/plan.md`
- Old PRD v2 break requirements (FR-018, FR-024) and defaults: `context/foundation/archive/shape-notes-2026-11-22-2031.md`, `context/foundation/archive/2026-11-23-roadmap-full-day-flow.md:263-268`

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: Break rules and settings block

#### Automated

- [x] 1.1 Rules and settings unit tests pass: `cargo test breaks` and `cargo test settings` in `src-tauri/` — 62a034f
- [x] 1.2 Full Rust suite passes: `cargo test` — 62a034f
- [x] 1.3 Formatting and lints pass: `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` — 62a034f

### Phase 2: Scheduler, idle and records

#### Automated

- [x] 2.1 Migration test: v17 applies on a v16 database with existing events kept, and the four new kinds and source `breaks` insert and read back — e1977f0
- [x] 2.2 Engine test with a fake idle source: a tick past due yields `ShowBreak` and a skip writes `microBreakSkipped` to today's events — e1977f0
- [x] 2.3 `every_source_id_round_trips` passes with `Breaks` — e1977f0
- [x] 2.4 Full checks pass: fmt, clippy, cargo test, lint, format:check, build — e1977f0

#### Manual

- [x] 2.5 With `microEveryMinutes: 1` and the timer running on a workday, the debug log shows the heads-up after ~50 s and a break due at ~1 min — e1977f0
- [x] 2.6 A broken `breaks` block shows a red "Przerwy" in "Źródła" with the fixed message, and no break or toast fires — e1977f0

### Phase 3: Break window

#### Automated

- [x] 3.1 Effect-order test passes: `cargo test breaks` — 0437966
- [x] 3.2 Full checks pass, and `npm run build` emits `dist/break.html` — 0437966

#### Manual

- [x] 3.3 Heads-up toast, then the break window on top of an editor, centered, with countdown and idea; typing continues into the editor and the mouse presses the buttons — 0437966
- [x] 3.4 At zero a chime sounds, the window disappears, and the event log shows "Mikroprzerwa" — 0437966
- [x] 3.5 "Pomiń" and Alt+F4 each close the window and log "Pominięta mikroprzerwa" — 0437966
- [x] 3.6 "Odłóż" brings the break back after the postpone time with only "Pomiń" shown — 0437966
- [x] 3.7 The third break is "Długa przerwa" with a 5:00 countdown — 0437966
- [x] 3.8 STOP during a break closes the window with no log entry — 0437966
- [x] 3.9 After a restart the main window keeps its size and the break window stays centered — 0437966
- [x] 3.10 Built app: no CSP violation and no "IPC custom protocol failed" in either window — 0437966

### Phase 4: Settings section "Przerwy"

#### Automated

- [x] 4.1 Section save tests cover `breaks` (valid save, out-of-range field errors, conflict, unknown keys and order kept) — 3508f46
- [x] 4.2 Full checks pass: fmt, clippy, cargo test, lint, format:check, build — 3508f46

#### Manual

- [x] 4.3 "Przerwy" is the eighth tab with defaults when absent, and a saved interval takes effect without a restart — 3508f46
- [x] 4.4 `longEvery: 1` shows a field error and nothing is written — 3508f46
- [x] 4.5 Turning breaks off during a break closes the window — 3508f46

### Phase 5: Header, pause, tray and docs

#### Automated

- [x] 5.1 `break_line` tests pass: `cargo test tray_view` — 7db6c38
- [x] 5.2 Full checks pass: fmt, clippy, cargo test, lint, format:check, build — 7db6c38

#### Manual

- [x] 5.3 The header shows "Przerwa za N min" counting down while the timer runs and hides after STOP — 7db6c38
- [x] 5.4 Header pause shows "Przerwy wstrzymane do HH:MM" in the header and tray with no break, and "Wznów" restarts a full interval — 7db6c38
- [x] 5.5 The tray pause works with the main window closed — 7db6c38
- [x] 5.6 Idle ≥ 2 min resets the header countdown with nothing logged — 7db6c38
- [x] 5.7 "Czas pracy" shows today's done and skipped counts matching the event log — 7db6c38
- [x] 5.8 The pause dialog's settings link opens the "Przerwy" tab — 7db6c38
