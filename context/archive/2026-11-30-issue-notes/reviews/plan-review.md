<!-- PLAN-REVIEW-REPORT -->
# Plan Review: Issue notes — open a GitLab issue's note in Obsidian

- **Plan**: context/changes/issue-notes/plan.md
- **Mode**: Deep
- **Date**: 2026-11-30
- **Verdict**: REVISE (SOUND after fixes)
- **Findings**: 0 critical, 3 warnings, 2 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| End-State Alignment | WARNING |
| Lean Execution | PASS |
| Architectural Fitness | PASS |
| Blind Spots | WARNING |
| Plan Completeness | PASS |

## Grounding
17/17 paths ✓, 10/10 symbols ✓, brief↔plan ✓

## Findings

### F1 — Notes open only while the issue is on the live list

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Blind Spots
- **Location**: Phase 2 §3 (issue_note_fields), Phase 3 manual 3.4
- **Detail**: Every field came from `kept_full`, which is `None` from app start until the first successful round (`gitlab_refresh.rs:122`). It also lacks closed or unassigned issues and moved projects (`todo/mod.rs:70-82, 225`). Starting without VPN, or clicking a closed To do entry, opened nothing even though the note is local.
- **Fix A ⭐ Recommended**: Parse iid and project from the reference. Take the title from `kept_full`, then the closed section, then the To do store. Off-list issues are open-only.
  - Strength: Closed and offline entries still open their note; creation stays tied to fresh GitLab data.
  - Tradeoff: A second title source and more tests.
  - Confidence: MED — the store-read signature was not checked.
  - Blind spot: With `{title}`, a renamed title can still miss the note.
- **Fix B**: Keep as planned, with an actionable message.
- **Decision**: FIXED (Fix A)

### F2 — "Zamknięte" section shares the row with the title button

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: End-State Alignment
- **Location**: Phase 3 §2
- **Detail**: `ClosedBlock` renders through the same `GitlabTable` (`GitlabView.tsx:369-374`). Closed issues are not in `kept_full.issues`, so their titles would always give `NotInList`.
- **Fix**: The lookup also searches `snapshot().closed.items`. The closed rows open or create the note, and manual check 3.3 has a bullet for it.
- **Decision**: FIXED

### F3 — Helper App naming is checked too late

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Blind Spots
- **Location**: Phase 2 §1 (file_stem), Open Risks #1
- **Detail**: The sanitising rule was fixed in `rules.rs`, but the comparison with a real note came only at the Phase 3 sign-off. A rule that differs from Helper App's creates a duplicate note for every such title.
- **Fix**: Add a Phase 1 manual step (1.8) that confirms the name and frontmatter shape before Phase 2 and records it with invented data. `file_stem` follows it.
- **Decision**: FIXED

### F4 — Stale prerequisite: focus-bloker is already merged

- **Severity**: OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Completeness
- **Location**: Current State, Open Risks, brief Prerequisites
- **Detail**: `develop` has `2c3af7a Merge focus-bloker into develop`, but the plan still called focus-bloker open.
- **Fix**: Remove the prerequisite.
- **Decision**: FIXED

### F5 — Settings contract doesn't match the existing shape

- **Severity**: OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Completeness
- **Location**: Phase 1 §3
- **Detail**: The plan used a struct variant where `SectionInput` uses tuple variants. `apply_saved` lives in `settings/commands.rs`. The case where only one field is filled in was not defined.
- **Fix**: Use `IssueNotes(IssueNotesForm)`, join the existing no-op arm, and make a single empty field a field error.
- **Decision**: FIXED
