<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: App nav layout (one bar, no wrapping)

- **Plan**: context/changes/app-nav-layout/plan.md
- **Scope**: Full plan (develop..HEAD); every Automated row is checked, the Manual rows are still pending
- **Reviewed phases**: 1, 2, 3, 4, 5
- **Date**: 2026-11-30
- **Verdict**: NEEDS ATTENTION
- **Findings**: 0 critical, 2 warnings, 7 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | PASS |
| Scope Discipline | PASS |
| Safety & Quality | WARNING |
| Architecture | PASS |
| Pattern Consistency | PASS |
| Success Criteria | WARNING |

Automated checks rerun on HEAD: lint, format:check, build, cargo fmt, clippy, cargo test (1203 passed, 0 failed), no `kitchen-header.html` in `dist/`, and the plan's scans all pass.

## Findings

### F1 — A dropped START/STOP question comes back and takes focus

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/worktime/WorkTimerHeader.tsx:36-53
- **Detail**: When the counter changes elsewhere (tray START/STOP, or error then recovery), `pending` becomes null but `asked` is kept, and the 6 s timeout is cleared. When the counter returns to the matching state, the question reappears, moves focus to "Anuluj" (even out of a text field), and its old timestamp already passes the 400 ms guard. The logic was already on develop; the branch keeps it. Reproduced by the reviewer in the browser.
- **Fix**: Forget the request once it no longer fits (`if (asked && !pending) setPending(null)` in render).
- **Decision**: FIXED

### F2 — No spare width just above the 900 px step

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src/components/AppHeader/AppHeader.css:81
- **Detail**: At a 900 px header with "Moje zadania" active, counter stopped and breaks "do 14:30", the spare width is -0.13 px (3.7 px with "Do zrobienia" active). The kitchen page measures only 800/1024/1280/1600, so any slightly wider text overflows between 900 and 1000 px and still passes 168/168.
- **Fix A ⭐ Recommended**: Use `gap: var(--space-4)` in the middle step.
  - Strength: Frees about 24 px at the tight spot; thresholds and their documentation stay.
  - Tradeoff: Slightly tighter slots from 900 to 1199 px; the design-system `bundle.css` copy needs the same line and a republish.
  - Confidence: HIGH — three gaps of 24 px become 16 px.
  - Blind spot: Windows text scaling was not checked.
- **Fix B**: Raise the narrow threshold to about 920 px (both CSS files).
  - Strength: No visual change above the threshold.
  - Tradeoff: Thresholds are repeated in the DS README and cards, which would all need updating.
  - Confidence: MEDIUM — the margin gained depends on the chosen value.
  - Blind spot: Same as Fix A.
- **Decision**: FIXED via Fix A (900 px: -0.13 → 31.88 px free; the design-system copy is updated, not published)

### F3 — Focus is lost when a counter retry succeeds

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/worktime/WorkTimerHeader.tsx:89-140
- **Detail**: The error tree unmounts with the focused "Spróbuj ponownie", so focus falls to `body`. Reproduced by the reviewer. The old `Notice` retry behaved the same way.
- **Fix**: On the change from error to loaded, move focus to START/STOP if it is on `body` after a retry.
- **Decision**: FIXED

### F4 — Escape meant for a dialog or MultiSelect also closes header bubbles

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/components/Popover/Popover.tsx:40
- **Detail**: The window listener ignores `defaultPrevented` and focus location, so closing Settings by keyboard also dismisses an open error bubble. Inferred from reading.
- **Fix**: Ignore Escape when `defaultPrevented` is set or the target is inside an open `dialog`.
- **Decision**: FIXED for dialogs and handled Escape; Escape inside a MultiSelect still closes header bubbles (its handler does not call preventDefault)

### F5 — Cancelling a question brings the old action error back and announces it again

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/worktime/WorkTimerHeader.tsx:202
- **Detail**: Opening the question only hides the error; after "Anuluj", Escape or 6 s the `role="alert"` bubble mounts again. Reproduced by the reviewer.
- **Fix**: Mark the error dismissed when the question opens.
- **Decision**: FIXED

### F6 — Visible labels missing from accessible names

- **Severity**: 👁 OBSERVATION
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src/breaks/BreakIndicator.tsx:74, src/components/AppHeader/AppHeader.tsx:25
- **Detail**: Visible "pauza" is not part of the name "Przerwy wstrzymane"; digit-only tabs are named by the label without the digit (WCAG 2.5.3). The plan specified these names.
- **Fix**: Change the short text to "wstrzymane" if it fits the width budget; accept the tab names as they are (`aria-keyshortcuts` carries the digit).
- **Decision**: SKIPPED — "wstrzymane" does not fit the width budget (-3.27 px at a 1200 px header), so "pauza" stays; tab names left as planned

### F7 — Popover does not wrap long words

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/components/Popover/Popover.css:2
- **Detail**: `Notice`, which it replaced, sets `overflow-wrap: anywhere`; a long unbroken word would run past the 360 px bubble. Inferred from reading.
- **Fix**: Add `overflow-wrap: anywhere` to `.dn-popover`.
- **Decision**: FIXED

### F8 — Stale comments and one missing line in the brand book

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src/components/Notice/Notice.tsx:27, src/components/AppHeader/AppHeader.tsx:8
- **Detail**: `Notice.compact` still says "in the header"; `AppHeader.children` still says it holds only the counter (copied into the DS `index.d.ts`); the DS README "Typografia" number styles omit `kbd`.
- **Fix**: Update the two comments, `index.d.ts` and the DS README.
- **Decision**: FIXED (design-system copy updated, not published)

### F9 — Manual rows pending and measurements not recorded in the repo

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Success Criteria
- **Location**: context/changes/app-nav-layout/plan.md (Progress)
- **Detail**: `change.md` said `implemented` with all 12 Manual rows open. The plan asks for the 168/168 result and the 800 px spare width (measured: 51 px) to be recorded; they exist only in the session transcript. In-app checks (3.7, 4.6, 5.5) were never run.
- **Fix**: Record the measurements in the change folder and run the in-app checks before archiving.
- **Decision**: PARTLY FIXED — measurements recorded in measure/results.md; the in-app checks are still pending
