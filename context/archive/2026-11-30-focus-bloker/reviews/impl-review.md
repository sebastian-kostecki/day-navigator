<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: Break rhythm (Stretchly-style micro and long breaks)

- **Plan**: context/changes/focus-bloker/plan.md
- **Scope**: Full plan
- **Reviewed phases**: 1, 2, 3, 4, 5
- **Date**: 2026-11-30
- **Verdict**: NEEDS ATTENTION
- **Findings**: 0 critical, 3 warnings, 7 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | WARNING |
| Scope Discipline | PASS |
| Safety & Quality | WARNING |
| Architecture | PASS |
| Pattern Consistency | WARNING |
| Success Criteria | PASS |

Success criteria re-run on HEAD (92a72cb):
- `cargo fmt --check`: pass.
- `cargo clippy --all-targets -- -D warnings`: pass.
- `cargo test`: 1147 passed, 0 failed.
- `npm run lint`, `npm run format:check` and `npm run build`: pass, and the build emits `dist/break.html`.
- All 32 Progress rows are `[x]`, and the user confirmed the manual rows.

## Findings

### F1 — A failed count read breaks the whole break status

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/breaks/commands.rs:56-76; src/break-window/BreakWindow.tsx:29-38
- **Detail**: Every break command steps the engine first and then reads today's counts with `with_store(...)?`. Any store error (Busy, Damaged, Missing) therefore turns the whole `BreakStatus` into an error.
  - The engine still opens breaks without the store, using the last known facts.
  - The always-on-top break window then shows only the error text: no countdown, no "Pomiń", no "Odłóż". It stays up until `ends_ms`, which is up to `longMinutes`.
  - An action (skip, postpone, pause) is applied and then reported as a failure, because the count read fails afterwards. The window shows "Nie udało się wykonać akcji", and the pause dialog stays open showing the error.
- **Fix**: Read the counts best-effort, as `today: Option<BreakCounts>` (`null` on a store error). The phase fields then always serialize, so the window keeps its countdown and buttons. `BreaksToday` renders an explicit error when `today` is null.
  - Strength: Keeps the break usable during a store hiccup, reports actions truthfully, and is a small contract change (Rust type plus TS mirror).
  - Tradeoff: `today` becomes nullable in TS; `BreaksToday` needs one more branch.
  - Confidence: HIGH — both reviewers traced the same path through `with_store` and `BreakWindow`.
  - Blind spot: none significant.
- **Decision**: FIXED — counts read best-effort, `today: BreakCounts | null`; view.rs test for null today

### F2 — The scheduler spins every 250 ms when it has never read facts

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/breaks/engine.rs:319-357
- **Detail**: The spin needs a store that has never been readable since start-up.
  - In that state `read_facts` returns `None` and `round` feeds no Tick.
  - The tray can still pause from `Off(TimerStopped)`. Once that pause ends, `next_deadline` is a past `until_ms` that only a Tick consumes.
  - `wait_for` then returns `MIN_WAIT_MS` (250 ms) forever. Each round reads `settings.json` twice and calls `with_store`, which re-runs `Store::open` on a failed store: about 4 opens per second.
- **Fix**: Wait `MAX_WAIT_MS` when a round fed no Tick, whatever `next_deadline` says.
- **Decision**: FIXED — `wait_for(.., fed_tick)` waits MAX_WAIT_MS when a round fed no Tick; test added

### F3 — AGENTS.md still says there is one copy of `--bg`

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: AGENTS.md:35 (Styles bullet)
- **Detail**: The Project Structure bullet now says `tauri.conf.json` holds two copies of `--bg` and both must change together. The Styles bullet still says "The one copy of a token value is the window `backgroundColor` … change both together". These two instructions contradict each other.
- **Fix**: Reword the Styles bullet: "The only copies of a token value are the two windows' `backgroundColor` in `src-tauri/tauri.conf.json` (`--bg`); change all three together."
- **Decision**: FIXED — Styles bullet now names the two `backgroundColor` copies

### F4 — Alt+F4 may never reach the non-focusable break window

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/tauri.conf.json (`focusable: false`); src-tauri/src/lib.rs:195-208; README.md:93
- **Detail**: In tao 0.37.3, `focusable: false` maps to `WS_EX_NOACTIVATE`. A window that is never active normally never receives Alt+F4; the keystroke goes to the foreground app. The user confirmed manual row 3.5 ("Pomiń" and Alt+F4 both skip). If Alt+F4 only worked after clicking into the window, though, pressing Alt+F4 during a break could close the editor instead.
- **Fix**: Re-check Alt+F4 without clicking the window first. If it does not reach the break window, make the README say "Pomiń" only and comment the `CloseRequested` handler as defensive.
- **Decision**: FIXED (docs) — handler kept and commented as defensive (WS_EX_NOACTIVATE); README makes "Pomiń" the primary skip

### F5 — Break status errors have no last-success time or retry

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Pattern Consistency
- **Location**: src/breaks/useBreakStatus.ts; src/breaks/BreaksToday.tsx:10-12
- **Detail**: AGENTS.md requires `ErrorState` to show the time of the last successful refresh. `useWorkTimer` keeps `lastOkAt` and offers `retry`; `useBreakStatus` keeps neither. As a result, `BreaksToday` renders `ErrorState` without `lastSuccess` or `onRetry`.
- **Fix**: Mirror `useWorkTimer`: keep `lastOkAt` in the error state, expose `retry`, and pass both to `ErrorState`.
- **Decision**: FIXED — error state carries `lastOkAt` and `retry`; BreaksToday passes both to ErrorState

### F6 — The break window re-renders every second all day

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Pattern Consistency
- **Location**: src/break-window/BreakWindow.tsx:18-25
- **Detail**: The window runs its own 1 s `setInterval` from app start, even while it is hidden and no break is open. The shared `useNow(intervalMs | null)` hook already supports pausing.
- **Fix**: Use `useNow(phase === "onBreak" ? 1000 : null)`.
- **Decision**: FIXED — BreakWindow uses `useNow(onBreak ? 1000 : null)`

### F7 — `FakeIdle` ships in release builds, and some comments are stale

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Pattern Consistency
- **Location**: src-tauri/src/breaks/idle.rs:69-87; src-tauri/src/breaks/mod.rs:5; src-tauri/src/breaks/rules_tests.rs:10-12, 179
- **Detail**:
  - `FakeIdle` is a `pub` production type used only by tests; the autostart registry fake is `#[cfg(test)]`.
  - The `mod.rs` doc still says "The window comes in a later phase".
  - The `STEP` comment says the scheduler sleeps at most 30 s; the cap is 15 s.
  - The test `micro_at_20_and_40_minutes_and_long_at_60…` checks only the 20 min break.
- **Fix**: Gate `FakeIdle` with `#[cfg(test)]`, fix the two comments, and rename the test to match what it checks.
- **Decision**: FIXED — `FakeIdle` is `#[cfg(test)]`, mod.rs doc, STEP comment and test name fixed

### F8 — The HalfDayOff → workday mapping is untested

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Success Criteria
- **Location**: src-tauri/src/breaks/engine.rs:382; src-tauri/src/breaks/rules_tests.rs:471-479
- **Detail**: Nothing tests `workday = matches!(day_kind, Workday | HalfDayOff)`. The rules test named for HalfDayOff only ticks `work()`, so a regression in the day-kind mapping (e.g. switching to `report::is_workday`) would go unnoticed.
- **Fix**: Extract the mapping into a pure `fn breaks_workday(DayKind) -> bool` with a test for every `DayKind`.
- **Decision**: FIXED — `breaks_workday(DayKind)` extracted and tested for every variant

### F9 — A transient settings read error resets the rhythm

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/settings/breaks.rs:62-66; src-tauri/src/breaks/engine.rs:342-346
- **Detail**: Any I/O error other than NotFound, or a half-written file during a non-atomic hand edit, becomes `BreaksInvalid`. That goes `Off(InvalidSettings)`, which:
  - hides an open break with no record;
  - resets the slot and cycle;
  - raises a "Przerwy" health transition.

  The app's own writer is atomic, so only hand edits or I/O failures trigger it. The reminders handle this case the same way.
- **Fix**: Accept as is (consistent with reminders), or keep the last settings for one round on an I/O error, though not on a parse error.
- **Decision**: ACCEPTED — consistent with the reminders; the app writer is atomic, only hand edits or I/O failures trigger it

### F10 — Minor rule edges: heads-up after a lengthened interval, and "<1 min"

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src-tauri/src/breaks/rules.rs:524-527; src/breaks/BreakIndicator.tsx:24-25
- **Detail**:
  - A settings reload that lengthens the interval after the heads-up was sent keeps `heads_up_sent = true`, so the later break gets no heads-up.
  - The header uses `Math.ceil`, so "Przerwa za <1 min" practically never shows; 59 s before a break it reads "za 1 min".
- **Fix**:
  - Reset `heads_up_sent` when a settings reload moves the due time later.
  - In the header, show "<1 min" when under 60 s remain.
- **Decision**: FIXED — heads-up re-armed when a reload moves the due time later (rules test); header shows "<1 min" under 60 s
