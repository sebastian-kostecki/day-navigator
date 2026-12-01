# Mailbox rules ("Poczta") Implementation Plan

## Overview

The user keeps a set of IMAP mailboxes tidy with the `email:clean` command of the work Helper App (PHP): per mailbox, rules that delete mail from a sender pattern (optionally only older than some age) and rules that move mail from a sender pattern to another folder, run at `work:start`. This change brings that capability into Day Navigator: a new "Poczta" view to add mailboxes and their rules, passwords kept in Windows Credential Manager, a Rust IMAP client with verified TLS, and a background run after every successful work START plus an on-demand "Uruchom teraz". Deleting means moving to the server's Trash, never a permanent delete.

## Current State Analysis

- Nothing in the app touches mail: no IMAP or TLS crate in `src-tauri/Cargo.toml`, no FR, slice or parked item about mail (`context/foundation/prd.md`, `context/foundation/roadmap.md`). "Skrzynka" in the PRD (`prd.md:212,239`) is the PRD v2 quick-capture inbox, not email.
- The feature crosses three written rules that must change first, as `issue-notes` did (rules land in Phase 1 before code):
  - "No secrets anywhere" — `AGENTS.md:7`, `prd.md:204` (NFR), `prd.md:223` (Access Control: "Zero własnych haseł, tokenów i kluczy").
  - The read-only posture toward external services — `AGENTS.md:8`, `prd.md:191`, `prd.md:229` (worded for GitLab/GitHub only, but it is the app's stance).
  - The exhaustive list of app writes outside configured folders — `AGENTS.md:13`; and the `notices` rule "gates three toasts only" — `AGENTS.md:11`.
- Helper App reference behaviour (read for the model only, nothing copied): mailbox config is `email → {hostname, username, password, delete_rules[{from, before}], move_rules[{from, folder}]}`; `from` is an exact address or a `*`/`?` wildcard matched case-insensitively against the sender address; delete rules run before move rules, on INBOX only; delete marks seen and flags `\Deleted`; connection uses `/imap/ssl/novalidate-cert` on 993.
- Settings: nine sections as `SectionInput` variants (`src-tauri/src/settings/sections.rs:141-152`), each with a validator, `block_keys` (`:467-479`), `blocks()` (`:500`), `check_block` (`:387-402`); the writer is `save_section` (`src-tauri/src/settings/commands.rs:182-235`) with `apply_saved` side effects (`:254-293`). Adding a block needs no version bump (`SUPPORTED_VERSION = 1`, `src-tauri/src/settings.rs:41`; unknown keys kept). `FieldError` carries one `index` only (`src-tauri/src/settings/field_error.rs:13-16`), so a nested "rule 2 of mailbox 3" error has no home yet. List validation precedent: `validate_github` (`src-tauri/src/settings.rs:209-242`); self-contained block module precedent: `src-tauri/src/settings/issue_notes.rs`.
- UI lists: settings only edit flat string lists as chips (`ListSetting`, `src/settings/sections/controls.tsx`); no control edits a list of structured rows.
- Views: `type View` and `VIEWS` in `src/App.tsx:20-30`, render lines `:89-94`, digit hotkeys from order (`:49-68`); header kitchen gate list `src/kitchen/HeaderKitchen.tsx:18`.
- Work START: `start_timer` (`src-tauri/src/work_time/commands.rs:141-149`) is the one START path for the header and the tray (`src-tauri/src/runtime.rs:283-286`).
- Store: latest migration is v17 (`src-tauri/src/store/schema.rs:356-378`), which rebuilt `events` to extend its `kind`/`source_id` CHECK lists — the template for v18.
- Health: `SourceId` (`src-tauri/src/health/mod.rs:26-41`); source-problem toasts for external sources are gated by `notices.sourceProblems` in `filter_transitions` (`src-tauri/src/health/mod.rs:227-240`).
- Background-thread precedent with wake channel: `gitlab_refresh.rs` / `breaks::wake`; shared skeleton `source_refresh.rs`.

## Desired End State

- A "Poczta" tab in the header opens a view listing mailboxes. Each mailbox has a label, host, port (default 993), username, an enabled switch, an optional Trash folder (default: the server's `\Trash`), an ordered list of delete rules (`from` pattern, optional "starsze niż N dni") and an ordered list of move rules (`from` pattern, target folder picked from the server's folder list). "Zapisz" writes the `mail` block of `settings.json` through `save_settings_section`.
- "Ustaw hasło" stores a mailbox's password in Windows Credential Manager; the view shows only "hasło zapisane" / "brak hasła"; the password never comes back to the webview, never lands in `settings.json`, logs or errors.
- After every successful work START (header or tray), and on "Uruchom teraz", a background worker connects to each enabled mailbox over verified TLS, reads sender and date of INBOX messages, and for each message applies the first matching delete rule (move to Trash, mark seen) or else the first matching move rule (move to folder). Missing target folders skip that rule with an error; nothing is created on the server.
- The view shows per mailbox: last run time, counts trashed/moved, per-rule errors, or the connection/auth error. One event-log line per run carries totals only. "Poczta" is a health source in "Źródła" and the tray; its failures toast through the existing source-problem notice.
- PRD carries the new FRs and narrowed constraints; AGENTS.md carries the exceptions and the module boundaries.

Verify: `cargo test`, the lint/format/build gates, the kitchen header gate (168/168), and a manual run against a real mailbox with a throwaway rule.

### Key Discoveries:

- Rules-first precedent: `context/archive/2026-11-30-issue-notes/plan.md:54,76-101` (FR + AGENTS exception in Phase 1).
- Section wiring touch points: `src-tauri/src/settings/sections.rs:141,167,222,387,452,467,500`; `src/settings/types.ts:6-96`.
- One START path: `src-tauri/src/work_time/commands.rs:141-149` (the STOP comment at `:151-153` shows how side effects hang off it).
- Event table rebuild pattern: `src-tauri/src/store/schema.rs:356-378` (v17).
- Source-problem gating: `src-tauri/src/health/mod.rs:227-240`.
- The helper's `novalidate-cert` is deliberately not carried over.

## What We're NOT Doing

- No permanent delete: no `EXPUNGE` of anything except, in the no-`MOVE` fallback, the exact UIDs the app just copied (via `UID EXPUNGE`).
- No preview / dry-run mode (decided: rules act directly; Trash makes mistakes recoverable).
- No subject, body, size or flag matching — sender address pattern only; no absolute "before date".
- No folders other than INBOX as a source; no creating folders on the server; no periodic runs.
- No toggle to skip certificate verification; no STARTTLS / plain port 143.
- No new `notices` switch and no summary toast after a run.
- No importing the Helper App's `config/mailboxes.php`; the user re-enters mailboxes and disables the helper's `email:clean` themselves.
- No mail section in the settings dialog: the `mail` block is edited only from "Poczta" (the dialog keeps nine sections).
- No persisted per-mailbox run history beyond today's event log; last results live in memory.
- No OAuth (Gmail/Microsoft 365 XOAUTH2); password login only.

## Implementation Approach

Rules and documents first, then pure logic, then IO behind seams, then the worker, then the UI — each layer testable before the next. All IMAP and Credential Manager access sits behind traits (`MailSession`, `CredentialStore`) with in-memory fakes, so `cargo test` never touches a real server or the real credential vault (same pattern as `autostart`'s `RunEntry` fake and `cli`'s `fake-cli`). The settings block reuses the hardened writer; the view edits a draft of the whole block and saves it like a settings section.

## Critical Implementation Details

- **Timing & lifecycle** — START must never wait on IMAP: `start_timer` only wakes the mail worker after the domain write succeeded. The worker runs one pass at a time; wakes during a pass coalesce into at most one follow-up pass. A pass re-reads the `mail` block at its start, so a save mid-run applies next time.
- **MOVE fallback ordering** — prefer `UID MOVE` (RFC 6851). Without `MOVE`, use `UID COPY` → `UID STORE +FLAGS (\Deleted)` → `UID EXPUNGE` for exactly those UIDs, which needs `UIDPLUS`. With neither capability the mailbox's actions are skipped with an error; a plain `EXPUNGE` would also purge messages the user flagged `\Deleted` elsewhere.
- **One action per message** — the pure planner takes the fetched `(uid, from address, internal date)` list and returns one action per message: first matching delete rule whose age condition holds → Trash; otherwise first matching move rule → folder; otherwise none. Rule order in the list is significant and the UI can reorder rows.
- **Credential keys** — a mailbox's credential target is `com.sebas.day-navigator/mail/<lowercase username>@<lowercase host>`. Changing host or username makes it a new mailbox ("brak hasła"); after a successful save, credentials under the app prefix whose key is no longer in the block are deleted.
- **Debug & observability** — logs carry error kinds and counts only; never host, username, folder names, sender addresses, patterns or labels (all work data). Forms holding these use `opaque_debug!`.

## Phase 1: Rules, exceptions and the mail settings block

### Overview

Write the exceptions into the PRD and AGENTS.md, then add the `mail` block (validator, writer section, TS mirror) and the pure matching/planning rules, all unit-tested. No IO yet.

### Changes Required:

#### 1. PRD

**File**: `context/foundation/prd.md`

**Intent**: Give the feature a written scope and narrow the rules it crosses, so code lands against written exceptions.

**Contract**: New heading `### Poczta (zmiana \`email-management\`)` after "Notatki zgłoszeń" with `[new] FR-028` (manage mailboxes and ordered delete/move rules by sender pattern, delete = move to Trash, password in Windows Credential Manager) and `[new] FR-029` (rules run after a successful START and on demand; results per mailbox; failures as source "Poczta"). Narrow consistently: Constraints "Integracje" (IMAP over verified TLS to configured hosts), "Zachowane reguły repozytorium" and NFR "Dane pracy…" (the one stored secret: IMAP passwords in Windows Credential Manager, never in app files/settings/repo/logs), `## Access Control Changes` (replace "No access control changes" with the Credential Manager exception), Non-Goals "Funkcjonalne" (mail writes limited to moving INBOX messages to a configured folder or Trash; no permanent delete, no folder creation), "Helper App" line (its mailbox cleanup is replaced by FR-028/029; the app still neither calls nor reads it).

#### 2. AGENTS.md hard rules

**File**: `AGENTS.md`

**Intent**: Record the exceptions and the boundaries the code must keep.

**Contract**: Hard Rules: (a) secrets rule — the one exception is IMAP passwords in Windows Credential Manager under target prefix `com.sebas.day-navigator/mail/`, written/read/deleted only by `src-tauri/src/mail/credentials.rs`, never returned to the webview; (b) new mail rule — IMAP only from `src-tauri/src/mail/`, implicit TLS with certificate verification always on, source folder INBOX only, actions limited to move-to-folder and move-to-Trash (+`\Seen` on trashed), never create/delete/rename folders, never `EXPUNGE` except `UID EXPUNGE` of UIDs just copied; (c) write list (`AGENTS.md:13`) — add the Credential Manager entries and note the `mail` block; (d) notices rule — source problems cover GitLab, GitHub and mail; (e) work data — mailbox labels, hosts, usernames, folder names and sender patterns are work data (never logs, tests, fixtures).

#### 3. Nested field errors

**File**: `src-tauri/src/settings/field_error.rs`, `src/settings/fieldErrors.ts`

**Intent**: Let a validator point at "mailbox 3, move rule 2, field folder" so the view can mark the exact row.

**Contract**: Add `path: Vec<usize>` to `FieldError` with `#[serde(skip_serializing_if = "Vec::is_empty")]`, set only through a new constructor (`new`/`at` leave it empty), so existing JSON is unchanged; TS `path?: number[]` (`src/settings/types.ts:131-136`). Semantics: `field` stays a static key built from known keys (`mail.mailboxes.deleteRules.from`), `path` holds the list positions from outer to inner (`[mailbox index, rule index]`), `index` stays `None` for these errors. Update the doc comment at `field_error.rs:7-10`. The Poczta view maps errors by `(field, path)`; the dialog's `sectionErrors` / `unmappedErrors` are untouched and never see `mail` errors.

#### 4. `mail` block validator

**File**: `src-tauri/src/settings/mail.rs` (new), `src-tauri/src/settings.rs` (module + re-export)

**Intent**: Validate and load the block the worker and view use.

**Contract**: `{"mail": {"mailboxes": [ {label, host, port, username, enabled, trashFolder|null, deleteRules: [{from, olderThanDays|null}], moveRules: [{from, folder}]} ]}}`. Limits: ≤ 10 mailboxes, ≤ 50 rules per list; `host` non-empty without scheme/whitespace; `port` 1–65535 (default 993); `username` non-empty; `(lowercase username, lowercase host)` unique across mailboxes; `from` non-empty, no whitespace, ≤ 254 chars, `*`/`?` allowed; `olderThanDays` null or 1–3650; `folder` non-empty and not `INBOX` (case-insensitive); `label` ≤ 60 chars. Missing block = no mailboxes. `load_mail(path)` for the runtime, checking `version` like `load_issue_notes`. Messages in Polish like the other validators.

#### 5. Writer section

**File**: `src-tauri/src/settings/sections.rs`, `src-tauri/src/settings/commands.rs`, `src/settings/types.ts`

**Intent**: Make `mail` savable through `save_settings_section` with the same conflict/invalid handling as the nine sections.

**Contract**: `SectionInput::Mail(MailForm)` with `opaque_debug!`; wire `SectionViews`, `read_mail`, `name()` = `"mail"`, `block_keys()` = `["mail"]`, `blocks()`, and an explicit `"mail"` arm in `check_block` (it falls back to `_ => Ok(())` at `sections.rs:400`, so the compiler won't catch a missing arm and a broken block would never be reported as `InvalidOnDisk`). `apply_saved` arm: emit the usual event only; Phase 2 adds credential pruning. It never wakes the mail worker — saving rules must not act on mail. TS: `SectionId` and `SectionForms` gain `mail`; add a `DialogSectionId` type (= `SectionId` without `"mail"`) used by `SECTION_IDS`, `LABELS` (`src/settings/SettingsDialog.tsx:20-30`) and `openAt` (`src/settings/SettingsDialogProvider.tsx:8`), so the dialog can't open a `mail` tab; `allFresh` (`src/settings/useSettings.ts:99-112`) and `FIELD_VALUES` (`src/settings/fieldErrors.ts:5-53`) get a `mail` entry (or are retyped over `DialogSectionId`).

#### 6. Pure rules

**File**: `src-tauri/src/mail/rules.rs` (new), `src-tauri/src/mail/mod.rs` (new)

**Intent**: The decision logic, free of IO.

**Contract**: `matches(pattern, address) -> bool` (case-insensitive; `*` any run, `?` one char; exact match without wildcards; address is the bare `local@domain`, display name ignored); `plan(messages: &[FetchedMessage{uid, from: Option<String>, internal_date}], rules, now) -> Vec<Action{uid, Trash{rule_index} | Move{rule_index, folder}}>` with the one-action-per-message order above; messages without a parseable sender get no action; "older than N days" means `internal_date < now - N days`.

### Success Criteria:

#### Automated Verification:

- Validator tests cover every limit and message, duplicate mailbox key, `INBOX` as target, nested error paths: `cargo test settings::`
- Save tests: `mail` saves atomically, keeps unknown keys and order, refuses on-disk change and invalid-on-disk without confirmation: `cargo test save_tests`
- Rules tests including property tests (pattern without wildcards ≡ case-insensitive equality; `*` matches everything; first-match ordering; age boundary at exactly N days): `cargo test mail::rules`
- `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass

#### Manual Verification:

- PRD and AGENTS.md wording reviewed: every narrowed line consistent with FR-028/029 and the exceptions, nothing else widened

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 2: Passwords and IMAP client

### Overview

Add the Credential Manager store and the IMAP session behind traits, with fakes, plus the commands the view needs before any run exists: set/clear password, password status, list folders.

### Changes Required:

#### 1. Credential store

**File**: `src-tauri/src/mail/credentials.rs` (new), `src-tauri/Cargo.toml`

**Intent**: The only code that touches Windows Credential Manager.

**Contract**: `trait CredentialStore { fn set(&self, key, secret) ; fn get(&self, key) -> Option<Secret>; fn delete(&self, key); fn keys(&self) -> Vec<String> }` over generic credentials with target `com.sebas.day-navigator/mail/<key>` (`CredWriteW`/`CredReadW`/`CredDeleteW`/`CredEnumerateW` with the prefix filter; `windows-sys` feature `Win32_Security_Credentials`, persistence `CRED_PERSIST_LOCAL_MACHINE`). `Secret` wraps the string, has opaque `Debug`, and is zeroed on drop where practical. In-memory `FakeCredentials` for tests (test-support only). Errors carry kind only.

#### 2. IMAP session

**File**: `src-tauri/src/mail/imap.rs` (new), `src-tauri/Cargo.toml`

**Intent**: The only code that speaks IMAP.

**Contract**: `trait MailSession { fn folders(&mut self) -> Result<Vec<Folder{name, is_trash}>>; fn fetch_inbox(&mut self) -> Result<Vec<FetchedMessage>>; fn trash(&mut self, uids, trash_folder) -> Result<()>; fn move_to(&mut self, uids, folder) -> Result<()>; fn logout(self) }` and `fn connect(host, port, username, &Secret) -> Result<impl MailSession>`. Implicit TLS on the configured port, certificate verified against the Windows store (native-tls/SChannel), connect and read timeouts 30 s. `fetch_inbox` selects INBOX and fetches `UID INTERNALDATE BODY.PEEK[HEADER.FIELDS (FROM)]` (peek: never sets `\Seen`). `trash` = `UID STORE +FLAGS (\Seen)` then move. Move per the MOVE / UIDPLUS fallback in Critical Implementation Details. `is_trash` from the `\Trash` special-use attribute. Error kinds: `Unreachable`, `Tls`, `Auth`, `FolderMissing`, `NoTrash` (no `\Trash` folder and no `trashFolder` set: delete rules are skipped with this error, move rules still run), `NoMoveSupport`, `Protocol`. Crate choice (candidate: `imap` 2.x sync client + `native-tls`) must pass `cargo audit`; `FakeSession` in tests records calls. In `src-tauri/src/lib.rs` add `.level_for(<imap crate>, Off)` (and for the TLS crate if it logs) to the plugin-log builder (`lib.rs:159-166`, global level Warn), so dependency warnings carrying hosts or server responses never reach the app log.

#### 3. Commands

**File**: `src-tauri/src/mail/commands.rs` (new), `src-tauri/src/lib.rs`, `src/mail/api.ts`, `src/mail/types.ts`

**Intent**: What the view calls before the worker exists.

**Contract**: `set_mail_password({host, username, password})`, `clear_mail_password({host, username})`, `mail_password_status({mailboxes: [{host, username}]}) -> Vec<{key, saved}>` for the mailboxes the view passes (the draft, so a new mailbox shows "hasło zapisane" before its first save), `list_mail_folders({host, port, username}) -> Vec<{name, isTrash}>` (draft values, stored password; blocking work in `spawn_blocking`). `MailError` enum with `#[serde(tag = "kind", content = "detail")]`, no values in detail. `apply_saved`'s `mail` arm now prunes credentials whose keys left the block.

### Success Criteria:

#### Automated Verification:

- Credential tests on `FakeCredentials` (set/get/delete/prune after save; key normalisation): `cargo test mail::credentials`
- Session-level tests on `FakeSession` (trash sets `\Seen` then moves; fallback path uses `UID EXPUNGE` only for copied UIDs; no MOVE and no UIDPLUS → `NoMoveSupport`; missing folder → `FolderMissing`): `cargo test mail::imap`
- Guard test: no `Debug`/`Display`/error output of `Secret` or of a `MailError` contains the password, host or username: `cargo test mail::`
- `cargo audit` passes with the new crates
- `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass

#### Manual Verification:

- `set_mail_password` then Windows "Menedżer poświadczeń" shows one generic credential under `com.sebas.day-navigator/mail/…`; `clear_mail_password` removes it
- `list_mail_folders` against a real mailbox returns its folders with Trash flagged; a wrong password returns `Auth`; a host with an invalid certificate returns `Tls`

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 3: Running and reporting

### Overview

The worker that runs the rules after START and on demand, its in-memory results, the event-log line, and the "Poczta" health source.

### Changes Required:

#### 1. Worker

**File**: `src-tauri/src/mail/engine.rs` (new), `src-tauri/src/lib.rs`

**Intent**: Run all enabled mailboxes in the background, one pass at a time.

**Contract**: `mail::start(app, settings_path)` spawns the thread at startup (like `work_reminders::start`); `mail::wake()` requests a pass; coalescing per Critical Implementation Details. A pass: `load_mail` → for each enabled mailbox: get password (missing → `NoPassword`), connect, fetch, `rules::plan`, execute grouped by target (Trash first, then each folder), collect per-rule errors, logout. A failing mailbox doesn't stop the others. Publishes `MailStatus { running, blockFingerprint, mailboxes: [{key, lastRunAt, trashed, moved, ruleErrors: [{list, index, kind}], error: kind|null}] }` and emits `mail-changed`. `blockFingerprint` is the fingerprint of the `mail` block the pass ran on; when it differs from the saved block's, the view shows that mailbox's rule errors as "z poprzedniej wersji reguł" instead of pinning them to rows (indices refer to the order at run time). Engine tests use `FakeSession` + `FakeCredentials` through an injectable connector.

#### 2. Triggers and commands

**File**: `src-tauri/src/work_time/commands.rs`, `src-tauri/src/mail/commands.rs`, `src-tauri/src/settings/commands.rs`

**Intent**: Hook the run to START and to the button.

**Contract**: `start_timer` calls `mail::wake()` right after `run(...).await?` (`work_time/commands.rs:145`), next to `notify`, so a refused START (`Err(AlreadyRunning)` from `work_time::start`, `work_time/mod.rs:280-285`) never reaches it. Not in `notify`, which also runs after edits. Commands `run_mail_now()` (wakes, returns at once) and `mail_status() -> MailStatus`. `apply_saved`'s `mail` arm doesn't trigger a run (saving rules must not act on mail by itself).

#### 3. Event log and migration
> Note (impl-review F7): the stored kind is `mailRun`, not `mail_run`, to match the other kinds.

**File**: `src-tauri/src/store/schema.rs`, `src-tauri/src/events/mod.rs`, `src/events/types.ts`, `src/todo/EventLogPanel.tsx`, `AGENTS.md`

**Intent**: One line per finished pass in today's event log.

**Contract**: Migration v18 rebuilds `events` like v17, adding kind `mail_run` and source id `mail` to the CHECK lists. `NewEvent::MailRun { trashed, moved, failed_mailboxes }` / `EventView` variant with `columns_of` and `view_of` arms, stored with source name "Poczta" and a `title` built from counts only (e.g. "do kosza 30, przeniesione 12, błędy 1"). Add `mail` to the `events::source_from_key` array (`events/mod.rs:175-186`) — not compiler-enforced, and a missing entry reads back as `Damaged`, which fails the whole `list_today`. TS: `EventEntry` union member and `EventSourceId` (`src/events/types.ts:8-32`) and a case in the exhaustive switch of `rowOf` (`src/todo/EventLogPanel.tsx:19-54`). AGENTS.md's event-log wording gains "`mail_run`: kind, local time and run counts only" in this phase, with the code.

#### 4. Health source

**File**: `src-tauri/src/health/mod.rs`, `src-tauri/src/health/probe.rs`, `src/health/`

**Intent**: Failures surface in "Źródła" and the tray and toast via the existing notice.

**Contract**: `SourceId::Mail` key `mail`, label "Poczta", added to `probe_round` (`runtime.rs:512-538`) as a published snapshot like `gitlab_status`/`github_status`: before the first pass it is `Starting` → absent; with no enabled mailbox it is `NotConfigured` ("NIESKONFIGUROWANE", left out of the "X z N" count, as GitHub without repos — `src/health/sourceView.ts:79-126`); otherwise ok when every enabled mailbox's last pass had no `error`, else the first failing mailbox's error kind (rule errors alone are not a source error). `filter_transitions` gates `Mail` with `notices.sourceProblems` alongside GitLab/GitHub. Also: new error kinds in `short_reason` (`health/mod.rs:201-225`, Polish reasons), `CARD_SOURCES` if Poczta gets a card (`sourceView.ts:102-106`), and the `source_keys_are_stable` / source-problems tests (`health/mod.rs:450-512`).

### Success Criteria:

#### Automated Verification:

- Engine tests: rules applied in order; one failing mailbox doesn't block others; missing password → `NoPassword`; wake during a pass yields exactly one follow-up pass; disabled mailbox skipped: `cargo test mail::engine`
- START hook: `mail::wake()` sits right after `run(...).await?` in `start_timer` (code review); a refused START returns `AlreadyRunning` before it (existing domain test): `cargo test --test work_time`
- Migration v18 applies on a v17 database with existing events preserved (crash harness), and a `mail_run` event reads back via `list_today`: `cargo test store`
- Health tests: `Mail` key, gating by `sourceProblems`, `NotConfigured` with no enabled mailbox: `cargo test health`
- `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass

#### Manual Verification:

- With one real mailbox and a throwaway rule (a sender you control), START from the header moves the test message to the target folder and a second test message to Trash; START from the tray does the same; "Źródła" shows "Poczta" ok
- A wrong stored password makes "Poczta" an error in "Źródła" and a source-problem toast appears (and doesn't with `sourceProblems` off)

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 4: Poczta view and docs

### Overview

The screen to manage mailboxes and rules, the reusable row editor, the header tab, and the remaining docs.

### Changes Required:

#### 1. Row editor control

**File**: `src/components/RowList/` (new: `RowList.tsx`, `RowList.css`)

**Intent**: A shared control for an ordered list of structured rows: add, remove, move up/down, per-row error.

**Contract**: Generic over the row type; renders each row through a render prop; buttons labelled in Polish with visible focus; `dn-` CSS prefix, tokens only.

#### 2. Feature folder

**File**: `src/mail/MailView.tsx`, `src/mail/useMail.ts`, `src/mail/api.ts`, `src/mail/types.ts`, view CSS

**Intent**: Manage mailboxes and rules and see results.

**Contract**: Loads `settingsView()` (`settings_view` returns all sections; keep `sections.mail` and its `fingerprints`) and edits a draft of the `mail` form; "Zapisz" goes through the shared save hook (below) with section `mail`, handling `Conflict` / `InvalidOnDisk` (confirm replace via the shared `Dialog`) / `Invalid` (nested field errors on rows by `(field, path)`). Per mailbox: fields, enabled switch, "Ustaw hasło" (password input sent once, cleared after), "hasło zapisane / brak hasła", "Pobierz foldery" filling the Trash and move-target dropdowns (an unknown saved folder stays shown as-is, marked), delete and move `RowList`s. View-level "Uruchom teraz" (disabled while `running`), live `mail-changed` updates, per-mailbox last result and errors in Polish. Loading, error (via `ErrorState`) and data states; "no mailboxes" is an explicit empty message with "Dodaj skrzynkę". Password status and "Pobierz foldery" use the draft's host/username/port, so a new mailbox can be set up before its first save; only "Uruchom teraz" uses the saved block and says so when the draft differs.

#### 2a. Shared section save hook

**File**: `src/settings/useSectionSave.ts` (new), `src/settings/useSettings.ts`

**Intent**: One save flow for the dialog and Poczta instead of a second copy.

**Contract**: Move the save + `Conflict` + `InvalidOnDisk`/`replaceInvalid` flow out of `useSettings.ts:201-245` into a hook parameterised by section id, form and fingerprints, returning status, field errors and a confirm-replace action; `useSettings` uses it for the nine dialog sections with unchanged behaviour.

#### 3. Header tab

**File**: `src/App.tsx`, `src/kitchen/HeaderKitchen.tsx`

**Intent**: Reach the view from the header.

**Contract**: `View` gains `"mail"`, `VIEWS` gains "Poczta" (keep ≤ 9 for digit hotkeys); kitchen `ITEMS` updated; `window.measure()` reports 168/168 one row.

#### 4. Docs

**File**: `AGENTS.md`, design-system artifact

**Intent**: Keep agent guidance and the design system current.

**Contract**: Project Structure bullet for `src-tauri/src/mail/` (rules/imap/credentials/engine/commands; fakes for tests); Frontend note that the `mail` block is edited only from "Poczta" and saved through `useSectionSave`; `src/components/RowList/` published to the design system artifact.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check`, `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass

#### Manual Verification:

- Kitchen gate: `window.measure()` reports 168/168 one row with the "Poczta" tab
- Add a mailbox, set its password, fetch folders, add a delete rule with "starsze niż 30 dni" and a move rule, reorder rules, save; reopen the app and the config is intact in `settings.json` with no password in it
- Invalid input (empty pattern, `INBOX` target, duplicate mailbox) marks the exact row; on-disk conflict and invalid-on-disk prompts behave like the settings dialog
- "Uruchom teraz" shows running, then per-mailbox counts; the event log shows one "Poczta" line with counts only
- Built app (`npm run tauri build -- --debug --no-bundle`): DevTools shows no CSP violation
- Helper App's `email:clean` disabled by the user once Poczta covers the same mailboxes
- Settings dialog regression after the save-hook extraction: each of the nine sections still saves, shows field errors, and handles a conflict and invalid-on-disk confirm

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Testing Strategy

### Unit Tests:

- Wildcard matcher and planner (property tests on ordering and age boundary), validator limits and nested errors, credential key normalisation and pruning.

### Integration Tests:

- Engine passes over `FakeSession` + `FakeCredentials`; save → prune flow; migration v18 with the crash harness; START wiring. Invented data only (`anna@example.test`, `Foldery/Testy`).

### Manual Testing Steps:

1. Create a throwaway rule for a sender you control; send two test mails; START; check one landed in the target folder and one in Trash marked read.
2. Remove the target folder on the server; run; the rule shows "brak folderu", other rules still ran, no folder was created.
3. Point a mailbox at a host with a bad certificate; the run reports a TLS error, no password is sent.

## Performance Considerations

A pass fetches only the From header and INTERNALDATE of INBOX messages; for large inboxes (10k+) this is one bounded FETCH per mailbox per START. Actions are batched per target with UID sets. Everything runs on the worker thread; idle cost is zero between passes.

## Migration Notes

Store migration v18 (events CHECK rebuild). `settings.json` needs no version bump. Existing Helper App configuration is re-entered by hand; disable its `email:clean` after switching.

## References

- Helper App reference (work repo, read-only, nothing copied): `EmailCleanupService`, `config/mailboxes.php.example`
- Rules-first precedent: `context/archive/2026-11-30-issue-notes/plan.md`
- Registry exception precedent: `context/archive/2026-11-26-windows-autostart/plan.md`
- Settings writer: `src-tauri/src/settings/commands.rs:182-293`; sections `src-tauri/src/settings/sections.rs`
- START path: `src-tauri/src/work_time/commands.rs:141-149`
- Events rebuild: `src-tauri/src/store/schema.rs:356-378`
- Health gating: `src-tauri/src/health/mod.rs:227-240`

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: Rules, exceptions and the mail settings block

#### Automated

- [x] 1.1 Validator tests cover every limit and message, duplicate mailbox key, `INBOX` as target, nested error paths: `cargo test settings::` — b1cdf0b
- [x] 1.2 Save tests: `mail` saves atomically, keeps unknown keys and order, refuses on-disk change and invalid-on-disk without confirmation: `cargo test save_tests` — b1cdf0b
- [x] 1.3 Rules tests including property tests (pattern without wildcards ≡ case-insensitive equality; `*` matches everything; first-match ordering; age boundary at exactly N days): `cargo test mail::rules` — b1cdf0b
- [x] 1.4 `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass — b1cdf0b

#### Manual

- [x] 1.5 PRD and AGENTS.md wording reviewed: every narrowed line consistent with FR-028/029 and the exceptions, nothing else widened — 43764c9

### Phase 2: Passwords and IMAP client

#### Automated

- [x] 2.1 Credential tests on `FakeCredentials` (set/get/delete/prune after save; key normalisation): `cargo test mail::credentials` — 7f39b18
- [x] 2.2 Session-level tests on `FakeSession` (trash sets `\Seen` then moves; fallback path uses `UID EXPUNGE` only for copied UIDs; no MOVE and no UIDPLUS → `NoMoveSupport`; missing folder → `FolderMissing`): `cargo test mail::imap` — 7f39b18
- [x] 2.3 Guard test: no `Debug`/`Display`/error output of `Secret` or of a `MailError` contains the password, host or username: `cargo test mail::` — 7f39b18
- [x] 2.4 `cargo audit` passes with the new crates — 7f39b18
- [x] 2.5 `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass — 7f39b18

#### Manual

- [x] 2.6 `set_mail_password` then Windows "Menedżer poświadczeń" shows one generic credential under `com.sebas.day-navigator/mail/…`; `clear_mail_password` removes it — 43764c9
- [x] 2.7 `list_mail_folders` against a real mailbox returns its folders with Trash flagged; a wrong password returns `Auth`; a host with an invalid certificate returns `Tls` — 43764c9

### Phase 3: Running and reporting

#### Automated

- [x] 3.1 Engine tests: rules applied in order; one failing mailbox doesn't block others; missing password → `NoPassword`; wake during a pass yields exactly one follow-up pass; disabled mailbox skipped: `cargo test mail::engine` — 4774add
- [x] 3.2 START hook: `mail::wake()` sits right after `run(...).await?` in `start_timer` (code review); a refused START returns `AlreadyRunning` before it (existing domain test): `cargo test --test work_time` — 4774add
- [x] 3.3 Migration v18 applies on a v17 database with existing events preserved (crash harness), and a `mail_run` event reads back via `list_today`: `cargo test store` — 4774add
- [x] 3.4 Health tests: `Mail` key, gating by `sourceProblems`, `NotConfigured` with no enabled mailbox: `cargo test health` — 4774add
- [x] 3.5 `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass — 4774add

#### Manual

- [x] 3.6 With one real mailbox and a throwaway rule (a sender you control), START from the header moves the test message to the target folder and a second test message to Trash; START from the tray does the same; "Źródła" shows "Poczta" ok — 43764c9
- [x] 3.7 A wrong stored password makes "Poczta" an error in "Źródła" and a source-problem toast appears (and doesn't with `sourceProblems` off) — 43764c9

### Phase 4: Poczta view and docs

#### Automated

- [x] 4.1 `npm run lint`, `npm run format:check`, `npm run build` pass — fd8cea3
- [x] 4.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass — fd8cea3

#### Manual

- [x] 4.3 Kitchen gate: `window.measure()` reports 168/168 one row with the "Poczta" tab — 43764c9
- [x] 4.4 Add a mailbox, set its password, fetch folders, add a delete rule with "starsze niż 30 dni" and a move rule, reorder rules, save; reopen the app and the config is intact in `settings.json` with no password in it — 43764c9
- [x] 4.5 Invalid input (empty pattern, `INBOX` target, duplicate mailbox) marks the exact row; on-disk conflict and invalid-on-disk prompts behave like the settings dialog — 43764c9
- [x] 4.6 "Uruchom teraz" shows running, then per-mailbox counts; the event log shows one "Poczta" line with counts only — 43764c9
- [x] 4.7 Built app (`npm run tauri build -- --debug --no-bundle`): DevTools shows no CSP violation — 43764c9
- [x] 4.8 Helper App's `email:clean` disabled by the user once Poczta covers the same mailboxes — 43764c9
- [x] 4.9 Settings dialog regression after the save-hook extraction: each of the nine sections still saves, shows field errors, and handles a conflict and invalid-on-disk confirm — 43764c9
