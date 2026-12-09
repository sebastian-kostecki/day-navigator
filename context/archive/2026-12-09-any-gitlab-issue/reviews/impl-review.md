<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: Any GitLab issue in "Do zrobienia"

- **Plan**: context/changes/any-gitlab-issue/plan.md
- **Scope**: Full plan
- **Reviewed phases**: 1, 2, 3, 4
- **Date**: 2026-12-09
- **Verdict**: NEEDS ATTENTION
- **Findings**: 0 critical, 3 warnings, 3 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | PASS |
| Scope Discipline | PASS |
| Safety & Quality | WARNING |
| Architecture | PASS |
| Pattern Consistency | WARNING |
| Success Criteria | PASS |

Success criteria: npm lint, format:check, build, cargo fmt --check, clippy and cargo test all green; manual 4.3-4.7 confirmed by the user. Plan adherence: no MISSING items; minor drift only (a path without `/-/` gives `Malformed`, not `NotAnIssue`; round reads sit just after the fetch, before the hidden gate).

## Findings

### F1 — Unrelated failures map to "issue not found"

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/todo/link.rs:41-48; src-tauri/src/todo/commands.rs (~170)
- **Detail**: ToolMissing, ResponseInvalid and non-404 Failed (429, 4xx) all become IssueNotFound ("Nie znaleziono zgłoszenia albo brak do niego dostępu"). Invalid gitlab settings are reported as GitlabNotConfigured because the Err is dropped.
- **Fix**: Map ToolMissing and invalid settings to a more accurate existing/new kind and keep IssueNotFound for 404/403 only.
  - Strength: Honest message for the user.
  - Tradeoff: New TodoError kinds mean a TS mirror change.
  - Confidence: MED — the plan said "any other failed read".
  - Blind spot: Failed carries no status code to tell 404 from 429.
- **Decision**: FIXED (new GlabMissing and GitlabSettingsInvalid error kinds; 404 and other failed reads stay IssueNotFound)

### F2 — Stale error message after editing the link

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Pattern Consistency
- **Location**: src/todo/TodoView.tsx (~662-700, LinkForm)
- **Detail**: The error Notice clears only on next submit. Editing or pasting a new link leaves the old error visible; no aria-invalid / aria-describedby.
- **Fix**: setError(null) in onChange and tie the error id to the input.
- **Decision**: FIXED (error cleared on input change; aria-invalid)

### F3 — Double submit and lost focus in LinkForm

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src/todo/TodoView.tsx (~226-232, LinkForm.submit)
- **Detail**: busy comes from render state, so two quick Enters can send two requests; the second returns AlreadyOnList and shows a false error after success. disabled on the input drops keyboard focus after each submit.
- **Fix**: Add a ref in-flight guard (as noteInFlight does for openNote) and use readOnly instead of disabled, or restore focus.
  - Strength: Mirrors an existing pattern in this file.
  - Tradeoff: Slightly more state in the form.
  - Confidence: HIGH — existing pattern.
  - Blind spot: Not reproduced in the running app.
- **Decision**: FIXED (ref in-flight guard; readOnly instead of disabled)

### F4 — Permanently unreadable linked entry is retried every round

- **Severity**: 🔍 OBSERVATION
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/gitlab_refresh.rs (~1025-1058, check_linked)
- **Detail**: One serial glab read per absent linked entry per round, no cap; a deleted issue (404) stays "nie udało się sprawdzić" forever. Bounded by the To-do limit (20).
- **Fix**: Accept for now (user can remove the entry), or add a per-round cap.
- **Decision**: FIXED via cap (10 linked reads per round, resume cursor across rounds)

### F5 — One half-set linked row disables all linked checks

- **Severity**: 🔍 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/todo/mod.rs (~505-535, open_linked)
- **Detail**: project_id set with iid NULL makes open_linked fail as corrupt; the round then skips every linked check silently. Only domain code writes these columns.
- **Fix**: Skip the bad row and mark it unchecked.
- **Decision**: FIXED (half-set row stays listed with id 0, shows as unchecked)

### F6 — Reference not refreshed after a project rename

- **Severity**: 🔍 OBSERVATION
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Architecture
- **Location**: src-tauri/src/todo/mod.rs (reconcile Refresh); src-tauri/src/gitlab_refresh.rs:795
- **Detail**: Refresh updates title and URL but not gitlab_ref, so a moved project leaves a stale reference that never matches the list and is read each round.
- **Fix**: Accept (numeric ids keep the check working), or update gitlab_ref on Open refresh.
- **Decision**: SKIPPED (accepted: numeric ids keep the check correct)
