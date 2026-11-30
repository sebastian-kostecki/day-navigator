# Issue notes: open a GitLab issue's local note in Obsidian — Implementation Plan

## Overview

Clicking a GitLab issue (in "Praca (GitLab)" and in "To do") opens that issue's Markdown note in Obsidian. If the note does not exist yet (Helper App does not always sync), the app first creates a Helper App-shaped stub, never overwriting an existing file. The issue's web page moves to an "external" icon button, as in the GitHub view.

This needs a narrow, written exception to the vault Non-Goal: the app may check whether a note file exists and create a missing one in one configured folder. It never reads note text and never changes an existing file.

## Current State Analysis

- The vault boundary is a hard rule: `AGENTS.md:10` ("the app never reads or writes a vault") and the PRD (`context/foundation/prd.md:53, 78, 188, 199, 225`, where line 225 names `Issues/`). `context/foundation/roadmap.md:213` parks "Obsidian vault access" and says any future access "starts from a new plan". All of these speak of reading and writing files. None mentions launching Obsidian.
- The user's work vault has one note per issue in `Issues/`, written by Helper App (`prd.md:37`, `notes/idea.md:28, 70`). The frontmatter keys are `Status` (a list), `Milestone`, `Priority`, `Labels` and `Today`. The file-name convention is not recorded anywhere, so it becomes a pattern in settings.
- The GitLab row title is a button that opens `webUrl` from the webview via `openUrl` (`src/gitlab/GitlabView.tsx:174-181`, `src/gitlab/api.ts:20-23`). To do does the same for GitLab entries (`src/todo/TodoView.tsx:287-331`).
- The `main` capability allows only `opener:allow-open-url` for `https://*` (`src-tauri/capabilities/default.json`). It was narrowed on purpose (`context/archive/2026-11-23-gitlab-assigned-list/reviews/impl-review.md:130-138`).
- Opening things from Rust follows the `settings_file.rs:35-54` pattern. A pure resolver returns the target or `Missing`; then `app.opener()` opens it. Calls from Rust are not gated by the capability. Errors and logs carry no path, and nothing is created.
- `GitlabItem` (`src-tauri/src/gitlab/mod.rs:66-103`) holds `iid` (`#[serde(skip)]`), `reference` (`group/project#12`), `title`, `web_url`, `labels`, `milestone`. `GitlabRefreshState` keeps the full list (`kept_full`, `kept_config`). `act_on_item` (`src-tauri/src/gitlab_refresh.rs:152-190`) shows how to look an item up there. To do stores GitLab entries by `kind` and `reference`, not by global id.
- Settings have eight sections (`src-tauri/src/settings/sections.rs:124-136`; `breaks` is the eighth, already on `develop`). `SectionInput` uses tuple variants under `#[serde(tag = "section", content = "form")]`, and `apply_saved` sits in `settings/commands.rs:253-290`. No section holds a folder path yet.
- `kept_full` is `None` from app start until the first successful round (`gitlab_refresh.rs:122`). It is kept on `Unavailable` and logged-out failures (`gitlab/mod.rs:631-664`). Closed issues are not in it: they live in the snapshot's `closed` section (`gitlab/mod.rs:493-510, 548`), which the GitLab view renders with the same `GitlabTable` (`GitlabView.tsx:369-374`). To do keeps `reference`, `title` and `itemKind` for GitLab entries but no labels, milestone or iid (`src-tauri/src/todo/mod.rs:74-82`). The "missing path is an error, never create" rule exists only as use-time checks (`settings_file.rs`, `backups_folder.rs`, `ConfigDirMissing` in `settings/commands.rs:190-193`).
- `src-tauri/src/gitlab/notes.rs` already exists and means GitLab *comments*, so the new module is named `issue_notes`.
- No percent-encoding or URL crate is a dependency (`src-tauri/Cargo.toml`). `tempfile` is available for tests.

## Desired End State

- Settings has a ninth section, "Notatki", with the `issueNotes` block: `folder` (absolute path) and `fileName` (a pattern such as `{iid} {title}`).
- Clicking a GitLab issue title in "Praca (GitLab)" or in "To do":
  - If `<folder>/<rendered fileName>.md` exists, it opens in Obsidian through `obsidian://open?path=<percent-encoded absolute path>`.
  - If it does not exist, the app creates it with a Helper App-shaped stub (create-new, never overwrite), then opens it the same way.
  - When the issue is not on the open or recently closed GitLab list (app just started, VPN off at start, an older To do entry), an existing note still opens; a missing one is not created.
  - On failure the app shows a calm, specific message in the view's `Notice` and opens nothing. The failures are: not configured, folder missing, issue not on the current list and no note yet, note could not be created, Obsidian could not be launched. For "not configured" the message carries a link to the "Notatki" settings section.
- Each GitLab issue row and each GitLab entry in To do has an "external" icon button that opens the web page. Merge request rows keep the title-opens-web behaviour.
- The PRD, AGENTS.md and the roadmap state the exception in the same words.
- Verify: `cargo test` covers the pure rules and the IO on temporary folders. A manual run against a real folder opens Obsidian in the right vault and creates a missing note once.

### Key Discoveries:

- Rust-side opening that bypasses the capability is the established pattern (`src-tauri/src/settings_file.rs:46-54`). No capability change is needed, and `https://*` stays the only webview scope.
- The command resolves everything it needs by `reference`, never from UI data. The UI sends only the reference string, for both views. The iid and project come from the reference itself (as `gitlab/filter.rs:65-73` splits it). The title, labels, milestone and web URL come from the kept list (as `act_on_item` looks items up, `gitlab_refresh.rs:152-190`), then from the snapshot's closed section. Only the title can come from the To do store, and then the note may be opened but not created.
- The Obsidian docs do not say what `obsidian://new` does when the file exists, and they do not say what `open` does on a missing file. So creation is done by the app with create-new semantics, and Obsidian is asked only to `open` a file that now exists. Source: obsidian.md/help, "Obsidian URI".
- Every value in an Obsidian URI must be percent-encoded, including `/`, `\`, `:` and spaces (same source).

## What We're NOT Doing

- No reading of note text, no parsing of frontmatter, no search through the vault. Finding a note relies only on file names: the pattern, and, when it starts with `{iid}`, the names of the files directly in `issueNotes.folder`.
- No change to an existing note: no update of `Status`, `Today` or labels, and no re-sync when the issue changes on GitLab.
- No notes for merge requests or GitHub issues.
- No template file, no Templater, no subfolders in the pattern.
- No `obsidian://new` or `obsidian://search`, and no Obsidian plugin (Advanced URI).
- No "has a note" marker on rows: there is no disk check per refresh. Checks happen only on click.
- No widening of the webview capability and no new crate.
- No migration of an existing note when an issue is renamed while the pattern uses `{title}` (see Open Risks).

## Implementation Approach

The rules change first, so the code lands against a written exception rather than against the Non-Goal. Then comes the settings block, so the folder and pattern exist before anything uses them.

The Rust module follows the repo's split:
- Pure, unit-tested rules: render the file name, sanitise the title, render the stub, build the URI.
- A thin IO layer: check the folder, check whether the file exists, create-new, open through a seam that tests replace with a fake.

The command looks the issue up in the kept GitLab list by reference, never trusting UI data, as the hide commands do. The UI only swaps which action the title triggers, adds the external button, and maps the error enum to Polish messages.

## Critical Implementation Details

- **Create-new, then open.** Create with `OpenOptions::new().write(true).create_new(true)`. If it fails with `AlreadyExists` (Helper App wrote the file between the check and the create), treat it as "exists" and open it. Write the stub in one `write_all` on the new handle. A half-written stub is acceptable to leave behind; overwriting a real note is not.
- **Folder existence is checked at use time.** It is never created. A missing folder is `FolderMissing`, with no path in the error or the log.
- **Work data stays out of logs.** Title, labels, milestone, folder and file name all appear only in the note file and the URI, never in `log::*` calls or error payloads (AGENTS.md hard rules). Log lines name the failure kind only.

## Phase 1: Rules and the "Notatki" setting

### Overview

Write the exception into the product rules and add the `issueNotes` settings block, its validator and its section in the settings dialog. There is no behaviour change in the views yet.

### Changes Required:

#### 1. Product rules

**File**: `context/foundation/prd.md`

**Intent**: Narrow the vault Non-Goal and its guardrails so that one capability is allowed. In the folder configured as `issueNotes.folder`, the app may check whether an issue note exists and create a missing one with a stub. It never reads note text and never changes an existing file. Add the feature as a new FR.

**Contract**: These lines change consistently:
- line 53 (vault boundary),
- line 78 (guardrail "Vaulty nietknięte"),
- line 188 (constraint),
- line 199 (NFR),
- line 225 (Non-Goal).

Add a new FR in the requirements list for "otwórz notatkę zgłoszenia w Obsidianie, utwórz brakującą". "Zapis do vaultów" in general stays "później".

**File**: `AGENTS.md`

**Intent**: Replace the hard rule at line 10 with the same exception. Add `issueNotes.folder` to the write-scope rule (line 13) as a configured folder where only new issue notes are created. Update "Settings has eight sections" to nine, and add a Project Structure bullet for `src-tauri/src/issue_notes/`.

**Contract**: Line 10 becomes, in substance: "Vaults: the app never reads note text and never changes an existing vault file. The one exception is `issue_notes`: in `issueNotes.folder` it may check whether an issue note exists and create a missing one (create-new, never overwrite), then open it with `obsidian://open`."

**File**: `context/foundation/roadmap.md`

**Intent**: Mark the parked "Obsidian vault access" item (line 213) as partly taken by this change, with the remaining scope still parked: reading notes, and writing to existing notes.

**Contract**: Only the Parked entry's text. The PRD Non-Goal for everything else is unchanged.

#### 2. Settings block `issueNotes` (Rust)

**File**: `src-tauri/src/settings/issue_notes.rs` (new), `src-tauri/src/settings.rs`

**Intent**: Validate and load the block. Absent means "not configured". An invalid block is reported like other blocks and never treated as configured.

**Contract**: The block is `"issueNotes": { "folder": "<absolute path>", "fileName": "<pattern>" }`. The validator `validate_issue_notes(&Value) -> Result<IssueNotesSettings, Vec<FieldError>>` checks:
- `folder`: a non-empty string that is an absolute Windows path. Existence is not checked here.
- `fileName`:
  - a non-empty string of at most 120 characters;
  - placeholders only from `{iid}`, `{project}`, `{title}`;
  - at least one of `{iid}` or `{title}`;
  - no `/`, `\` or the characters Windows forbids in file names outside placeholders;
  - not ending in `.md`, because the app appends it.

The loader is `load_issue_notes(path) -> Option<IssueNotesSettings>` (absent or invalid gives `None`, with the invalid case distinguishable for the error message). Field errors carry no value. `IssueNotesSettings` has an opaque `Debug` (as `opaque_debug!` in `sections.rs:29-37`).

#### 3. Settings section "Notatki"

**File**: `src-tauri/src/settings/sections.rs`, `src-tauri/src/settings/commands.rs`, `src-tauri/src/settings/validator_tests.rs`, `src-tauri/src/settings/save_tests.rs`

**Intent**: Add the ninth section `issueNotes`, owning one block key, following the `autostart` and `notices` sections. Saving it needs no subsystem wake: the command reads settings on each click.

**Contract**: `SectionInput::IssueNotes(IssueNotesForm)` (a tuple variant, as the others) with `IssueNotesForm { folder: String, file_name: String }` (camelCase). It needs entries in `name()`, `block_keys()`, `read_*`, `check_block`, `blocks()`, and joins the existing no-op arm (`Reminders | Notices | Autostart`) of `apply_saved` in `settings/commands.rs`. Both fields empty save as an absent block, which means "not configured". Exactly one field empty is a field error from the validator.

**File**: `src/settings/types.ts`, `src/settings/useSettings.ts`, `src/settings/SettingsDialog.tsx`, `src/settings/sections/IssueNotesSection.tsx` (new), `src/settings/api.ts`

**Intent**: Mirror the section in TS and render it with the existing `controls.tsx`. It has two text fields, "Folder notatek zgłoszeń" and "Wzór nazwy pliku". A hint lists the placeholders and recommends `{iid}` because titles change.

**Contract**: `SectionId` gains `"issueNotes"`, and `LABELS.issueNotes = "Notatki"`. The form type mirrors `IssueNotesForm`, and field errors map through `fieldErrors.ts`.

### Success Criteria:

#### Automated Verification:

- Validator tests cover an accepted block, a relative folder, an empty folder, a pattern without `{iid}`/`{title}`, an unknown placeholder, a pattern with `\` or `/`, a pattern ending in `.md`, a pattern over 120 characters, and a form with exactly one field empty: `cargo test` in `src-tauri/`
- Save tests cover saving `issueNotes`: unknown top-level keys and order are kept, and a block changed on disk is refused: `cargo test`
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass
- `npm run lint`, `npm run format:check` and `npm run build` pass

#### Manual Verification:

- The settings dialog shows "Notatki" as the ninth section. Saving a folder and a pattern writes the `issueNotes` block, and reopening shows them.
- An invalid pattern shows field errors that contain no typed value.
- The PRD, AGENTS.md and roadmap read consistently: the same exception, nowhere wider.
- Before Phase 2 starts, the user confirms how Helper App names an issue note and lays out its frontmatter, from one real note or from Helper App's code. This plan records the shape with an invented example only (no work data). `file_stem`'s sanitising rule (remove or replace which characters) and `stub`'s key order are set to match it.

**Implementation Note**: After automated verification passes, pause for manual confirmation before Phase 2.

---

## Phase 2: Opening a note in Rust

### Overview

Add the `issue_notes` module and the `open_issue_note` command: resolve the issue, find or create its note, open it in Obsidian.

### Changes Required:

#### 1. Pure rules

**File**: `src-tauri/src/issue_notes/rules.rs` (new)

**Intent**: Deterministic, fully unit-tested functions with no IO.

**Contract**:
- `file_stem(pattern, NoteFields) -> Result<String, StemError>`
  - `NoteFields { iid: u64, project: &str, title: &str }`, where `project` is the last segment of the reference's project path (`group/sub/proj#12` gives `proj`).
  - The title is sanitised first: `\ / : * ? " < > | # ^ [ ]` and control characters are removed, whitespace runs are collapsed to one space, and leading or trailing spaces and dots are trimmed. This is the default. If the Phase 1 Helper App check shows another rule (for example a replacement character), that rule wins.
- `parse_issue_reference(reference) -> Option<(u64, String)>` returns the iid and the last project segment for an issue reference (`group/sub/proj#12` gives `(12, "proj")`). It returns `None` for a merge request (`!`), a missing or zero iid, or an empty project.
  - The stem is checked after substitution. It is an error if empty, over 200 characters, or a reserved Windows name (`CON`, `NUL`, `COM1`…).
- `stub(StubFields) -> String`, where `StubFields` holds the title, the web URL (optional), the label names and the milestone (optional). It returns YAML frontmatter with keys in this order:
  - `Status: []`
  - `Milestone: "<m>"`, or empty when there is none
  - `Priority:` (empty)
  - `Labels:` as a block list of double-quoted names, or `[]`
  - `Today:` (empty)

  Then `# <title>` and, when present, the web URL on its own line. Strings are YAML double-quoted with `\` and `"` escaped. Line endings are `\n`.
- `obsidian_open_uri(abs_path: &Path) -> String`: `obsidian://open?path=` followed by the UTF-8 bytes of the path, percent-encoded. Only RFC 3986 unreserved characters (`A-Z a-z 0-9 - . _ ~`) are kept.
- `iid_prefix(pattern) -> Option<String>` (added 2026-11-30, user decision after 1.8): when the pattern starts with `{iid}`, returns the literal text that follows it up to the next placeholder (for `{iid} {title}` that is `" "`). Otherwise `None`, and find-by-iid is off.
- `matches_iid(file_name: &str, iid: u64, sep: &str) -> bool`: true for a name ending in `.md` (case-insensitive) whose stem is exactly `<iid>`, or starts with `<iid><sep>` when `sep` is not empty. `123 x.md` matches 123; `1234 x.md`, `123x.md` (sep `" "`) and `123 x.txt` do not.

#### 2. IO and the open seam

**File**: `src-tauri/src/issue_notes/mod.rs` (new)

**Intent**: Check the folder, find or create the note, then open it through a seam that tests replace.

**Contract**: `ensure_note(settings, fields, stub: Option<StubFields>) -> Result<(PathBuf, Created), EnsureError>`:
- returns `FolderMissing` if `folder` is not an existing directory;
- builds the path `folder.join(stem + ".md")`;
- if the file exists, it is opened;
- if it is missing and find-by-iid is on (`iid_prefix` is `Some`), lists the names of the regular files directly in `folder` (`read_dir`, no recursion, no file is opened or read). Exactly one name passing `matches_iid` is opened as the note and never written. Two or more give `AmbiguousNote` and nothing is created or opened. A `read_dir` failure gives `FolderMissing`. No match goes on below;
- if it is missing and `stub` is `None` (open-only), returns `NoteMissing` and creates nothing;
- otherwise it is created with create-new and the stub (`AlreadyExists` counts as existing; any other error is `CreateFailed`).

A trait `NoteOpener { fn open(&self, uri: &str) -> Result<(), ()> }` has a Tauri implementation that calls `app.opener().open_url(uri, None::<&str>)` and a test fake that records the URIs.

#### 3. Command and errors

**File**: `src-tauri/src/issue_notes/commands.rs` (new), `src-tauri/src/gitlab_refresh.rs`, `src-tauri/src/todo/mod.rs`, `src-tauri/src/lib.rs`

**Intent**: `open_issue_note(reference)` loads `issueNotes`, parses the reference, finds the best source for the note's fields, runs `ensure_note` inside `spawn_blocking`, then opens it. Read-only lookups on `GitlabRefreshState` return the fields without taking the hide gate (taking only `kept_full` on its own keeps the lock order).

**Contract**:
- `#[tauri::command] async fn open_issue_note(app, reference: String) -> Result<(), IssueNoteError>`.
- `parse_issue_reference` returning `None` gives `NotInList` (a merge request or a malformed reference never reaches the disk).
- Lookup order, first hit wins:
  1. `GitlabRefreshState::issue_note_item(&str) -> Option<GitlabItem>` matches `reference` exactly among `kept_full.issues`, and then among `snapshot().closed.items` (issues only). A hit gives the full fields and a stub, so a missing note may be created.
  2. `todo::gitlab_issue_title(store, reference) -> Result<Option<String>, StoreError>` (new, read-only, called through `with_store` inside `spawn_blocking`) finds a GitLab issue entry with that reference in the To do list. A hit gives the title only and no stub, so the note is opened if it exists and never created. A store error is logged by kind and treated as no hit.
  3. No hit at all: `ListUnavailable` when `kept_full` is `None`, otherwise `NotInList`.
- `EnsureError::NoteMissing` from an open-only call maps to `ListUnavailable` when `kept_full` is `None`, otherwise to `NotInList`.
- `IssueNoteError` (`thiserror` + `Serialize`, `#[serde(tag = "kind", content = "detail")]`) has the variants `NotConfigured`, `InvalidSettings`, `FolderMissing`, `ListUnavailable`, `NotInList`, `InvalidName`, `AmbiguousNote`, `CreateFailed`, `OpenFailed`, none carrying a value.
- The command is registered in `generate_handler!`. Logs name only the variant.

### Success Criteria:

#### Automated Verification:

- `rules.rs` unit tests (invented data only) cover:
  - patterns `{iid}`, `{iid} {title}` and `{project}-{iid}`;
  - a title with every removed character and with leading or trailing dots and spaces;
  - a title that sanitises to empty, giving `InvalidName` when the pattern is `{title}` alone;
  - a reserved name;
  - the stub with and without milestone, labels and URL, and with `"` and `\` in a label;
  - the URI for a path with spaces, a drive colon, backslashes and non-ASCII letters;
  - `iid_prefix` for `{iid} {title}`, `{iid}`, `{title} {iid}` and `{project}-{iid}`, and `matches_iid` for the matching and non-matching names listed in its contract;
  - `parse_issue_reference` for a nested project path, a merge request reference, a zero iid and a missing `#`.
- `mod.rs` tests on a `tempfile` folder cover:
  - a missing folder gives `FolderMissing` and nothing is created;
  - an existing note is opened and its bytes are unchanged;
  - a missing note is created once with the stub, and a second call opens it without rewriting it;
  - with `{iid} {title}`, an existing `<iid> <old title>.md` is found and opened when the title changed: its bytes are unchanged and no second note is created;
  - two files matching the iid give `AmbiguousNote`, and nothing is created or opened;
  - `<iid>0 other.md` (a longer iid) is not taken for `<iid>`;
  - an open-only call (no stub) on a missing note gives `NoteMissing` and creates nothing;
  - the fake opener records exactly one URI per call.
- Command-level tests with a seeded `GitlabRefreshState` and a test store cover:
  - `NotInList` for an unknown reference;
  - `NotInList` for a merge request reference;
  - an issue only in the closed section creates its note;
  - with no kept list, a To do issue entry whose note exists opens it, and one without a note gives `ListUnavailable` and creates nothing;
  - `ListUnavailable` with no kept list and no To do entry;
  - `NotConfigured` without the block.
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass

#### Manual Verification:

- With a test folder registered as an Obsidian vault, calling the command from DevTools (`invoke("open_issue_note", { reference })`) creates the missing note once and opens it in Obsidian in the right vault. A second call opens the same note.

**Implementation Note**: After automated verification passes, pause for manual confirmation before Phase 3.

---

## Phase 3: UI in GitLab and To do

### Overview

The issue title opens the note, the web page gets its own icon button, and failures show in the view's `Notice`.

### Changes Required:

#### 1. API and types

**File**: `src/gitlab/api.ts`, `src/gitlab/types.ts`

**Intent**: One typed function for the command and a message helper for the error union.

**Contract**:
- `openIssueNote(reference: string): Promise<void>`.
- `IssueNoteError` is a tagged union on `kind`, mirroring the Rust enum.
- `issueNoteErrorMessage(e)` returns calm Polish text:
  - "Notatki nie są skonfigurowane"
  - "Folder notatek nie istnieje"
  - "Zgłoszenia nie ma na bieżącej liście GitLaba"
  - "Nie udało się utworzyć notatki"
  - "Nie udało się otworzyć Obsidiana"
  - "Kilka notatek pasuje do tego zgłoszenia" (for `AmbiguousNote`)
  - and so on for the other variants.

#### 2. GitLab view rows

**File**: `src/gitlab/GitlabView.tsx`, `src/gitlab/useGitlab.ts`

**Intent**: For `kind === "issue"`, the title button calls `openIssueNote(item.reference)` and does not depend on `webUrl`. This covers every section rendered by `GitlabTable`, the "Zamknięte" section included, because the command finds closed issues too. A `Button` with the `external` icon ("Otwórz w GitLabie") opens `webUrl` when it is set. Merge requests keep the title-opens-web behaviour. Errors go to the existing `actionError` `Notice`. A "not configured" error adds a button that calls `openAt("issueNotes")` from `useSettingsDialog()`.

**Contract**: `RowActions` gains `openNote(reference)`. `useGitlab` gains a note-open action that sets `actionError` on failure. It does not mark the row busy and does not refresh.

#### 3. To do rows

**File**: `src/todo/TodoView.tsx`

**Intent**: GitLab issue entries (`entry.kind === "gitlab"`, issue kind) get the same title-opens-note behaviour and an external button for `webUrl`. GitHub, merge request and own entries are unchanged. Errors show in the view's existing error `Notice`.

**Contract**: The To do view reuses `openIssueNote` and `issueNoteErrorMessage` from `src/gitlab/api.ts`, with no second copy.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check` and `npm run build` pass with zero errors
- `cargo test` still passes

#### Manual Verification:

- In "Praca (GitLab)":
  - clicking an issue title with an existing note opens it in Obsidian;
  - with no note, the click creates it once (the stub's frontmatter matches a real Helper App note) and opens it;
  - the external button opens the GitLab page;
  - an issue in the "Zamknięte" section opens or creates its note the same way;
  - merge request titles still open the web page.
- In "To do", a GitLab issue entry behaves the same. An entry no longer on the GitLab lists opens its existing note; without a note it shows "Zgłoszenia nie ma na bieżącej liście GitLaba" and creates nothing.
- Not configured and missing folder both show their message and create nothing:
  - With the block removed, a click shows "Notatki nie są skonfigurowane" with a button that opens the "Notatki" settings section.
  - With the folder renamed on disk, a click shows "Folder notatek nie istnieje" and the folder is not recreated.
- The app log shows no title, path or vault name after these runs.
- In a built app (`npm run tauri build -- --debug --no-bundle`), the DevTools console shows no CSP violation.

**Implementation Note**: After automated verification passes, pause for manual confirmation.

---

## Testing Strategy

### Unit Tests:

- Pure rules: pattern rendering, title sanitisation, reserved names, stub YAML escaping, URI percent-encoding.
- Settings validator: each rejection path, and that field errors carry no value.

### Integration Tests:

- `ensure_note` against `tempfile` folders: missing folder, existing note left byte-identical, create-once.
- Command-level lookup against a seeded kept GitLab list, its closed section and a test To do store, with a fake opener.

### Manual Testing Steps:

1. Create a test vault folder in Obsidian with an empty `Issues` folder (invented content only). Set it as `issueNotes.folder` with pattern `{iid} {title}`.
2. Click an issue in "Praca (GitLab)". Check that a note appears, Obsidian opens it, and its frontmatter matches a Helper App note.
3. Click again. Check that the same note opens and its file timestamp is unchanged.
4. Use the external button and check that the GitLab page opens.
5. Repeat from "To do". Then rename the folder and remove the block, and check both error messages.

## Performance Considerations

There is one `stat`, plus at most one create, per click. No background disk access.

## Migration Notes

None. The block is optional, and older settings files load unchanged.

## Open Risks & Assumptions

- Helper App's note shape, confirmed by the user in Phase 1 (1.8, 2026-11-30), invented example: issue #123 "Fix login: timeout" in project `shop` is `123 Fix login timeout.md`. That is the pattern `{iid} {title}`; characters a file name cannot hold are removed (the plan's default sanitising rule). The frontmatter order is `Status` (list), `Milestone`, `Priority`, `Labels` (list), `Today`, as the stub writes it. Phase 3 compares a created stub with a real note again.
- With `{title}` in the pattern, renaming an issue on GitLab would make the app miss the old note. Helper App uses `{iid} {title}`, so find-by-iid (user decision, 2026-11-30) covers it: a missing exact name falls back to the one file in the folder named `<iid> …`. A pattern with `{title}` that does not start with `{iid}` keeps the risk.
- Helper App may later sync over a note the app created. Whether it overwrites, merges or duplicates is Helper App's behaviour and outside this app.
- When Obsidian is not installed, Windows may show its own "choose an app" dialog instead of returning an error. Then `OpenFailed` is not shown. This is accepted.
- A To do entry whose project moved keeps its old reference (`todo/mod.rs:70-71`). With `{project}` in the pattern, its note is looked up under the old project name.

## Addendum: implementation review fixes (2026-11-30)

These replace the Phase 2 and 3 contracts where they differ (`reviews/impl-review.md`, F1–F5).

- Find-by-iid (pattern starting with `{iid}`) matches everything the pattern renders except `{title}`, the only wildcard, case-insensitively. `iid_prefix` and `matches_iid` are now `finds_by_iid` and `matches_any_title`.
- A note named exactly after another listed project's issue with the same iid is skipped. If such an issue is listed and a candidate still remains, nothing is opened or created (`AmbiguousNote`, "Nie można wskazać jednej notatki dla tego zgłoszenia"). Known limit: an issue that is on no GitLab list cannot be told apart.
- `file_stem` shortens a long title to fit instead of returning an error.
- Opening a note has its own in-flight guard in both views, and the To do notice carries the settings button when notes are not configured.

## References

- Vault boundary: `context/foundation/prd.md:53, 78, 188, 199, 225`, `AGENTS.md:10, 13`, `context/foundation/roadmap.md:213`
- Vault layout: `notes/idea.md:28, 70`
- Rust-side open pattern: `src-tauri/src/settings_file.rs:35-54`, `src-tauri/src/backups_folder.rs:27-48`
- Kept list lookup: `src-tauri/src/gitlab_refresh.rs:152-190`
- GitLab item: `src-tauri/src/gitlab/mod.rs:66-103`
- GitLab row and title click: `src/gitlab/GitlabView.tsx:97-251`
- GitHub external button: `src/github/GithubView.tsx:148-158`
- To do rows: `src/todo/TodoView.tsx:287-331`
- Settings sections: `src-tauri/src/settings/sections.rs`, `src-tauri/src/settings/commands.rs:180-311`
- Earlier "Open in Obsidian" idea (FR-014, dropped in the v1 re-scope): `context/foundation/archive/shape-notes-2026-11-22-2031.md:153-154`
- Obsidian URI: obsidian.md/help, "Obsidian URI"

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: Rules and the "Notatki" setting

#### Automated

- [x] 1.1 Validator tests for the issueNotes block pass — 519c29c
- [x] 1.2 Save tests for the issueNotes section pass — 519c29c
- [x] 1.3 cargo fmt and clippy pass — 519c29c
- [x] 1.4 npm lint, format:check and build pass — 519c29c

#### Manual

- [x] 1.5 Settings dialog shows and saves the Notatki section — 519c29c
- [x] 1.6 Invalid pattern shows value-free field errors — 519c29c
- [x] 1.7 PRD, AGENTS.md and roadmap state the same narrow exception — 519c29c
- [x] 1.8 Helper App note name and frontmatter shape confirmed and recorded — 519c29c

### Phase 2: Opening a note in Rust

#### Automated

- [x] 2.1 rules.rs unit tests pass — b03f905
- [x] 2.2 ensure_note tests on temporary folders pass — b03f905
- [x] 2.3 Command-level lookup tests pass — b03f905
- [x] 2.4 cargo fmt, clippy and test pass — b03f905

#### Manual

- [x] 2.5 Command creates a missing note once and opens it in the right Obsidian vault — b03f905

### Phase 3: UI in GitLab and To do

#### Automated

- [x] 3.1 npm lint, format:check and build pass — 65968da
- [x] 3.2 cargo test still passes — 65968da

#### Manual

- [x] 3.3 GitLab view: title opens or creates the note (closed section too), external button opens the web page, MRs unchanged — 65968da
- [x] 3.4 To do: GitLab issue entry opens the note, entry off the list opens only an existing note — 65968da
- [x] 3.5 Not configured and missing folder show their messages and create nothing — 65968da
- [x] 3.6 App log carries no title, path or vault name — 65968da
- [x] 3.7 Built app shows no CSP violation — 65968da
