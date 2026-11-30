# App nav layout (one bar, no wrapping) — Plan Brief

> Full plan: `context/changes/app-nav-layout/plan.md`
> Research: `context/changes/app-nav-layout/research.md`

## What & Why

The app header wraps into a second row in 26 of 42 states at the default 1280 px window and in every state at 800 px, so content jumps when START/STOP is clicked or the break state changes. This plan makes the header one bar that never wraps from 800 px up (variant B, chosen after the mockup) and brings the design system and `AGENTS.md` back in line with the code.

## Starting Point

`AppHeader` is a sticky `flex-wrap` row holding the brand, six tabs and a slot with the work timer, the break indicator and the settings button. The timer shows its START/STOP question and its errors inline (up to 711 px wide), and the break indicator is a hand-rolled button with a sentence up to 212 px wide. The DS card describes wrapping as intended.

## Desired End State

In all 7 timer states × 6 break states, at 800, 1024, 1280 and 1600 px, the header is one 64 px row with no overflow. Narrower bars switch to digit tabs (the active tab keeps its name), then also drop the brand and the REC word. The question and error details open in a bubble under the bar. A dev-only kitchen page renders the real header in all 168 combinations and measures them. The DS shows the new bar and a new Popover card.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) | Source |
| --- | --- | --- | --- |
| Layout variant | One top bar (B), no sidebar | Keeps content width and the views' layouts unchanged | Research |
| Bubble for question/errors | New shared `Popover`, `position: absolute`, non-modal | No browser-feature or CSP dependency; one pattern, gets a DS card | Plan |
| Counter error | Danger chip "Czas pracy niedostępny" + icon retry; details in popover | Failure stays visible with one-click retry | Plan |
| Action error | Popover opens by itself under START/STOP | A failed STOP is seen at once without widening the bar | Plan |
| Tab compression | 3 steps: full → digits + active name → also no brand, REC dot only | Matches the chosen mockup, ~24 px spare at 800 px | Plan |
| Responsive mechanism | `@container` on the header, literal thresholds | DS preview frames show the steps; queries cannot read custom properties | Plan |
| Break indicator | Always short (icon + `N min` / `do HH:MM` / `pauza` / `przerwa`) on `Button quiet sm`; full sentence as name | Fixed narrow width; closes the hand-rolled-button charge without a new size | Plan |
| Visual gate | Dev page `kitchen-header.html` with the real components on invented context values + `measure()` | Cannot drift from code; reruns after any header change | Plan |
| Loading width | Not reserved | Timer is right-aligned, nothing left of it moves | Plan |

## Scope

**In scope:**
- `AppHeader`, `WorkTimerHeader`, `BreakIndicator`, new `Popover`, `pause` icon, `.kbd` text style
- Dev kitchen page and its measurement
- DS artifact: AppHeader, Popover, Icon, tokens, root README, index
- `AGENTS.md:33`, the Modals bullet and a UI rule

**Out of scope:**
- Sidebar, view layouts, `@media` rules in views
- New `Button` sizes or variants, native `popover`, CSS anchor positioning, view icons
- Timer or break logic, Rust, settings
- Playwright or screenshot runner

## Architecture / Approach

`<header class="dn-header">` becomes a size container. An inner `.dn-header-bar` lays the slots out in one `nowrap` row. Container rules at about 1200 and 900 px hide tab labels, the brand and the REC word, and narrow the gap. Everything wider than its slot budget lives in a `Popover` absolutely positioned under its anchor inside the sticky header, so the bar's width no longer depends on transient states. The kitchen page wraps each frame in its own `WorkTimerContext`, `BreakStatusContext` and `SettingsDialogContext` providers.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. Environment and library | `Popover`, `pause` icon, kitchen page with `measure()` (baseline) | Fake contexts drifting from real types |
| 2. Token values | Header literals → `.brand`, `.kbd`, `.code`, `--space-3` | Small visual shifts (2 px gap) |
| 3. The one view — one bar | `nowrap` bar, 3 container steps, short break indicator on `Button` | Digit tabs are less readable |
| 4. States | Question, action error and counter error in `Popover`/chip; 7-state matrix; 168/168 one row | Thin spare width at 800 px |
| 5. DS sync and guard | DS cards and index synced; `AGENTS.md` rules | Artifact version conflict on publish |

**Prerequisites:** Vite dev server on port 1420 free; back up the app database before `tauri dev` runs; DS artifact editable.
**Estimated effort:** ~3 sessions across 5 phases (Phases 1–2 small, 3–4 the bulk, 5 a DS publish round).

## Open Risks & Assumptions

- The 800 px budget is an estimate (~24 px spare). Phase 4 measures it. The fallback lever is narrower digit-tab padding.
- Double click on START/STOP: the second click now lands on the anchor and must cancel. Covered by a manual check.
- Questions close after 6 s, so kitchen screenshots must be taken right after "Otwórz pytania".

## Success Criteria (Summary)

- At any window width from 800 px, the header stays one row in every timer and break state, and content never jumps on START/STOP.
- Every control in the bar has a visible focus state and an accessible name. Errors stay visible and can be retried.
- The DS and `AGENTS.md` describe the one-row bar, the Popover pattern and the kitchen gate.
