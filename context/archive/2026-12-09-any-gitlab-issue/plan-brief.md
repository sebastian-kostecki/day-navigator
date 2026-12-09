# Any GitLab issue in "Do zrobienia" — Plan Brief

> Full plan: `context/changes/any-gitlab-issue/plan.md`

## What & Why

Today "Do zrobienia" takes GitLab issues only from the user's assigned list, through "+" or the picker. The user wants to plan their day around any company issue: a colleague's, an unassigned bug or one they are only watching. They add it by pasting its link.

## Starting Point

- A GitLab "To do" entry stores its own copy of the reference, title and URL.
- The backend accepts only items found in the live assigned snapshot (`NotInGitlabList` otherwise).
- After each successful round, `reconcile_gitlab` ticks every entry missing from the assigned list as "zamknięte w GitLabie". It never reads the real state, so an unassigned issue added today would tick itself within minutes.
- There is no single-issue `glab` read.

## Desired End State

In "Do zrobienia", a "Dodaj z linku" field takes an issue URL from the configured GitLab host. The issue lands on the list with a "Z LINKU" flag, under the usual limit and duplicate rules. It ticks itself only when GitLab reports it closed. If a check fails, it stays open with "nie udało się sprawdzić w GitLabie". Its title opens or creates the Obsidian note, like an assigned issue's. Bad, foreign-host, MR, closed or unreachable links are refused with a specific message.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) |
| --- | --- | --- |
| How the issue is identified | A pasted URL only | One validated, read-only `glab` call. No user text reaches an endpoint as search. |
| Closed detection | A state read per round for linked entries missing from the assigned list | It keeps FR-012's promise that closed items tick themselves. |
| Where in the UI | The "Do zrobienia" view, next to the picker | It is where the day is planned, and the limit and messages are already there. |
| Scope | Issues only; MR links refused | It is what was asked; review MRs are already covered. |
| An already-closed issue | Refused with a message | The list holds only work to do, like the picker. |
| A failed check (404/403) | Entry stays open with a note | A source failure never ticks anything (existing rule). |
| Obsidian note | Created like an assigned issue's (title + URL stub) | Every issue on the list behaves the same. |
| "Linked" marker | Nullable `gitlab_project_id` / `gitlab_iid` (migration v20, no rebuild) | Later checks use numeric ids and survive a project rename. |
| Add-time lookup | `projects/<path %2F-joined>/issues/<iid>`, path strictly validated | It is the only way to resolve a URL. Guard validators stay independent of production. |

## Scope

**In scope:**
- Two read-only `CliCall` variants and their guard shapes, with `fake-cli` scenarios.
- A pure link parser.
- Migration v20, the linked add, reconcile driven by state outcomes, and the `add_todo_gitlab_link` command.
- State reads in the GitLab round, with `linkedUnchecked` in the snapshot.
- Note creation for linked issues.
- The UI field, flags and messages.
- A PRD note and AGENTS.md rules.

**Out of scope:**
- Search by text, short references, MRs by link, and adding while offline.
- Showing linked issues in "Praca (GitLab)".
- Any change for assigned entries.
- GitLab writes, and labels or milestone in a linked note's stub.

## Architecture / Approach

**URL → Rust → `glab api` → store.**
1. `gitlab/link.rs` parses the URL into a validated project path and iid, on the configured host.
2. `GlabIssueByPath` reads the issue once. A closed issue is refused.
3. `todo::add_gitlab_linked` stores it with its numeric `project_id` and `iid`.

**Each successful round:**
1. The round reads the open linked entries missing from the full list, with the store lock released.
2. It calls `GlabIssue` for each, stopping at the first `Unavailable`.
3. It passes `Open`, `Closed` or `Unchecked` outcomes to `reconcile_gitlab`. Only `Closed` ticks. Non-linked entries keep the "missing = closed" rule.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. `glab` reads and link parser | Two guarded single-issue calls, the URL parser and single-object parsing | `glab` might not pass `%2F` unchanged; checked by hand before Phase 2 |
| 2. Store and domain rules | v20, the linked add, and reconcile with outcomes | A missing input to reconcile ticks wrongly; covered by the test matrix |
| 3. Commands, round, notes | `add_todo_gitlab_link`, state reads in the round, linked note creation | A read racing a user tick or remove; the write re-checks by id |
| 4. UI and documents | The "Dodaj z linku" field, flags, messages, PRD and AGENTS.md | UX of errors; verified by hand |

**Prerequisites:** VPN access to the company GitLab with `glab` logged in, for the manual checks. A backup of `day-navigator.db` before the first dev run (it migrates to v20).
**Estimated effort:** about 3–4 sessions across 4 phases.

## Open Risks & Assumptions

- `glab api` must pass `%2F` unchanged in an endpoint. If it does not, the add-time lookup is re-planned, not loosened (manual check 1.3).
- `work_items` URLs are assumed to resolve through the issues API. A non-issue work item is refused as not found.
- Extra reads per round are bounded by the "To do" limit (≤ 20, usually 0–3).

## Success Criteria (Summary)

- An unassigned open issue pasted by link stays on "Do zrobienia" across refresh rounds and ticks itself only after it is closed in GitLab.
- Every unusable link is refused with a clear Polish message, and nothing is added.
- Assigned entries, the report, the day summary and the event log behave exactly as before.
