<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: Issue notes — open a GitLab issue's note in Obsidian

- **Plan**: context/changes/issue-notes/plan.md
- **Scope**: Full plan
- **Reviewed phases**: 1, 2, 3
- **Date**: 2026-11-30
- **Verdict**: REJECTED (one critical finding; fix before merge)
- **Findings**: 1 critical, 5 warnings, 4 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | WARNING |
| Scope Discipline | PASS |
| Safety & Quality | FAIL |
| Architecture | PASS |
| Pattern Consistency | PASS |
| Success Criteria | WARNING |

Automated checks (2026-11-30): npm lint, format:check, build, cargo fmt, clippy PASS; cargo test 1193 passed, 0 failed.

## Findings

### F1 — Find-by-iid can open another project's note

- **Severity**: ❌ CRITICAL
- **Impact**: 🔬 HIGH — architectural stakes; think carefully before deciding
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/issue_notes/rules.rs:164-183, mod.rs:72-79
- **Detail**: An iid is unique only inside one project, and one folder serves all projects. The fallback matches only `<iid><separator>`. With `{iid} {title}`, a note for issue 12 of one project is opened for issue 12 of another, and the second issue never gets its own note. With `{iid}-{project}` the project in the name is ignored too. Tests do not cover either case.
- **Fix A ⭐ Recommended**: Match everything the pattern renders except `{title}` (title is the only wildcard), and turn the fallback into a message when the GitLab lists hold another project's issue with the same iid.
  - Strength: Keeps the rename protection; closes the `{project}` case fully.
  - Tradeoff: With `{iid} {title}`, a note of another project's issue that is no longer on any list can still be taken.
  - Confidence: MEDIUM — the residual case cannot be told apart by file name.
  - Blind spot: Whether the user's notes folder really spans several projects.
- **Fix B**: Remove find-by-iid; only the exact name opens.
  - Strength: No wrong note can ever open.
  - Tradeoff: A renamed issue creates a second note again.
  - Confidence: HIGH — this is the originally planned behaviour.
  - Blind spot: How often issues are renamed.
- **Decision**: FIXED (Fix A)

### F2 — A long title blocks both opening and creating

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/issue_notes/mod.rs:67, rules.rs:74
- **Detail**: `file_stem` returns `InvalidName` above 200 characters before find-by-iid runs. GitLab titles reach 255, so such an issue can neither open an existing note nor get a new one.
- **Fix**: Shorten the cleaned title so the stem fits, instead of refusing; the iid fallback then finds a Helper App note with a different length.
  - Strength: Every issue gets a note.
  - Tradeoff: The shortened name may differ from Helper App's for such titles.
  - Confidence: MEDIUM — Helper App's behaviour on long titles is unknown.
  - Blind spot: Windows path length limit with a deep folder.
- **Decision**: FIXED

### F3 — Rules describe a narrower exception than the code

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: AGENTS.md:10, context/foundation/prd.md:53, 78, 169, 186-187, 193, 204, 230, roadmap.md:213
- **Detail**: They allow check, create and open only. Since find-by-iid the app also lists the file names in the folder and may open a note whose name differs from the pattern. AGENTS.md:25 says so, line 10 does not. prd.md:169 still says the MVP touches no vault.
- **Fix**: State the folder listing and the iid match in all those places (or drop them with F1 Fix B).
- **Decision**: FIXED

### F4 — Opening a note shares the To do busy flag

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/todo/TodoView.tsx:180-186, 336-343; src/gitlab/useGitlab.ts:145-154
- **Detail**: The title goes through `act()`, is not disabled while busy, and resets `busy` and the notice. Clicked during a removal or tick, it re-enables the controls too early and wipes that action's error. On a slow network folder it locks every checkbox. The GitLab view has no in-flight guard, so repeated clicks start repeated opens.
- **Fix**: Give note opening its own in-flight guard in both views, outside `act()`.
- **Decision**: FIXED

### F5 — To do has no link to the settings

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src/todo/TodoView.tsx:404
- **Detail**: Desired End State says the "not configured" message carries a link to "Notatki". Only the GitLab view has it.
- **Fix**: Add the same "Otwórz ustawienia notatek" button to the To do notice.
- **Decision**: FIXED

### F6 — Check 3.5 is ticked without evidence

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Success Criteria
- **Location**: plan.md Progress 3.5
- **Detail**: The app log has no "issue notes: open failed" line, which both error cases would write. The row was committed on the user's choice.
- **Fix**: Run both cases (no block, renamed folder) once during the retest of these fixes.
- **Decision**: FIXED (retested in the running app by the user, 2026-11-30)

### F7 — Folder path goes into the URI as typed

- **Severity**: OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/settings/issue_notes.rs (check_folder), issue_notes/rules.rs:149-159
- **Detail**: `C:/Notes` gives mixed separators and `..` passes through; Obsidian may answer "vault not found". Not verified.
- **Fix**: Turn `/` into `\` before building the URI and reject `..` components.
- **Decision**: SKIPPED

### F8 — Some failures show a misleading message

- **Severity**: OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: issue_notes/mod.rs:91-92, 104-107; commands.rs:48-52
- **Detail**: An unreadable folder shows "does not exist"; a background-task failure shows "could not open Obsidian". A failed write leaves a partial stub (accepted by the plan).
- **Fix**: Add a value-free "folder unreadable" variant, or leave as is.
- **Decision**: SKIPPED

### F9 — File name edge cases

- **Severity**: OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: issue_notes/rules.rs:8-20, 66-74, 209-215
- **Detail**: COM0, LPT0 and superscript-digit names are missing from the reserved list; length counts characters, not UTF-16 units; `{project}` is not sanitised; no test removes a non-whitespace control character. Worst case is a "not created" message.
- **Fix**: Complete the list, sanitise `{project}`, add the test.
- **Decision**: SKIPPED

### F10 — Issue and merge request titles look alike

- **Severity**: OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/gitlab/GitlabView.tsx:180-187, src/todo/TodoView.tsx:336-343
- **Detail**: One opens a note, the other a web page, with nothing to tell them apart.
- **Fix**: Add a "Otwórz notatkę" tooltip to issue titles.
- **Decision**: SKIPPED
