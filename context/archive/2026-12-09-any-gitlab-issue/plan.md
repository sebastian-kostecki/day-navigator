# Any GitLab issue in "Do zrobienia" — Implementation Plan

## Overview

The user can put any issue from the company GitLab on the "Do zrobienia" list, not only the ones assigned to them. A "Dodaj z linku" field in the "Do zrobienia" view takes the issue's URL. Rust checks the link, reads the issue with one read-only `glab api` call and stores it as a GitLab entry marked "added by link". Such an entry ticks itself only when GitLab reports the issue closed. Being absent from the assigned list does not tick it. A failed check leaves the entry open with a note.

## Current State Analysis

- **Adding is snapshot-only.**
  - `add_todo_gitlab_item(itemKind, reference)` accepts an item only if `find_gitlab_item` finds it in the live snapshot. That means the shown merge requests, review requests and issues; hidden issues are excluded. Anything else is `TodoError::NotInGitlabList` (`src-tauri/src/todo/commands.rs:33-49, 139-159`).
  - The UI never supplies a title or URL; the store copies both from the snapshot item (`todo::add_gitlab`, `src-tauri/src/todo/mod.rs:345-384`).
- **Auto-tick is "missing from the assigned list".**
  - `reconcile_gitlab` (`src-tauri/src/todo/mod.rs:591-663`) builds `present` from the round's full list: merge requests, review requests, issues, hidden issues and hidden MRs.
  - It ticks every open live entry of the account that is absent from `present` (`ticked_by = 'source'`, a `ClosedInSource` event). GitLab's real `state` is never read.
  - It runs only after an `Ok` round with a full list and an account (`reconcile_input`, `src-tauri/src/gitlab_refresh.rs:857-865`; `reconcile_todo`, `:970-979`). An unassigned issue would therefore be ticked within one refresh interval.
- **The table.**
  - `todo_items` (migration v8, `src-tauri/src/store/schema.rs:151-208`) stores `gitlab_kind`, `gitlab_ref` (`references.full`, e.g. `group/project#12`), `gitlab_title`, `gitlab_url` and `gitlab_account` (the opaque SHA-256 of host and user).
  - It stores no project id and no iid. A table-level CHECK fixes which columns each source fills.
  - A unique live index guards `(gitlab_kind, gitlab_ref)`.
  - The latest migration is v19.
- **No single-issue read exists.**
  - The GitLab `CliCall` variants are the assigned lists, the review requests, the recently closed lists and the notes calls (`src-tauri/src/cli/mod.rs:384-413`).
  - The read-only guard (`check_read_only`, `cli/mod.rs:848-888`) accepts `gitlab_api` only as exactly `["api", <allowed endpoint>, "--paginate", "--hostname", <host>]`. Its endpoint validators are independent of production (`:727-787`). `BAD_CHARS` forbids `%` outside the endpoint.
  - Notes calls already use a numeric `IssueRef { project_id, iid }` (`cli/mod.rs:295-309, 347-365`).
- **Parsing.**
  - `RawItem` / `build_item` (`src-tauri/src/gitlab/mod.rs:314-399`) parse id, iid, project_id, title, web_url, updated_at, labels, references, state. `checked_url` keeps `web_url` only on the configured host (`:339-349`).
  - `parse_pages` handles arrays only (`:354-366`).
- **Configuration.**
  - One GitLab host with an optional user (`settings.rs:124-186`; `GitlabConfig`, `cli/mod.rs:118-124`).
  - `GitlabHost::parse` and `GitlabUser::parse` validate them (`cli/mod.rs:44-110`).
- **Error classification.**
  - `classify.rs:43-58` returns, in order:
    - `Unavailable` for network markers or HTTP 5xx;
    - `LoggedOut` for 401 and auth text;
    - `Failed` for anything else. A 404 or 403 on a single GET is `Failed`.
  - The runner turns a timeout (20 s) into `Unavailable` (`runner.rs:60, 158-160`).
- **Issue notes.**
  - `open_note` (`src-tauri/src/issue_notes/commands.rs:79-140`) creates a missing note only when it has `StubFields` from the GitLab lists.
  - For an issue known only from "To do" (`todo::gitlab_issue_title`, `todo/mod.rs:389-405`), it opens an existing note and never creates one (`EnsureError::NoteMissing`).
- **UI.**
  - `TodoView.tsx` renders the list (`renderRow`, `:323-423`) and the `Picker` (`:494-575, 629-760`). The picker draws GitLab candidates from the snapshot.
  - `src/todo/api.ts` holds the commands and `todoErrorMessage` (`:37-62`); `types.ts:5-57` mirrors `TodoEntry` / `TodoError`.
  - Shared controls live in `src/components/` (`Field`, `Button`, `Notice`, `Flag`).
- **Product scope.**
  - The PRD names assigned items as the inputs (FR-011 `prd.md:147`, Widoczność `prd.md:225`), and FR-012 promises that closed items tick themselves (`prd.md:149`).
  - The `todo-list` plan excluded per-item state queries (`context/archive/2026-11-23-todo-list/plan.md:40`).
  - Widening scope with a one-line PRD note has a precedent: MS-35, `prd.md:259`.

## Desired End State

- In "Do zrobienia", the user pastes `https://<configured host>/<group>/<project>/-/issues/12` into "Dodaj z linku" and confirms. The issue appears on the list with its GitLab title, link and a "z linku" flag, subject to the same limit and duplicate rules as "+".
- The link is rejected, with a specific Polish message and nothing added, when:
  - it points to another host, or is not `https`;
  - it is a merge request;
  - it is malformed;
  - GitLab is unreachable (no VPN);
  - `glab` is logged out;
  - the issue does not exist or is not visible;
  - the issue is already closed.
- On each successful GitLab round, every open linked entry absent from the full list gets one state read:
  - closed: it ticks as "zamknięte w GitLabie";
  - open: its title and URL refresh;
  - unreadable (`Failed`): it stays open and shows "nie udało się sprawdzić w GitLabie" until a later check succeeds.
- An `Unavailable` result stops the remaining checks for that round and ticks nothing.
- A linked entry never ticks only because it is missing from the assigned list. An assigned, non-linked entry behaves exactly as today.
- Clicking a linked issue's title in "Do zrobienia" opens its Obsidian note and creates a missing one (create-new), as for assigned issues.
- Verify with `cargo test` (parser, guard, store, reconcile and round tests), then by hand against the real GitLab (see Manual Testing Steps).

### Key Discoveries:

- `reconcile_gitlab` is the only place that ticks from GitLab (`src-tauri/src/todo/mod.rs:591-663`). The rule changes there and nowhere else.
- `ALTER TABLE … ADD COLUMN` keeps the v8 table CHECK intact. Nullable new columns do not need the v8-style rebuild (`schema.rs:145-150` explains when a rebuild is needed).
- Storing the numeric `project_id` / `iid` from the add-time response lets every later check reuse the existing numeric `IssueRef` shape. It also survives a project rename.
- `glab api` would expand a literal `:id`, which is why notes endpoints are numeric (`cli/mod.rs:347-349`). The path form is used only once, at add time, with every segment validated.
- The report (`report/rules.rs:157-169` matches `Gitlab { .. }`), the day summary and the event log need no change for a new field on `TodoEntry::Gitlab`.

## What We're NOT Doing

- No search of GitLab by title or text, and no project browsing: only a pasted link.
- No merge requests by link; an MR link is rejected with its own message.
- No short references (`group/project#12`, `#12`) as input.
- No adding by link while GitLab is unreachable: it needs a live read.
- No change to the GitLab view ("Praca (GitLab)"): linked issues do not appear in its lists, filters, hidden section or notifications.
- No change to how assigned, non-linked entries tick: still "missing from the full list".
- No state checks for non-linked entries.
- No GitLab writes, e.g. assigning the issue to the user (PRD Non-Goal `prd.md:240`).
- No labels or milestone in a linked issue's note stub (only title and URL are stored).
- No accepting of an already-closed issue, not even as a ticked entry.

## Implementation Approach

The work goes bottom-up: CLI and pure parsing first, then store and domain rules, then wiring in commands and the refresh round, then UI and documents. Each layer stays testable on its own with invented data.

The "added by link" marker is the presence of `gitlab_project_id` / `gitlab_iid` on the row. Reconcile gets a second input: the outcome of this round's state reads for the absent linked entries. Network calls never run inside a store transaction. The round reads the open linked entries, releases the store, runs the reads, then hands the outcomes to the one reconcile write. That write updates only rows that are still live and unticked.

## Critical Implementation Details

**State sequencing.** The state reads happen after the full list is fetched and before `reconcile_todo` (`gitlab_refresh.rs:835`). They are only for open linked entries of the current account whose `(kind, ref)` is absent from the full list. A present linked entry is plainly open. The user may remove or tick an entry while a read is running, so the reconcile write must re-check "live and unticked" by id.

**The `%2F` endpoint.** The add-time read is `projects/<seg>%2F<seg>…/issues/<iid>`. Production and guard must both accept only validated segments joined by `%2F`. Whether the real `glab` passes `%2F` through unchanged is verified by hand in Phase 1. If it does not, stop and re-plan the add-time lookup rather than loosening the guard.

## Phase 1: `glab` single-issue reads and the link parser

### Overview

Two new read-only `CliCall` variants, their validators and guard shapes, a pure parser for a pasted issue URL, and parsing of a single-issue response including its state.

### Changes Required:

#### 1. Project path and the two calls

**File**: `src-tauri/src/cli/mod.rs`

**Intent**: Add the two single-object reads. The first, by project path and iid, is used once when adding. The second, by numeric ids, is used for every later state check. Both go through the existing fixed-argument runner.

**Contract**:
- A new `ProjectPath` newtype with an opaque `Debug`, built only by `ProjectPath::parse`:
  - 1–20 segments separated by `/`, each matching `[A-Za-z0-9_][A-Za-z0-9_.-]*`, total length ≤ 255;
  - rejected: empty segments, `..`, a leading `-` or `.`, and any `%`, space or other character.
  - It renders segments joined by `%2F`.
- A new `IssueIid` newtype (positive `u64`) parsed from decimal digits with no leading zero, at most 20 digits.
- Variants:
  - `GlabIssueByPath(GitlabHost, ProjectPath, IssueIid)` → `["api", "projects/<path%2F…>/issues/<iid>", "--hostname", <host>]`
  - `GlabIssue(GitlabHost, IssueRef)` → `["api", "projects/<project_id>/issues/<iid>", "--hostname", <host>]`
  - Both are 4 arguments with no `--paginate`, since the response is a single object.
- `name()` entries for both. `examples()` gets both. `VARIANT_COUNT` goes 14 → 16, together with the ordinal map and the expected counts.

#### 2. Read-only guard

**File**: `src-tauri/src/cli/mod.rs` (tests module)

**Intent**: Teach `check_read_only` the 4-argument single-object shape and the two endpoint forms, with validators written independently of production. Add near-miss tests in the style of the notes tests (`:1112`).

**Contract**:
- Accept exactly `["api", <endpoint>, "--hostname", <valid host>]` where the endpoint is either:
  - `projects/<guard segment>(%2F<guard segment>){0,19}/issues/<guard number>`, or
  - `projects/<guard number>/issues/<guard number>`.
- Near misses that must fail:
  - a raw `/` inside the path;
  - `%2f` lowercase or any other `%XX`;
  - `..`;
  - a leading `-`;
  - a trailing `/notes` or any query;
  - `merge_requests` instead of `issues`;
  - an iid of `0`, or one with a leading zero;
  - an extra `--paginate` or any method flag (`-X`, `--method`, `-f`, `-F`);
  - 21 segments.

#### 3. Link parser

**File**: `src-tauri/src/gitlab/link.rs` (new, pure; declared in `gitlab/mod.rs`)

**Intent**: Turn a pasted string into a validated `(ProjectPath, IssueIid)` for the configured host, or a reason it is not usable. The reason must carry no value.

**Contract**: `parse_issue_link(input: &str, host: &GitlabHost) -> Result<(ProjectPath, IssueIid), LinkRejected>`.
- Trim whitespace. Require the `https://` scheme. The host must equal the configured host, ASCII case-insensitive, with no port and no userinfo.
- The path is `/<project path>/-/issues/<iid>` or `/<project path>/-/work_items/<iid>`. It may end in one trailing `/`, a `?query` and/or a `#fragment`, which are ignored.
- `LinkRejected` variants: `Malformed`, `WrongHost`, `MergeRequest` (a `/-/merge_requests/<n>` path), `NotAnIssue` (any other GitLab path).

#### 4. Single-issue response

**File**: `src-tauri/src/gitlab/mod.rs`, `src-tauri/src/gitlab/fetch.rs`

**Intent**: Parse a single JSON object into the existing `GitlabItem` (reusing `RawItem` / `build_item` and the host check of `checked_url`) plus its open/closed state. Expose two fetch functions over a `CliRunner`.

**Contract**:
- `parse_single_issue(stdout) -> Result<(GitlabItem, IssueState), GitlabError>`, where `IssueState` is `Open | Closed`. It maps `state`: `opened` → `Open`, `closed` → `Closed`, anything else → `ResponseInvalid`.
- `fetch_issue_by_path(runner, host, path, iid)` and `fetch_issue(runner, host, IssueRef)` both return `Result<(GitlabItem, IssueState), GitlabError>`, keeping the `Unavailable` / `LoggedOut` / `Failed` distinction from `CliError`.
- `IssueRef` is constructed from the stored numbers (a `pub(crate)` constructor that rejects 0).

#### 5. Fake CLI

**File**: `src-tauri/src/bin/fake_cli.rs`

**Intent**: Serve the two endpoints with invented data so the fetch, command and round tests run without GitLab.

**Contract**: The scenarios return an open issue, a closed issue, a 404 (non-zero exit, `404 Not Found` on stderr) and a network failure (`dial tcp` on stderr), selected the way existing scenarios are.

### Success Criteria:

#### Automated Verification:

- `cargo test` passes, including:
  - the guard accepting both new shapes and rejecting every listed near miss;
  - parser tests for valid links with a trailing `/`, query and fragment;
  - `work_items`, wrong host, `http`, port, MR link, malformed path, iid `0` / leading zero / 21 digits;
  - single-object parsing of `opened`, `closed` and an unknown state;
  - a `web_url` on another host being dropped;
  - fetch tests through `fake-cli` for open, closed, 404 → `Failed` and network → `Unavailable`.
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.

#### Manual Verification:

- With VPN on, run `glab api "projects/<a real group>%2F<project>/issues/<iid>" --hostname <host>` in a terminal. It returns the issue JSON, which confirms that `%2F` passes through `glab` unchanged.

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 2: Store and domain rules

### Overview

Migration v20, adding a linked entry, reconcile with state outcomes, the `linked` flag on the DTO, and the data a linked issue's note needs.

### Changes Required:

#### 1. Migration v20

**File**: `src-tauri/src/store/schema.rs`

**Intent**: Record the GitLab numbers of entries added by link. The table is not rebuilt.

**Contract**:
- Append `Migration { version: 20 }`:
  - `ALTER TABLE todo_items ADD COLUMN gitlab_project_id INTEGER CHECK (gitlab_project_id IS NULL OR gitlab_project_id > 0)`;
  - the same for `gitlab_iid`.
- Add a comment naming the change. Existing rows stay `NULL` (not linked).
- Invariant, enforced by the domain code: both are set or both are `NULL`, and only on `source = 'gitlab'` issue rows.

#### 2. Adding a linked entry

**File**: `src-tauri/src/todo/mod.rs`

**Intent**: Insert an issue read by link, using the same roll-over, limit and duplicate rules as `add_gitlab`.

**Contract**:
- `add_gitlab_linked(store, account, item: &GitlabItem, today, now, limit) -> Result<i64, TodoError>`.
- It writes `gitlab_kind = 'issue'`, `gitlab_ref = item.reference`, title, `web_url`, the account and `gitlab_project_id` / `gitlab_iid` from the item.
- A live entry with the same `(issue, reference)`, including one added through "+", gives `AlreadyOnList`.

#### 3. Reconcile with state outcomes

**File**: `src-tauri/src/todo/mod.rs`

**Intent**: Linked entries tick only on a closed state. Everything else keeps today's rule.

**Contract**:
- `pub fn open_linked(store, account) -> Result<Vec<LinkedEntry>, TodoError>`, where `LinkedEntry { id, reference, project_id, iid }`. It returns the open live linked entries of the account. Accountless rows are never linked.
- `reconcile_gitlab` gains a parameter `linked: &HashMap<i64, LinkedOutcome>` (by entry id), where `LinkedOutcome` is `Open(GitlabItem) | Closed | Unchecked`.
- For a linked row (`gitlab_project_id IS NOT NULL`):
  - present in the full list: refresh the title and URL, as today;
  - absent with `Closed`: tick with `ticked_by = 'source'` and record a `ClosedInSource` event;
  - absent with `Open(item)`: refresh the title and URL from the item;
  - absent with `Unchecked` or no outcome: leave it untouched.
- Non-linked rows behave exactly as before.
- Updates by id must still require `removed_at IS NULL AND closed_at IS NULL AND ticked_at IS NULL`.

#### 4. DTO and note data

**File**: `src-tauri/src/todo/mod.rs`, `src-tauri/src/todo/error.rs`

**Intent**: Tell the UI which entries came by link, and give the issue notes what they need to create a note for one. Add the add-by-link errors, none of which carries a value.

**Contract**:
- `TodoEntry::Gitlab` gains `linked: bool` (serde `linked`), read from `gitlab_project_id IS NOT NULL`.
- `gitlab_issue_title` is replaced by `gitlab_issue_note(store, reference) -> Option<TodoIssueNote { title, web_url, linked }>`. It keeps the same row choice: live, latest id.
- New `TodoError` variants, each with a `kind()` arm:
  - `GitlabNotConfigured`
  - `InvalidLink`, `WrongHost`, `MergeRequestLink`, `NotAnIssueLink`
  - `GitlabUnavailable`, `GitlabLoggedOut`
  - `IssueNotFound` (any other failed read)
  - `IssueClosed`

### Success Criteria:

#### Automated Verification:

- `cargo test` passes, including:
  - a migration test: a v19 database with own, GitLab and GitHub rows migrates to v20, keeps every row, and leaves the new columns `NULL`;
  - `add_gitlab_linked` tests: limit reached, duplicate of a "+" entry, roll-over first, stored numbers;
  - the reconcile matrix:
    - linked absent + `Closed` ticks and logs;
    - linked absent + `Open` refreshes and does not tick;
    - linked absent + `Unchecked` is untouched;
    - linked present refreshes;
    - non-linked absent ticks as before;
    - another account's linked entry is untouched;
    - an entry removed between read and write is untouched;
  - the `todo_crash` harness for the new write.
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 3: Commands, refresh round and issue notes

### Overview

The `add_todo_gitlab_link` command, the state reads in the GitLab round with the "unchecked" list published in the snapshot, and note creation for linked issues.

### Changes Required:

#### 1. Add-by-link command

**File**: `src-tauri/src/todo/commands.rs`, `src-tauri/src/lib.rs`

**Intent**: A Tauri command takes the pasted string and does the rest in Rust. It reads the GitLab config, parses the link, reads the issue and refuses a closed one. Then it adds the entry through the existing `run` wrapper, which emits `todo-changed`, notifies the event log and returns the fresh list.

**Contract**:
- `#[tauri::command] async fn add_todo_gitlab_link(url: String) -> Result<TodoList, TodoError>`, registered in `lib.rs`.
- The CLI call runs in `spawn_blocking`, outside any store lock. The flow is injectable (config, runner, store) so it can be tested with `fake-cli`.
- Mapping:
  - `LinkRejected` → `InvalidLink` / `WrongHost` / `MergeRequestLink` / `NotAnIssueLink`;
  - `Unavailable` → `GitlabUnavailable`;
  - `LoggedOut` → `GitlabLoggedOut`;
  - any other failure → `IssueNotFound`;
  - `IssueState::Closed` → `IssueClosed`;
  - no `gitlab` block → `GitlabNotConfigured`.
- The account is `gitlab::account_key(config)`.
- Logs carry the error kind only: never the URL, path, iid or title.

#### 2. State reads in the round

**File**: `src-tauri/src/gitlab_refresh.rs`, `src-tauri/src/gitlab/mod.rs`

**Intent**: After a successful round, read the state of open linked entries that are missing from the full list and pass the outcomes to `reconcile_gitlab`. Publish which ones could not be checked.

**Contract**:
- This runs only when `reconcile_input` yields input (`Ok` round, a full list, an account).
- Sequence:
  1. `todo::open_linked` (store read), then drop the store;
  2. for each entry absent from the full list, in order, call `fetch_issue`: `Ok(Open)` → `Open(item)`, `Ok(Closed)` → `Closed`, `Failed` → `Unchecked`;
  3. the first `Unavailable` or `LoggedOut` marks that entry and every remaining one `Unchecked`, and stops the reads;
  4. hand the outcomes to `reconcile_gitlab`.
- `GitlabSnapshot` gains `linked_unchecked: Vec<String>` (serde `linkedUnchecked`, memory only), holding the references of `Unchecked` entries. It is empty when nothing was unchecked or no reads ran.
- The round's own state is unaffected: a failed state read never turns the round into an error and never raises a source-problem toast.
- Logs carry counts only, e.g. "linked checks: 3 read, 1 unchecked".

#### 3. Notes for linked issues

**File**: `src-tauri/src/issue_notes/commands.rs`

**Intent**: An issue known only from "To do" may get a new note when its entry was added by link. The stub is built from the stored title and URL. Non-linked fallback stays open-only.

**Contract**:
- The `todo_title` closure becomes a closure returning `Option<TodoIssueNote>`.
- When the lists do not know the issue and the note is `linked`, `open_note` passes `StubFields { title, web_url, labels: vec![], milestone: None }`; otherwise it passes `None`, as today.
- Update the module doc comment (`:5-9`) to say this.

### Success Criteria:

#### Automated Verification:

- `cargo test` passes, including:
  - command-flow tests with `fake-cli` for every error mapping and for a successful add returning the list with `linked: true`;
  - round tests with `fake-cli`:
    - reads only for absent linked entries;
    - closed → ticked;
    - 404 → listed in `linkedUnchecked`, not ticked;
    - network failure stops further reads and ticks nothing;
    - no reads on a non-`Ok` round;
  - `open_note` tests: a linked fallback creates a note (create-new), and a non-linked fallback with a missing note still returns `NotInList` without creating a file.
- `cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass.

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 4: UI and documents

### Overview

The "Dodaj z linku" field in "Do zrobienia", the row flags, the TS mirrors and the product and agent documents.

### Changes Required:

#### 1. TS mirrors and API

**File**: `src/todo/types.ts`, `src/todo/api.ts`, `src/gitlab/types.ts`

**Intent**: Mirror the new Rust types in the same commit as the Rust change, as required by AGENTS.md.

**Contract**:
- `TodoEntry` GitLab arm gets `linked: boolean`; `TodoError` gets the new kinds; `GitlabSnapshot` gets `linkedUnchecked: string[]`.
- New `addTodoGitlabLink(url)`.
- `todoErrorMessage` gains Polish messages:
  - `InvalidLink`: „To nie jest link do zgłoszenia w GitLabie.”
  - `WrongHost`: „Link prowadzi poza GitLab z ustawień.”
  - `MergeRequestLink`: „Z linku można dodać tylko zgłoszenie, nie merge request.”
  - `NotAnIssueLink`: „Link nie wskazuje zgłoszenia.”
  - `GitlabUnavailable`: „GitLab jest niedostępny (VPN?). Spróbuj ponownie.”
  - `GitlabLoggedOut`: „glab nie jest zalogowany.”
  - `IssueNotFound`: „Nie znaleziono zgłoszenia albo brak do niego dostępu.”
  - `IssueClosed`: „To zgłoszenie jest już zamknięte w GitLabie.”
  - `GitlabNotConfigured`: „GitLab nie jest skonfigurowany w ustawieniach.”

#### 2. "Dodaj z linku" in "Do zrobienia"

**File**: `src/todo/TodoView.tsx`, `src/todo/useTodo.ts`, view CSS next to it

**Intent**: A one-line form next to the picker, built from existing `src/components/` controls (`Field`, `Button`, `Notice`). It sends the pasted link and shows the result.

**Contract**:
- Submit with Enter or the "Dodaj" button. Both are disabled while busy, when the input is empty, or at the limit, with the same limit hint as the picker.
- On success the input clears and the list updates from the returned `TodoList`.
- On error the input keeps its text and an inline message from `todoErrorMessage` shows.
- `useTodo` gets `addGitlabLink(url)`, following `addGitlab`.
- There is no client-side URL validation beyond non-empty: Rust decides.

#### 3. Row flags

**File**: `src/todo/TodoView.tsx`

**Intent**: Show where a linked entry came from and when its check failed.

**Contract**:
- A GitLab row with `linked` shows a `Flag` "Z LINKU".
- When the GitLab snapshot's `linkedUnchecked` contains the row's reference and the row is open, it shows the note "nie udało się sprawdzić w GitLabie".
- The existing "zamknięte w GitLabie" flag covers source ticks.
- Styles use tokens only (no literal colours) and the `dn-` prefix if a new component class is needed.

#### 4. Documents

**File**: `context/foundation/prd.md`, `AGENTS.md`

**Intent**: Record the widened scope and the new CLI rule.

**Contract**:
- PRD: one paragraph after the MS-35 note (`prd.md:259`), in the same style: any GitLab issue, assigned or not, can be added to "Do zrobienia" by pasting its link (change `any-gitlab-issue`). Such an entry ticks itself only when GitLab reports it closed, and stays open with a note when it cannot be checked. No new FR.
- AGENTS.md, Hard Rules, `glab` line: a pasted GitLab issue link reaches `glab` only as a validated project path (segments joined by `%2F`) and a numeric iid, through `GlabIssueByPath`. Later checks use only numeric ids (`GlabIssue`).
- AGENTS.md, Project Structure: `src-tauri/src/gitlab/link.rs` is the only parser of pasted links.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass.

#### Manual Verification:

- Adding works end to end (`npm run tauri dev`, VPN on, DB backed up first):
  - pasting the link of an open issue not assigned to you adds it with "Z LINKU", the GitLab title and a working link;
  - it survives the next refresh round without being ticked.
- Rejections: a merge request link, a link to another host, a closed issue, a nonexistent iid and a pasted link with the VPN off each show their message and add nothing.
- Closing the linked issue in GitLab (or using an already-closed test issue and its state flip) ticks the entry as "zamknięte w GitLabie" within one refresh interval.
- Clicking the linked issue's title creates or opens its Obsidian note.
- The limit hint and disabled state match the picker at the limit, and an already-listed issue's link shows "already on the list".

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Testing Strategy

### Unit Tests:

- Link parser and `ProjectPath` / `IssueIid` validators: every accepted form and every rejection reason, including encoded characters, `..`, uppercase host, port and userinfo.
- CLI `args()` for both variants. Guard acceptance plus near misses, using validators independent of production.
- `parse_single_issue`: open, closed, unknown state, missing fields, id/iid 0, and a `web_url` on another host.
- Store: migration v20 over v19 data, `add_gitlab_linked`, `open_linked`, and the reconcile matrix.

### Integration Tests:

- `src-tauri/tests/gitlab_fetch.rs` (or a new `todo_link.rs`): the fetch functions against `fake-cli` for every outcome.
- `src-tauri/tests/todo.rs` and `todo_crash.rs`: the linked add and reconcile writes under the crash harness.
- The round: the linked-check sequence with `fake-cli` (stop on `Unavailable`, `linkedUnchecked` contents).

### Manual Testing Steps:

1. Back up `day-navigator.db` and start `npm run tauri dev` with VPN on.
2. Paste the link of an open issue from a project where you are not the assignee. Expect the entry with "Z LINKU". Wait one GitLab refresh: it is still open.
3. Paste the same link again and expect "already on the list".
4. Paste an MR link, a link with a changed host, a closed issue's link and an iid that does not exist. Each gives its message.
5. Turn VPN off and paste a link: expect the "niedostępny" message. Wait one round and confirm the linked entry is not ticked.
6. Close a test issue you may close, or reopen and close one, and wait one round: the entry ticks as "zamknięte w GitLabie". Next day it is gone (roll-over).
7. Click the linked issue's title: its note opens, created if missing.

## Performance Considerations

At most one extra `glab api` read per open linked entry per successful round. This is bounded by the "To do" limit (≤ 20) and in practice 0–3. Reads run sequentially within the existing round thread (20 s timeout each) and stop at the first `Unavailable`. A linked entry present in the assigned list costs nothing.

## Migration Notes

v20 adds two nullable columns. Existing entries stay non-linked and behave exactly as before. Restore and rollback follow AGENTS.md ("Restoring"). An older app build refuses a v20 database as newer, so back up before the first dev run.

## References

- Prior decisions: `context/archive/2026-11-23-todo-list/plan.md` (snapshot-only adds; reconcile by absence; per-item queries excluded at `:40`), `context/archive/2026-11-24-todo-add-from-sources/plan.md`, `context/archive/2026-11-27-gitlab-review-requests/plan.md:73` (the risk of a missing input to reconcile).
- Reconcile: `src-tauri/src/todo/mod.rs:581-663`; adding: `src-tauri/src/todo/mod.rs:345-384`, `src-tauri/src/todo/commands.rs:33-49, 139-159`.
- CLI and guard: `src-tauri/src/cli/mod.rs:44-110, 295-309, 347-413, 427-566, 630-673, 707-899`; classification `src-tauri/src/cli/classify.rs:43-58`.
- Parsing: `src-tauri/src/gitlab/mod.rs:314-399`; fetch `src-tauri/src/gitlab/fetch.rs:20-138`.
- Round: `src-tauri/src/gitlab_refresh.rs:643-865, 970-979`.
- Issue notes: `src-tauri/src/issue_notes/commands.rs:1-170`.
- Schema: `src-tauri/src/store/schema.rs:151-208, 405-435`.
- UI: `src/todo/TodoView.tsx:323-423, 494-575, 629-760`, `src/todo/api.ts:14-62`, `src/todo/types.ts:5-57`.
- PRD: `context/foundation/prd.md:147-149, 225, 240, 259`.

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: `glab` single-issue reads and the link parser

#### Automated

- [x] 1.1 cargo test passes with guard, link parser, single-issue parsing and fake-cli fetch tests — 9f5c83b
- [x] 1.2 cargo clippy and cargo fmt --check pass — 9f5c83b

#### Manual

- [x] 1.3 Real glab returns an issue for a %2F-encoded project path — 9f5c83b

### Phase 2: Store and domain rules

#### Automated

- [x] 2.1 cargo test passes with migration v20, add_gitlab_linked, reconcile matrix and crash harness tests — e4f3c9a
- [x] 2.2 cargo clippy and cargo fmt --check pass — e4f3c9a

### Phase 3: Commands, refresh round and issue notes

#### Automated

- [x] 3.1 cargo test passes with command-flow, round linked-check and open_note linked tests — 891067c
- [x] 3.2 cargo clippy and cargo fmt --check pass — 891067c

### Phase 4: UI and documents

#### Automated

- [x] 4.1 npm run lint, format:check and build pass — d9ed4b2
- [x] 4.2 cargo fmt --check, clippy and cargo test pass — d9ed4b2

#### Manual

- [x] 4.3 An unassigned issue added by link survives a refresh round with Z LINKU — d9ed4b2
- [x] 4.4 MR, wrong host, closed, missing and offline links show their message and add nothing — d9ed4b2
- [x] 4.5 A linked issue closed in GitLab ticks itself within one round — d9ed4b2
- [x] 4.6 Clicking a linked issue title creates or opens its Obsidian note — d9ed4b2
- [x] 4.7 Limit hint and already-on-list message match the picker — d9ed4b2
