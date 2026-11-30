# App nav layout (one bar, no wrapping) Implementation Plan

## Overview

Rebuild the app header (`AppHeader` with the `WorkTimerHeader`, `BreakIndicator` and settings slots) into one bar that never wraps to a second row at any window width from 800 px (minimum) up. Tabs compress in three container-query steps, the START/STOP question and the timer errors move into a new shared non-modal `Popover` under the bar, and the break indicator becomes a short label on the shared `Button`. A dev-only kitchen-sink page with the real components is the visual gate. The change ends with a design-system artifact sync and a UI rule in `AGENTS.md`. Variant B was chosen by the user after the mockup (https://claude.ai/artifact/6ApPeDduM9sJuKe3e1XbQP).

## Current State Analysis

- The header wraps on three levels: `.dn-header` (`src/components/AppHeader/AppHeader.css:6`), `.dn-nav` with `flex: 1 1 480px` (`AppHeader.css:23-28`) and `.dn-timer` (`src/worktime/WorkTimerHeader.css:1-7`). Slots come from `src/App.tsx:83-87`.
- Measured natural widths (research, `measure/header-widths.html`): brand 58, nav 572, settings 40, padding 40, gap 24; timer loading 154, stopped 280, running 274, question 500, action error 648, counter error 711; break indicator up to 212. At 1280 px the bar is one row in 16 of 42 states; at 800 px in none.
- The question replaces the START/STOP button inline (`WorkTimerHeader.tsx:85-114`), the counter error is a full `Notice` with "Spróbuj ponownie" (`:56-69`), the action error is a `Notice` beside the button (`:115-119`).
- `BreakIndicator` is a hand-rolled bordered button (`src/breaks/BreakIndicator.css:1-17`) showing the full sentence from `breakIndicatorText` (`BreakIndicator.tsx:13-31`).
- Header literals: `.dn-brand` duplicates the `.brand` text style (`AppHeader.css:15-21` vs `src/styles/tokens.css:229-235`), `11px` in `.dn-nav-key` (`AppHeader.css:55`) and `.dn-rec` (`WorkTimerHeader.css:26-27`), `12px/16px` in `.dn-timer-confirm-q` (`WorkTimerHeader.css:44-46`) and `.dn-break-indicator` (`BreakIndicator.css:8-9`), gap `14px` (`WorkTimerHeader.css:5`), `480px` (`AppHeader.css:27`).
- The only overlay pattern is the modal `Dialog` (`src/components/Dialog/`). There is no kitchen-sink page in the repo.
- `WorkTimerContext` (`src/worktime/useWorkTimer.ts:33`), `BreakStatusContext` (`src/breaks/breakStatusContext.ts:4`) and `SettingsDialogContext` (`src/settings/useSettingsDialog.ts:12`) are exported, so the real header components can render with invented context values outside Tauri.
- CSP is `default-src 'self'; …` with `freezePrototype` (`src-tauri/tauri.conf.json:43-44`); nothing in this plan adds a new resource kind.
- The DS artifact (https://claude.ai/artifact/RAuK11sMerfzyBMr2gkiYY) AppHeader card documents wrapping as the contract and knows neither the break indicator nor the settings button; `AGENTS.md:33` says "fixed header".

## Desired End State

At every window width from 800 px to 1600 px and in every combination of 7 timer states × 6 break states, the header is exactly one row (`--size-header`, 64 px high), with no horizontal overflow. The kitchen-sink page `kitchen-header.html` (served by `npm run dev`, not shipped) renders the real header in all 42 combinations at 800/1024/1280/1600 px, and its `window.measure()` reports every frame as one row with no overflow. The DS AppHeader card shows the new bar and its compression steps; a new Popover card exists; `AGENTS.md` names the one-row rule, the Popover pattern and the kitchen page.

The 7 timer states: loading, counter error, stopped, running, question START, question STOP, action error. The 6 break states: off, waiting ("Przerwa za 45 min"), waiting long ("Długa przerwa za 120 min"), paused until ("Przerwy wstrzymane do 14:30"), paused ("Przerwy wstrzymane"), on break ("Przerwa trwa").

### Key Discoveries:

- `@container` rules cannot style the container element itself, and custom properties cannot appear in container-query conditions: the header needs an inner row element, and the step thresholds are literal px in `AppHeader.css`.
- Width budget at 800 px in the narrowest step (estimate from measured slots): padding 40 + nav 285 (active "4 Moje zadania" 115 + 5 digits × 32 + 5 × 2) + 3 gaps × 12 + widest timer slot ~269 (error chip + retry) + short break ~106 + settings 40 ≈ 776 px → ~24 px spare. Measurement in Phase 4 is mandatory.
- `App.tsx:62-66` focuses `.dn-nav [data-view=…]` on digit shortcuts; the class and attribute must stay.
- The question's state (`pending`) is local to `WorkTimerHeader`, so the kitchen page opens questions by clicking the real START/STOP buttons; the question closes itself after 6 s (`CONFIRM_TIMEOUT_MS`, `WorkTimerHeader.tsx:9`).
- The 400 ms double-click guard (`WorkTimerHeader.tsx:11`) relied on "Anuluj" sitting in START/STOP's place; with the popover the second click of a double click lands on START/STOP itself, which must therefore close the open question (= cancel).

## What We're NOT Doing

- No sidebar (variants A1/A2 rejected) and no change to view layouts, `.container` or the views' `@media` rules.
- No new `Button` size or variant; no native `popover` attribute or CSS anchor positioning.
- No icons for views (digits stay the compressed form); no change to digit shortcuts 1–6.
- No change to timer or break logic, Rust, commands or settings; `breakIndicatorText` keeps its sentences (they become the accessible name).
- No reservation of the timer width while loading: the timer is right-aligned, so nothing left of it moves when it loads.
- No Playwright or screenshot test runner; the gate is the kitchen page plus screenshots.
- No other DS cards beyond AppHeader, Popover, Icon (pause) and the text-style token.

## Implementation Approach

Order per `/10x-ui`: environment/library → token values → the one view → states, then DS sync and guard. The kitchen page lands first (on the old layout) so every visual phase can screenshot the same frames and rerun `measure()`. The bar becomes `nowrap` with container-query steps on the header; everything wider than the slot budget (question, errors' detail) moves into the shared `Popover`, so the bar's width no longer depends on the timer's transient states.

## Critical Implementation Details

- **Width budget.** The narrowest step only fits because the brand is hidden, gaps drop to `--space-3`, "● REC"/"○ STOP" shrink to the dot (text stays for screen readers) and the break label is short. If Phase 4 measurement shows < 8 px spare in any 800 px frame, reduce the digit tabs' side padding to `--space-2` in the narrowest step before touching anything else.
- **Double click on START/STOP.** Clicking the anchor while its question is open closes the question; "TAK" keeps the 400 ms guard; Escape and the 6 s timeout still cancel; on close, focus returns to START/STOP; on open, focus goes to "Anuluj".
- **Action error popover.** It opens whenever `actionError` becomes non-null and is dismissible locally (Escape, click outside); dismissing does not clear `actionError` in `useWorkTimer`, it only hides that message until the next one.

## Phase 1: Environment and library

### Overview

Add the shared pieces the bar needs and the kitchen-sink page that every later phase uses as its gate. The kitchen page shows the current (wrapping) header, which is the baseline.

### Changes Required:

#### 1. Shared Popover

**File**: `src/components/Popover/Popover.tsx`, `src/components/Popover/Popover.css`, `src/components/index.ts`

**Intent**: A non-modal bubble under an anchor, used for the START/STOP question and the timer errors; the second overlay pattern next to the modal `Dialog`.

**Contract**: Props `open: boolean`, `onClose: () => void`, `tone?: "neutral" | "error"`, `role?` (`"group"` default, `"alert"` for errors), `"aria-labelledby"?`/`"aria-label"?`, `align?: "end" | "start"` (default `end`), `anchorRef?: RefObject<HTMLElement>` (clicks on the anchor do not count as "outside"), `children`. Renders nothing when closed. Positioned `absolute` at `top: calc(100% + var(--space-2h))` of the nearest `position: relative` ancestor (the caller wraps anchor + popover in one). Closes on Escape and on pointerdown outside itself and the anchor. Colours from tokens only (`--surface-raised`/`--line-strong` neutral, `--danger-bg`/`--danger-line`/`--danger-soft` error), radius `--radius-lg`, padding `--space-3`. Exported from `src/components/index.ts`.

#### 2. Pause icon

**File**: `src/components/Icon/Icon.tsx`

**Intent**: The break indicator needs a pause glyph next to the existing `clock`.

**Contract**: `IconName` gains `"pause"`; `PATHS.pause` = two vertical bars drawn on the same 24-unit grid and stroke style as the other icons.

#### 3. Kitchen-sink page

**File**: `kitchen-header.html` (repo root), `src/kitchen/main.tsx`, `src/kitchen/HeaderKitchen.tsx`, `src/kitchen/HeaderKitchen.css`

**Intent**: Render the real `AppHeader` with the real `WorkTimerHeader`, `BreakIndicator` and settings `Button` in every timer × break combination at 800/1024/1280/1600 px, without Tauri, so the gate cannot drift from the code.

**Contract**:
- Served by `npm run dev` at `/kitchen-header.html`; NOT added to `build.rollupOptions.input` in `vite.config.ts`, so it never ships. Imports the same global CSS as `src/main.tsx`.
- Each frame is a fixed-width block (`data-w`, `data-t`, `data-b` attributes) wrapping its own `WorkTimerContext.Provider`, `BreakStatusContext.Provider` and `SettingsDialogContext.Provider` with invented values (no `invoke`; `start`/`stop`/`retry` resolve without effect). Timer clock and break times are invented (e.g. 05:12:34, 14:30, "za 45 min" computed from `Date.now()`).
- Timer keys: `loading`, `error`, `stopped`, `running`, `questionStart`, `questionStop`, `actionError`. Break keys: `off`, `waiting`, `waitingLong`, `paused`, `pausedIndef`, `onBreak`. 4 widths × 42 = 168 frames, grouped by width.
- A toolbar button "Otwórz pytania" clicks the START/STOP button in every `questionStart`/`questionStop` frame (the question closes itself after 6 s; screenshot right after).
- A popover section shows `Popover` in both tones open, standalone.
- `window.measure()` returns one row per frame: `{ w, t, b, height, overflow }`, where `height` is the header's rendered height and `overflow` is `scrollWidth > clientWidth` of the bar row; plus a summary `{ oneRow: n/168, overflowing: [...] }`.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/`
- `dist/` after `npm run build` contains no `kitchen-header.html`

#### Manual Verification:

- `/kitchen-header.html` renders all 168 frames and `window.measure()` shows the old header's baseline: wrapping in most 1280 px frames (research: one row in about 16 of 42) and in every 800 px frame; the numbers are recorded in the phase report as the before-state
- Both Popover tones render with token colours and close on Escape and on click outside

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 2: Token values

### Overview

Replace the header's literal type and spacing values with tokens and text styles (charge 3), so later phases build on tokens only.

### Changes Required:

#### 1. Small mono text style

**File**: `src/styles/tokens.css`

**Intent**: The nav key digit and the REC/STOP label share an 11px/16px regular mono style that has no text style today (`.chip` is the same size but bold).

**Contract**: New text style class `.kbd` next to `.code` in the text-styles block: mono family (joins the shared family selector), 11px, line-height 16px, weight 400. Recorded in the DS `tokens.json` in Phase 5.

#### 2. Header files read tokens

**File**: `src/components/AppHeader/AppHeader.tsx`, `AppHeader.css`, `src/worktime/WorkTimerHeader.tsx`, `WorkTimerHeader.css`

**Intent**: One definition of each value.

**Contract**: The brand span uses `className="brand"` and `.dn-brand` loses its font/colour declarations (keeps only layout, if any); `.dn-nav-key` and `.dn-rec` use the `.kbd` text style (class in markup) and keep only colour; the question text uses `.code`; `.dn-timer` gap becomes `var(--space-2) var(--space-3)`. `480px` is removed in Phase 3 with the flex change. No visual change beyond the 2 px gap.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/`
- No colour literals in header files: `grep -nE '#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(|oklch\(' src/components/AppHeader/*.css src/worktime/WorkTimerHeader.css src/breaks/BreakIndicator.css` prints nothing
- No `font-size` literal left in `AppHeader.css` and `WorkTimerHeader.css`: `grep -n 'font-size' src/components/AppHeader/AppHeader.css src/worktime/WorkTimerHeader.css` prints nothing

#### Manual Verification:

- Kitchen page at 1280 px: brand, nav keys, REC label and question text look as before (screenshot before/after)

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 3: The one view — one bar

### Overview

Make the bar a single non-wrapping row with three compression steps, and move the break indicator onto the shared `Button` with a short label (charges 1 and 4). Timer question and errors are still inline after this phase; Phase 4 moves them.

### Changes Required:

#### 1. Bar structure and compression steps

**File**: `src/components/AppHeader/AppHeader.tsx`, `AppHeader.css`

**Intent**: Nothing wraps; narrower bars shed text in fixed steps instead of growing a second row.

**Contract**:
- `<header class="dn-header">` is the container (`container: dn-header / inline-size`, keeps sticky, border, background); a new inner `.dn-header-bar` holds the slots in one `flex-wrap: nowrap` row, `min-height: var(--size-header)`, padding `0 var(--space-5)`, gap `var(--space-6)`.
- `.dn-nav` is `nowrap`, `flex: none`; each tab renders its key (`.dn-nav-key`) and its label in a `.dn-nav-label` span, and always carries `aria-label` = label and `title` = label. `data-view`, `aria-current`, `aria-keyshortcuts` stay.
- Steps (thresholds are bar widths, tuned by measurement in Phase 4; starting values): **wide** ≥ 1200 px — brand + full labels; **middle** 900–1199 px — non-active tabs hide `.dn-nav-label` and show the key in the `.code`-sized mono digit (~32 px wide), the active tab keeps key + label; **narrow** < 900 px — middle step plus brand hidden, bar gap `var(--space-3)`, and `.dn-header-bar` exposes a hook the timer uses to shrink REC/STOP to the dot.
- A comment above the container rules names why the thresholds are literals (container-query conditions cannot read custom properties).

#### 2. Timer slot in the bar

**File**: `src/worktime/WorkTimerHeader.tsx`, `WorkTimerHeader.css`

**Intent**: The timer never wraps internally and follows the narrow step.

**Contract**: `.dn-timer` is `nowrap`, keeps `margin-left: auto`. The REC/STOP word sits in its own span; in the narrow step (`@container dn-header (width < 900px)`) that span is visually hidden with the existing `.dn-sr-only` technique, so the dot stays and the screen-reader text stays.

#### 3. Short break indicator on Button

**File**: `src/breaks/BreakIndicator.tsx`, `src/breaks/BreakIndicator.css` (deleted)

**Intent**: A fixed narrow label at every width, built from the shared button (charge 4).

**Contract**:
- New pure function `breakIndicatorShort(status, nowMs): { icon: "clock" | "pause"; text: string } | null` beside `breakIndicatorText`: waiting with `nextAtMs` → `clock`, `"N min"` or `"<1 min"` (long and short break alike); waiting without `nextAtMs` → `clock`, `""`; paused with `pausedUntilMs` → `pause`, `"do HH:MM"`; paused without → `pause`, `"pauza"`; on break → `pause`, `"przerwa"`; off → `null`.
- Rendered as `<Button variant="quiet" size="sm" icon={…} aria-label={breakIndicatorText(…)} title={breakIndicatorText(…)} aria-haspopup="dialog">` with the short text in a `.code`-styled span; `PauseBreaksDialog` wiring unchanged. `BreakIndicator.css` is removed (and its import).

#### 4. App wiring

**File**: `src/App.tsx`

**Intent**: No functional change; confirm the shortcut focus selector still matches.

**Contract**: `.dn-nav [data-view=…]` still resolves; `VIEWS` labels unchanged.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/`
- `src/breaks/BreakIndicator.css` no longer exists and nothing imports it
- Header literal scan: `grep -nE '[0-9]+px' src/components/AppHeader/AppHeader.css src/worktime/WorkTimerHeader.css` lists only `1px` borders and the container-query thresholds

#### Manual Verification:

- Kitchen page: stopped/running/loading × all 6 break states are one row at 800, 1024, 1280 and 1600 px (`measure()`), with full labels at 1280 and 1600, digits plus the active label at 1024, no brand and dot-only REC at 800
- Screenshots of the kitchen page at 1280 and 800 px attached to the phase report
- In `npm run tauri dev` (back up the database first): digit shortcuts 1–6 still switch views and focus the tab; hovering a digit tab shows its name; the break indicator opens the pause dialog

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 4: States

### Overview

Move the wide transient timer states into `Popover`, show the counter error as a chip with retry, and prove the 7-state matrix and the 42-combination one-row rule on the kitchen page.

### Changes Required:

#### 1. START/STOP question in a popover

**File**: `src/worktime/WorkTimerHeader.tsx`, `WorkTimerHeader.css`

**Intent**: The question no longer widens the bar.

**Contract**: START/STOP stays in the bar while the question is open, with `aria-expanded` and `aria-controls` pointing at the popover; the popover (`tone="neutral"`, `role="group"`, labelled by the question text) holds the question line and `[TAK, START|STOP] [Anuluj]`. Behaviour per *Critical Implementation Details*: anchor click closes (cancel), 400 ms guard on TAK, Escape and 6 s timeout cancel, focus to "Anuluj" on open and back to START/STOP on close. `.dn-timer-confirm` inline layout is removed.

#### 2. Action error in a popover

**File**: `src/worktime/WorkTimerHeader.tsx`, `WorkTimerHeader.css`

**Intent**: A failed START/STOP is visible at once without widening the bar.

**Contract**: When `actionError` is non-null, a `tone="error"`, `role="alert"` popover under START/STOP shows it; Escape or click outside hides it locally until `actionError` changes. `.dn-timer-action-error` is removed.

#### 3. Counter error as chip + retry

**File**: `src/worktime/WorkTimerHeader.tsx`, `WorkTimerHeader.css`

**Intent**: The failure stays in the bar with one-click retry; the long message moves to a popover.

**Contract**: In `timer.state === "error"` the slot renders a `Button` (`variant="quiet"`, `size="sm"`, `icon="alert-triangle"`, danger colours through a `.dn-timer-fault` modifier using `--danger*` tokens) with text "Czas pracy niedostępny" and `aria-expanded`, then an icon-only `Button` (`icon="refresh"`, `aria-label="Spróbuj ponownie"`) calling `retry`. A visually hidden `role="alert"` span announces "Czas pracy niedostępny" when the error appears. Clicking the chip toggles a `tone="error"` popover with the full message and the "ostatnio OK HH:MM" suffix (as today), plus a "Spróbuj ponownie" button. The full-width `Notice` and `.dn-timer-error` are removed.

#### 4. Kitchen page: states and measurement

**File**: `src/kitchen/HeaderKitchen.tsx`

**Intent**: The gate covers the new states.

**Contract**: Error and action-error frames show their popovers (action error open by default; counter error frame has a "Rozwiń błędy" toolbar button that opens every chip popover). `measure()` unchanged.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/`
- Colour-literal scan from Phase 2 still prints nothing; `grep -n 'dn-timer-confirm\b\|dn-timer-action-error\|dn-timer-error' src` prints nothing

#### Manual Verification:

- `window.measure()` on the kitchen page: `oneRow` = 168/168 and `overflowing` empty, including questions opened via "Otwórz pytania"; the smallest spare width at 800 px is recorded in the phase report and is ≥ 8 px (otherwise apply the lever from *Critical Implementation Details* and re-measure)
- 7-state matrix on the kitchen page and in the app, each cell shown or N/A with reason:
  - default — bar from tokens and shared components only (scan above)
  - hover — tabs, START/STOP, break indicator, error chip, settings change colour from tokens
  - focus-visible — keyboard focus visible on every tab, START/STOP, TAK/Anuluj, chip, retry, break indicator, settings
  - disabled — START/STOP and TAK while `busy` look and behave disabled and stay readable
  - error — counter error chip + retry + popover; action error popover; both use the danger tokens and carry text, not colour alone
  - empty — N/A: the header always has the nav; break indicator "off" renders nothing by design (`BreakIndicator.tsx:40-43`)
  - loading — "Czas pracy: wczytywanie…" in the timer slot; nothing left of it moves when it resolves
- Double click on START/STOP in the app opens and closes the question without starting/stopping work; Escape, the 6 s timeout and click outside close it; focus returns to START/STOP
- Screenshots at 1280 and 800 px with the question open, the action error open and the counter error popover open, attached to the phase report

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 5: DS sync and guard

### Overview

Bring the design-system artifact in line with the new bar (charge 2) and leave rules so the next agent keeps the one-row contract.

### Changes Required:

#### 1. Design-system artifact

**File**: artifact https://claude.ai/artifact/RAuK11sMerfzyBMr2gkiYY (working copy in the scratchpad per `context/archive/2026-11-24-design-system-artifact-sync/plan.md:92-94`, publish per `:354-363`)

**Intent**: The DS shows and describes what the code does.

**Contract**: Read the live artifact first and work from that version. Update:
- `project/components/AppHeader/README.md` — one row, never wraps; the three steps and their thresholds; break indicator (short label, full sentence as name) and settings slots; question and errors in `Popover`; the "zawija się na wąskim oknie" sentence removed.
- `project/components/AppHeader/preview.html` — the bar at 1280, 1024 and 800 px; running + waiting, question open, action error, counter error chip, paused break.
- New `project/components/Popover/README.md` + `preview.html` (neutral and error tones).
- `project/components/bundle.js` / `bundle.css` — AppHeader, Popover and Icon (`pause`) sections; `project/components/index.d.ts` — `PopoverProps`, `IconName` with `pause`.
- `project/tokens.json` — the `.kbd` text style.
- Root `project/README.md` — navigation rule (one row, Popover as the non-modal pattern).
- `project/design-system.json` last, with `lastChange` 2026-11-30 (or the actual date).

#### 2. Agent rules

**File**: `AGENTS.md`

**Intent**: Replace the stale header description and leave the UI guard.

**Contract**: Line 33 ("renders a fixed header (the work-time counter, always visible)") becomes a one-row header bar that never wraps from 800 px, with the work-time counter always visible. The "Modals" bullet adds `Popover` (`src/components/Popover/`) as the one non-modal bubble pattern. A short UI bullet under Frontend Conventions: check `src/components/` before adding a control; header slots must fit the one-row budget — anything wider goes into a `Popover`; header container-query thresholds are the only px literals allowed in header CSS; `kitchen-header.html` (`npm run dev`) is the header's visual gate and `window.measure()` must report 168/168 one row after any header change.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/`
- `grep -n "fixed header" AGENTS.md` prints nothing; `grep -n "kitchen-header.html" AGENTS.md` prints one line

#### Manual Verification:

- The published DS shows the new AppHeader card (three widths) and the Popover card; the index lists Popover and `lastChange` is updated
- `npm run tauri build -- --debug --no-bundle`: the built app's DevTools console shows no CSP violation with the question popover open and the counter error chip shown

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Testing Strategy

### Unit Tests:

- None added: the UI has no test runner (`AGENTS.md` Testing). `breakIndicatorShort` is a pure function checked through the kitchen page's six break frames.

### Integration Tests:

- `cargo test` stays green (no Rust change).

### Manual Testing Steps:

1. `npm run dev`, open `/kitchen-header.html`, click "Otwórz pytania", run `window.measure()`: 168/168 one row, no overflow.
2. Screenshot the 1280 and 800 px groups with questions and error popovers open.
3. `npm run tauri dev` (database backed up first), resize the window from 1600 to 800 px with the timer running and breaks paused until a time: the bar never grows a second row and content never jumps.
4. Click START, then STOP, each confirmed with TAK; double-click START: no entry is created.
5. Keyboard only: Tab through the bar, digits 1–6, Escape on an open question.

## Performance Considerations

None beyond existing: container queries and one absolute popover add no measurable cost.

## Migration Notes

None (no data). The baseline harness `measure/header-widths.html` stays in the change folder as the before-measurement; the kitchen page supersedes it.

## References

- Research: `context/changes/app-nav-layout/research.md`
- Mockup (variant B at 1280 and 800 px): https://claude.ai/artifact/6ApPeDduM9sJuKe3e1XbQP
- DS sync procedure: `context/archive/2026-11-24-design-system-artifact-sync/plan.md:92-94`, `:354-363`
- Reversed decision (wrapping at 800 px): `context/archive/2026-11-23-konsola-design-system/plan.md:470`
- PRD timer always visible at the top: `context/foundation/prd.md:106`, `:153`
- Charges → phases: 1 (wrapping architecture) → Phases 3–4; 2 (DS/AGENTS drift) → Phase 5; 3 (literals) → Phase 2 (+ `480px` in Phase 3); 4 (hand-rolled break button) → Phase 3. None deferred.

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: Environment and library

#### Automated

- [x] 1.1 `npm run lint`, `npm run format:check` and `npm run build` pass — 783ad88
- [x] 1.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/` — 783ad88
- [x] 1.3 `dist/` after `npm run build` contains no `kitchen-header.html` — 783ad88

#### Manual

- [x] 1.4 Kitchen page renders 168 frames and `measure()` reproduces the baseline — 783ad88
- [ ] 1.5 Both Popover tones render with token colours and close on Escape and click outside

### Phase 2: Token values

#### Automated

- [x] 2.1 `npm run lint`, `npm run format:check` and `npm run build` pass — 6209362
- [x] 2.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/` — 6209362
- [x] 2.3 No colour literals in header files — 6209362
- [x] 2.4 No `font-size` literal left in `AppHeader.css` and `WorkTimerHeader.css` — 6209362

#### Manual

- [x] 2.5 Kitchen page at 1280 px looks as before (screenshot before/after) — 6209362

### Phase 3: The one view — one bar

#### Automated

- [x] 3.1 `npm run lint`, `npm run format:check` and `npm run build` pass — 3b9324e
- [x] 3.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/` — 3b9324e
- [x] 3.3 `BreakIndicator.css` removed and not imported — 3b9324e
- [x] 3.4 Header px scan lists only `1px` borders and container thresholds — 3b9324e

#### Manual

- [x] 3.5 Resting timer states × 6 break states one row at all four widths with the right step — 3b9324e
- [x] 3.6 Screenshots at 1280 and 800 px attached — 3b9324e
- [ ] 3.7 Shortcuts, digit-tab names on hover and the pause dialog work in the app

### Phase 4: States

#### Automated

- [x] 4.1 `npm run lint`, `npm run format:check` and `npm run build` pass — 485f637
- [x] 4.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/` — 485f637
- [x] 4.3 Colour scan clean and old inline timer classes gone — 485f637

#### Manual

- [x] 4.4 `measure()` 168/168 one row, no overflow, spare at 800 px ≥ 8 px recorded — 485f637
- [ ] 4.5 7-state matrix shown or N/A with reason
- [ ] 4.6 Double click, Escape, timeout and click outside close the question; focus returns
- [x] 4.7 Screenshots with question and error popovers attached — 485f637

### Phase 5: DS sync and guard

#### Automated

- [x] 5.1 `npm run lint`, `npm run format:check` and `npm run build` pass — 048ebc9
- [x] 5.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass in `src-tauri/` — 048ebc9
- [x] 5.3 `AGENTS.md` has no "fixed header" and names `kitchen-header.html` — 048ebc9

#### Manual

- [x] 5.4 Published DS shows the new AppHeader and Popover cards and updated index — 048ebc9
- [ ] 5.5 Built debug app shows no CSP violation with popovers open
