<!-- PLAN-REVIEW-REPORT -->
# Plan Review: Break rhythm (Stretchly-style micro and long breaks)

- **Plan**: context/changes/focus-bloker/plan.md
- **Mode**: Deep
- **Date**: 2026-11-30
- **Verdict**: REVISE → SOUND after fixes
- **Findings**: 0 critical, 5 warnings, 2 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| End-State Alignment | PASS |
| Lean Execution | PASS |
| Architectural Fitness | WARNING |
| Blind Spots | WARNING |
| Plan Completeness | WARNING |

## Grounding

The plan cites 17 paths and 5 symbols, and all were confirmed. The plan and brief agree, and each Progress row matches its phase.

The codebase check confirmed:
- Tauri 2.12.7 does no ACL check on app commands when there is no app manifest.
- `focusable` and `with_denylist` exist in the locked versions.
- `events` is still v13's table and has no indexes or triggers.
- `reminder_facts` exposes `day_kind`.
- `set_day_off` calls `notify`.
- Settings forms carry numbers as strings.
- `useWorkTimer` listens first, then fetches.

## Findings

### F1 — Effects run concurrently from several threads after the lock is released

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Architectural Fitness
- **Location**: Implementation Approach; Critical Implementation Details; Phase 2 §2–3; Phase 3 §1; Phase 5 §2
- **Detail**: Four callers can run `step` and then run their effects after releasing the mutex:
  - the "breaks" thread;
  - the async commands;
  - the tray menu (main thread);
  - Alt+F4 through `on_window_event` (main thread).

  Their effects can interleave. For example, a `HideBreak` from a tray pause can run before the thread's `ShowBreak`, leaving the window visible while the machine is `Paused`. The plan also does not say where the tray and Alt+F4 paths run their effects; a `Record` must not write to the store on the main thread.
- **Fix A ⭐ Recommended**: Add a second `effects` mutex in `BreakEngine` and a single `dispatch`. The tray and Alt+F4 call it via `spawn_blocking`.
  - Strength: A small change, effects run in `step` order, and the commands still return their status synchronously.
  - Tradeoff: A command can wait a few milliseconds for the thread's store write.
  - Confidence: HIGH — it keeps the same lock-then-effect discipline and only adds ordering.
  - Blind spot: None significant.
- **Fix B**: Route every input over the channel to the "breaks" thread, which becomes the only place effects run.
  - Strength: No race by design.
  - Tradeoff: More plumbing, and a "thread down" path is needed.
  - Confidence: MED.
  - Blind spot: Thread failure handling under `panic=abort`.
- **Decision**: FIXED (Fix A): "Effect ordering" was added to Critical Implementation Details. The `BreakEngine` contract gains the `effects` mutex and `dispatch`. The tray and `on_window_event` call `dispatch` via `spawn_blocking`. The brief gained a decision row.

### F2 — Health source and event kinds: the plan misses several exhaustive spots

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Phase 2 §4–5
- **Detail**: The plan does not list these places:
  - `health/mod.rs:223-235` `filter_transitions`: an exhaustive match that decides whether `notices.sourceProblems` gates a source. This is a policy decision.
  - the tests at `health/mod.rs:446-462` and `:500-505`;
  - `events/mod.rs:362-385` `view_of`;
  - the TS `EventEntry` union at `src/events/types.ts:19-28`;
  - the source list in `health/probe.rs`.
- **Fix**: List these places in Phase 2. State that Breaks is not gated by `notices.sourceProblems`, and extend the test.
- **Decision**: FIXED: Phase 2 §4/§5 now name each spot. Breaks is ungated, like Reminders and Autostart, and `short_reason` needs no new kind.

### F3 — State-machine tie-breaks left to the code

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Desired End State (Pause, Idle); Phase 1 §2–3
- **Detail**: Three rules were left for the implementation to decide:
  - (a) A pause should outlive STOP, but `Phase` is a single enum, so it cannot be both `Paused` and `Off(TimerStopped)`.
  - (b) Whether idle clears a pending postponement. If it does not, a postponed break can fire while the user is away.
  - (c) Whether the cycle start sliding during idle emits `Changed`. Without it the header and tray go stale; with it on every tick the UI refetches every 15 s.
- **Fix**: Make the three rules explicit and add tests for them.
- **Decision**: FIXED: The rules are explicit in Desired End State:
  - (a) A pause ignores ticks except Disabled/Invalid, then goes to Waiting at slot 0 or to Off.
  - (b) Idle of 2 min or more clears `postponed_until_ms`.
  - (c) `Changed` fires on entering and on leaving idle.

  Phase 1 §3 has tests for all three.

### F4 — The break window will take keystrokes from the editor; `focusable` exists

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Critical Implementation Details (UX spec); Phase 3 §1
- **Detail**: `tabIndex=-1` stops keys from pressing buttons. But if `show()` activates the window, the characters the user is typing go to the break window and are lost. `focusable` is supported in the locked versions: tauri-utils 2.10.4 `config.rs:2064` and tauri 2.12.7 `set_focusable`.
- **Fix**: Make `focusable: false` the primary setting, keep `tabIndex=-1` as a fallback, and add a manual check.
- **Decision**: FIXED: `focusable: false` is now in the window contract and the UX spec, with a fallback rule. Manual check 3.3 and Progress row 3.3 now require that typing continues into the editor and that the mouse still presses the buttons. The brief's risk list was updated.

### F5 — Phase 2 contract details that would trip the implementer

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Completeness
- **Location**: Phase 2 §2, §4
- **Detail**:
  - (a) "Reuse `reminder_facts` or a slim sibling": `reminder_facts` already returns `running` and `day_kind`. `report::day_kind` is `pub(super)`, and `is_workday` excludes HalfDayOff.
  - (b) `tests/events.rs:102-104,174-183` find the rebuild by the first `"CREATE TABLE events_new"` and pin it to v13. A v17 rebuild with the same name confuses the new test.
- **Fix**:
  - (a) Reuse `reminder_facts` as-is.
  - (b) In v17, use the temporary table name `events_v17`.
- **Decision**: FIXED: Phase 2 §2 reuses `reminder_facts` as-is and derives `workday` explicitly. It also notes that no midnight `notify` exists, so the 15 s tick picks up the new day. Phase 2 §4 uses `events_v17`, states that there are no indexes or triggers to recreate, and adds a v17 upgrade test.

### F6 — "Only event listening" overstates the break window's isolation

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Architectural Fitness
- **Location**: Phase 3 §1; plan-brief "Window setup"
- **Detail**: There is no app ACL manifest (`build.rs:6`), so Tauri lets every local window call every app command (`webview/mod.rs:2080`). The capability limits only plugin commands.
- **Fix**: Reword the capability statement.
- **Decision**: FIXED: Phase 3 §1 Intent and the brief's decision row now state the actual model.

### F7 — Two independent break-status subscriptions in the main window

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Architectural Fitness
- **Location**: Phase 5 §1, §3
- **Detail**: `BreakIndicator` and `BreaksToday` each call `useBreakStatus()`. AGENTS.md solves the same issue for the timer with one provider.
- **Fix**: Add a `BreakStatusProvider` in the main window. The break window keeps using the hook directly.
- **Decision**: FIXED: Phase 5 §1 adds `BreakStatusProvider.tsx` and `useBreakStatusContext()`. §3 reads `today` from it. Phase 3 §3 notes the split.
