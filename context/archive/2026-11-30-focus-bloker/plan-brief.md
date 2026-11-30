# Break rhythm (Stretchly-style micro and long breaks) — Plan Brief

> Full plan: `context/changes/focus-bloker/plan.md`

## What & Why

The app should set a rhythm of breaks during work, closer to Stretchly than to pomodoro: short micro breaks on a fixed interval and a longer break every few micro breaks. The work timer already says when the user is working, but nothing reminds them to look away, stand up or walk. Toasts alone are easy to ignore and in this app cannot carry buttons.

## Starting Point

The app has a work timer (START/STOP from the header and the tray), a reminder thread with pure, unit-tested rules (`work_reminders.rs` + `work_time/reminders.rs`), plain Windows toasts, one window (`main`), seven settings sections and today's event log. The PRD and the roadmap park "przerwy i pomodoro" as considered but unbuilt.

## Desired End State

While the timer runs on a working day, a break window appears every 20 min (configurable) with a countdown and a break idea. Every 3rd break is a 5-minute long break. The window can be postponed once or skipped, and it closes by itself with a chime. A 10 s toast warns before each break. The user can pause breaks for 30 min / 1 h / 2 h from the tray or the header, where "Przerwa za N min" is always visible. Time away from the keyboard counts as a break. Done and skipped breaks show in the event log and as today's count in "Czas pracy". A new settings tab "Przerwy" sets the rhythm.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) |
| --- | --- | --- |
| Break form | Small always-on-top break window + 10 s heads-up toast | Toasts have no buttons here; a window gives Stretchly's countdown and Postpone/Skip. |
| When it runs | Only while the work timer runs, on Workday/HalfDayOff | START already means "I'm working"; no extra switch to remember. |
| Rhythm model | Micro every X min; every Nth break is long (20 min / 20 s, every 3rd = 5 min) | Stretchly's model: one clock, breaks never collide. |
| Strictness | Postpone once (5 min) or skip; both counted, never blocked | Keeps meetings workable; habits show up in the counts. |
| "Not now" | Timed pause 30 min / 1 h / 2 h from tray and header; resumes with a fresh cycle | One click from anywhere, and it cannot be forgotten. |
| Idle | ≥ 2 min idle restarts the countdown; ≥ long-break length resets the cycle; sleep counts as idle | No pointless break right after returning; 2 min (not 20 s) so reading code doesn't reset it. |
| Records | Four event-log kinds + "Przerwy dziś: X zrobione · Y pominięte" | Measures whether breaks are taken, not skipped. |
| Break end | Auto-close with the Windows system chime | Zero clicks for a done break, and you hear when to return. |
| Scope | No pomodoro focus block, no distraction blocker | The background rhythm is what was asked; both stay parked. |
| Window setup | Static hidden, non-focusable window `break` in `tauri.conf.json`, its own `break.html` entry and capability (plugin event permissions only) | No window creation from threads; it never steals keystrokes; CSP unchanged. App commands are open to every local window anyway (no app manifest). |
| Effect ordering | One `BreakEngine::dispatch` behind an `effects` mutex; tray and Alt+F4 call it via `spawn_blocking` | The thread, commands, tray and window can't interleave show/hide, and the main thread never writes to the store. |
| State | In memory (cycle, pause); no new table | Only the done/skipped records need to persist, and they go to the event log. |

## Scope

**In scope:**

- the pure Rust break state machine and the `breaks` settings block;
- the scheduler thread with the Windows idle source and chime;
- the commands and the `breaks-changed` event;
- migration v17 (event kinds and source `breaks`) and the health source "Przerwy";
- the break window;
- the settings tab "Przerwy";
- the header indicator and pause dialog, the tray submenu and today's count;
- AGENTS.md, README and PRD/roadmap notes.

**Out of scope:**

- pomodoro / focus block and the distraction blocker;
- a fullscreen or per-monitor overlay;
- persisting the cycle or pause across restarts, and statistics beyond today;
- toast buttons and changes to `notices`;
- strict mode, configurable idle thresholds or heads-up lead, custom sounds.

## Architecture / Approach

`breaks/rules.rs` holds a pure `step(machine, input, now, settings) -> Vec<Effect>`. Its inputs are a tick (timer running, workday, idle), postpone, skip, pause, resume and a settings reload. Its effects are heads-up, show, hide, chime, record and changed. A managed `BreakEngine` (mutex + wake channel) is shared by a "breaks" thread and the commands. The thread sleeps until the next deadline (at most 15 s) and is woken by START/STOP, a settings save and actions. Effects run outside the lock: an event-log write, show/hide of the static `break` window, a toast, `MessageBeep`, emitting `breaks-changed` and a tray refresh. The break window and the main UI read `break_status` and listen to `breaks-changed`; they only display and send actions.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. Break rules and settings block | Unit-tested state machine + validated `breaks` block | Getting the edge rules (idle, postpone, eligibility) right before anything is visible |
| 2. Scheduler, idle and records | Live rhythm (logged), commands, migration v17, "Przerwy" health source | Lock discipline (store vs engine) and the `SourceId` three-place rule |
| 3. Break window | Visible window with countdown, idea, Postpone/Skip, chime, Alt+F4 = skip | Focus/keyboard behaviour of an always-on-top window; CSP in a built app |
| 4. Settings section "Przerwy" | Eighth settings tab, live apply | Touching many section arms consistently |
| 5. Header, pause, tray and docs | Indicator + pause dialog, tray submenu, today's count, docs | Tray item updates from the scheduler thread |

**Prerequisites:** A clean `develop`, a DB backup before the first dev run with v17, and a workday (or a non-day-off date) for manual tests.
**Estimated effort:** About 4–6 sessions across 5 phases. Phases 1–2 are mostly Rust with tests; phases 3–5 are UI and manual checks.

## Open Risks & Assumptions

- `windows-sys 0.61` feature paths for `GetLastInputInfo`, `GetTickCount` and `MessageBeep` must be confirmed on docs.rs.
- Showing an always-on-top window may activate it on Windows.
  - The plan uses `focusable: false`, which tauri 2.12.7 supports.
  - Keys stay inert as a fallback (`tabIndex=-1`, no handlers).
  - Still to confirm manually: the buttons remain clickable.
- Breaks are **on by default** after the update (an absent block = defaults). This is intended, but it is a behaviour change on the first run.
- Watching a video without input counts as idle and postpones breaks, which is accepted.

## Success Criteria (Summary)

- During a normal workday with the timer running, breaks arrive at the configured rhythm and can be postponed, skipped or paused without opening the main window.
- Coming back from lunch or sleep never triggers an immediate break.
- At the end of the day, "Czas pracy" and the event log show how many breaks were done versus skipped.
