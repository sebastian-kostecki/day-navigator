<!-- PLAN-REVIEW-REPORT -->
# Plan Review: Mailbox rules ("Poczta")

- **Plan**: context/changes/email-management/plan.md
- **Mode**: Deep
- **Date**: 2026-12-01
- **Verdict**: REVISE → SOUND after fixes
- **Findings**: 0 critical, 7 warnings, 3 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| End-State Alignment | PASS |
| Lean Execution | PASS |
| Architectural Fitness | WARNING |
| Blind Spots | WARNING |
| Plan Completeness | WARNING |

## Grounding
13/13 paths ✓, 6/6 symbols ✓, brief↔plan ✓, Progress↔Phases 27/27 ✓

## Findings

### F1 — The plan contradicts itself on whether saving starts a run

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Completeness
- **Location**: Phase 1 §5 vs Phase 3 §2
- **Detail**: Phase 1 had the `mail` arm of `apply_saved` wake the worker; Phase 3 says a save never triggers a run.
- **Fix**: Phase 1 arm emits the event only; never wakes the worker.
- **Decision**: FIXED

### F2 — Saving from outside the dialog has no reusable flow, and several TS spots need `mail`

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Architectural Fitness
- **Location**: Phase 1 §5, Phase 4 §2
- **Detail**: `settings_view` returns all sections; the Conflict/InvalidOnDisk/replaceInvalid flow lives only in useSettings.ts:201-245; `LABELS`, `allFresh` and `FIELD_VALUES` fail tsc without `mail`; `openAt` would accept "mail"; `check_block` falls back to `_ => Ok(())`.
- **Fix A ⭐ Recommended**: Extract `useSectionSave` (Phase 4 §2a), add `DialogSectionId`, name the TS spots and the explicit `check_block` arm.
- **Fix B**: Separate minimal flow in useMail.
- **Decision**: FIXED (Fix A)

### F3 — `path` in FieldError has no stated semantics

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Completeness
- **Location**: Phase 1 §3
- **Detail**: Adding the field is safe, but the split between `field`, `path` and `index` was undefined.
- **Fix**: `field` = static key, `path` = [mailbox, rule], `index` = None; update the doc comment; the view maps by (field, path).
- **Decision**: FIXED

### F4 — Criterion 3.2 tests something the repo can't test

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Phase 3 §2, Progress 3.2
- **Detail**: There is no mock Tauri runtime and commands are not unit-tested.
- **Fix**: 3.2 is now code review plus the existing `AlreadyRunning` domain test; the real check stays in manual 3.6.
- **Decision**: FIXED

### F5 — The "Poczta" health source has unenforced touch points and a new hiding rule

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Architectural Fitness
- **Location**: Phase 3 §3–4
- **Detail**: `events::source_from_key` is not compiler-enforced (a missing entry makes the event `Damaged` and fails `list_today`); `short_reason` falls back to a generic reason; "absent when not configured" had no precedent.
- **Fix A ⭐ Recommended**: The GitHub pattern (`NotConfigured`; `Starting` → absent) plus an explicit list of touch points.
- **Fix B**: A new "hide when not configured" rule.
- **Decision**: FIXED (Fix A)

### F6 — Events: render file not named, and the AGENTS.md change comes too late

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Completeness
- **Location**: Phase 3 §3, Phase 4 §4
- **Detail**: The exhaustive switch is in src/todo/EventLogPanel.tsx; the AGENTS.md event-log wording sat in Phase 4 while the code lands in Phase 3.
- **Fix**: Phase 3 names the TS files and carries the AGENTS.md wording.
- **Decision**: FIXED

### F7 — Draft vs saved: the password and folder commands contradict each other

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Phase 2 §3, Phase 4 §2
- **Detail**: Password status covered only saved mailboxes, and folder fetching was said to use the saved block while the command took draft values.
- **Fix**: `mail_password_status` takes the draft's (host, username); only "Uruchom teraz" uses the saved block.
- **Decision**: FIXED

### F8 — Warn/error records from the new crates reach the app log

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Phase 2 §2
- **Detail**: plugin-log uses Warn for every target (lib.rs:159-166).
- **Fix**: `.level_for(<imap crate>, Off)` (and for the TLS crate if it logs).
- **Decision**: FIXED

### F9 — Run rule errors point at stale rows after a reorder

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Phase 3 §1
- **Detail**: `ruleErrors` indices follow the rule order at run time.
- **Fix**: `MailStatus.blockFingerprint`; when it no longer matches, errors show as "z poprzedniej wersji reguł".
- **Decision**: FIXED

### F10 — No error kind for a missing Trash folder

- **Severity**: 💡 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Blind Spots
- **Location**: Phase 2 §2, Phase 3 §1
- **Detail**: The case of no `\Trash` folder and no `trashFolder` was undefined.
- **Fix**: `NoTrash`: delete rules are skipped, move rules still run.
- **Decision**: FIXED
