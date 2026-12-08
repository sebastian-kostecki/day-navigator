# Send report: e-mail the day's work and what comes next — Implementation Plan

## Overview

A "Raport dnia" button in the after-STOP day summary and in "Do zrobienia" opens a dialog that previews today's report. The report has two sections: "Dziś" (work done today, plus open entries the user marks as in progress) and "Dalej" (open entries still to be worked on). Each section holds own tasks from the work space and GitLab/GitHub items. On "Wyślij", the app sends the report as an HTML e-mail with a plain-text part. It goes over SMTP from a mailbox already configured in "Poczta", to the recipients in a new "Raport" settings section. This replaces `work:report` from the user's old tracker.

Sending mail is a new action. It needs a narrow, written exception to the mail Non-Goal (`prd.md:236`) and to the AGENTS.md mail rule. It needs no new secret: the IMAP password of the chosen mailbox, already in Windows Credential Manager, is reused for SMTP.

## Current State Analysis

- **The old tracker** (`panelalpha-helper`, `src/Commands/SendReportCommand.php`) sent an HTML e-mail over SMTP (Symfony Mailer) to a fixed recipient list, with no preview.
  - Subject: `Task Report: <date>`. Heading: `Raport: <date>`.
  - Sections "Today" (issues flagged by hand with `Today: true`, any status) and "Next" (up to 3 issues in progress or not started).
  - Columns: No, Task (title as a link), Milestone, Status. Footer: a signature block.
- **Today's "Do zrobienia" list already holds everything the report needs.**
  - `todo::list` returns `TodoItem { id, ticked, carried_over, entry }`. `TodoEntry` is `Own { task_id, space, title }`, `Gitlab { item_kind, reference, title, web_url, closed_in_source }` or `Github { reference, title, web_url, closed_in_source }` (`src-tauri/src/todo/mod.rs:55-89`).
  - Entries ticked on an earlier day are already closed by the roll-over. So the list holds exactly today's ticked entries and every open entry.
  - `day_summary::compose` splits it into `done` and `carry_over` (`src-tauri/src/day_summary/mod.rs:46-55`).
- **Own-task notes** live in `own_tasks.note` (≤ 2000 chars, `src-tauri/src/own_tasks.rs:63`). `TodoEntry::Own` does not carry the note.
- **There is no outgoing channel today.**
  - Mail is IMAP only, with `native-tls` (SChannel) and no SMTP crate (`src-tauri/Cargo.toml`).
  - PRD Non-Goals allow only move and trash (`context/foundation/prd.md:236`). The only stored secret is the IMAP password (`prd.md:204, 229`).
- **Credentials.**
  - `mail::credentials` exposes `CredentialStore` (`get`/`set`/`delete`/`keys`) and `credential_key(host, username)` (`src-tauri/src/mail/credentials.rs:59-75`).
  - `Secret` never prints and zeroes on drop (`:23-55`).
  - `mail/commands.rs:113` already reads a password through it. Tests use `FakeCredentials` (`:317`).
- **Settings sections.** A section is:
  - a `SectionInput` variant (`src-tauri/src/settings/sections.rs:185-196`);
  - its `name()` and `block_keys()` (`:602-630`);
  - a validator in `check_block` (`:477-488`);
  - a small block module with its own loader (pattern: `settings/issue_notes.rs`);
  - a UI section in `src/settings/sections/` labelled in `src/settings/SettingsDialog.tsx:20-30`.

  The dialog has nine sections today. The `mail` block (`settings/mail.rs:32-46`) holds `label`, `host`, `port`, `username`, `enabled`, `trash_folder` and `rules`. `(username, host)` is unique.
- **Event log.**
  - The `events.kind` column has a `CHECK` list. v18 rebuilt the table to add `mailRun` (`src-tauri/src/store/schema.rs:379-405`).
  - `NewEvent::MailRun` stores counts only (`src-tauri/src/events/mod.rs:96-102`). It is the pattern for a content-free event.
- **Copy and opener.**
  - Clipboard copy uses `navigator.clipboard.writeText` (`src/worktime/useMonthCopy.ts:32`).
  - The CSP allows only same-origin and IPC (`tauri.conf.json:43`).
  - Everything in this plan runs in Rust, so the CSP does not change.

## Desired End State

- Settings has a tenth section, "Raport", that writes a top-level `report` block. The section picks the sending mailbox from the saved "Poczta" mailboxes and sets:
  - SMTP host, port and security mode (`tls` = 465-style implicit TLS, `starttls` = required STARTTLS);
  - an optional From address (defaults to the mailbox username);
  - 1–20 recipients;
  - a subject template with `{date}`;
  - a plain-text footer.
- "Raport dnia" appears in the after-STOP day summary panel and in the "Do zrobienia" view. It opens a dialog that shows:
  - **Dziś**: every work entry on today's list. Ticked entries are checked by default; open ones are unchecked and can be checked, and then show "W toku". Each row shows its status: "Zrobione", "Zamknięte w źródle" or "W toku".
  - **Dalej**: every open work entry, in list order.
  - Under each own task, in both sections, its note (if any).
  - The subject, the recipients count, the footer, and "Wysłano dziś o HH:MM" when a report was already sent today.
- Own tasks of the private space never appear, not even in the preview.
- "Wyślij" sends one e-mail with an HTML part and a plain-text part to the configured recipients. Titles are links when the entry has an `https` URL. Everything is HTML-escaped.
  - On success, the dialog shows the send time, and the event log gets a `reportSent` event (local time and counts only).
  - On failure, the dialog shows a specific, calm message (not configured, mailbox gone, no password, cannot connect, TLS, login refused, recipient refused, list changed). Nothing is retried on its own.
- The PRD has FR-030 and an amended mail Non-Goal. AGENTS.md states the SMTP rules.

Verify: `cargo test` covers the report rules, the `report` block validator, the send command against a fake transport and the v19 migration. A real send to the user's own address renders correctly in their mail client.

### Key Discoveries:

- `TodoList` after roll-over is exactly "ticked today + open", so the report needs no new query for "today" (`src-tauri/src/todo/mod.rs:119-137`).
- `day_summary::read` uses `DEFAULT_TODO_LIMIT` instead of the setting (`src-tauri/src/day_summary/mod.rs:72`). The report reads the list the way `todo/commands.rs:21-27` does (`load_todo_limit`).
- Reusing the credential needs only `credential_key(mailbox.host, mailbox.username)` and `CredentialStore::get`. `credentials.rs` stays the only code touching Credential Manager.
- `lettre` with only `native-tls` keeps one TLS stack (SChannel) with the IMAP code. `Tls::Wrapper` (implicit) and `Tls::Required` (STARTTLS, no plaintext fallback) are the only modes used.

## What We're NOT Doing

- No automatic or scheduled sending, including after STOP. The tray STOP does not open the dialog.
- No CC, BCC, attachments or reply-to. No editing of the report text in the preview; only the "Dziś" selection changes.
- No "Dalej" items beyond today's open "Do zrobienia" entries: no assigned GitLab/GitHub items outside the list, no "top 3" rule.
- No milestone, labels or time spent per item. No work-time line. No free-form remarks field.
- No HTML footer: the footer is plain text, escaped and with line breaks kept.
- No separate SMTP credential, no new Credential Manager prefix, no plaintext SMTP and no opportunistic TLS. No switch to skip certificate checks.
- No history of sent reports beyond the `reportSent` event in today's log. No resend button beyond sending again.
- No writes to GitLab or GitHub, and no change to the "Do zrobienia" list on send (unlike the old tracker clearing `Today` flags).
- No fix of `day_summary::read` using the default limit (it is noted, out of scope).
- No new header tab and no header change.

## Implementation Approach

Rust owns the report end to end.

1. `report::rules` (pure) turns today's `TodoList` plus own-task notes into candidate rows.
2. It then composes subject, HTML and text from the rows and the user's "Dziś" selection.
3. `report_preview` returns the rows and settings summary to the dialog.
4. `send_report` receives only the selected todo ids, recomposes from the store and sends through a `ReportTransport` trait. The trait's real implementation, in `report/smtp.rs`, is the only code that speaks SMTP.

The password is read in Rust and never crosses IPC. The webview never supplies report text, addresses or the subject, so it cannot turn the command into a general mail sender.

The settings block comes first: it creates the exception in the docs and the configuration the other phases read. The pure rules and preview come next, then SMTP and the event, then the dialog.

## Critical Implementation Details

- **Header and HTML injection.** The subject is rendered from a template and the date. The validator refuses CR/LF in the subject template and the From address.
  - Titles, references, notes and footer go through one HTML-escape helper.
  - Only `https://` URLs become links. Anything else is shown as text.
- **No values in errors or logs.** `ReportError` variants carry no host, address, title or note. lettre errors are mapped to kinds (connect, TLS, auth, rejected) without their message text, because those can quote the server or address. Own-task notes go into the mail only: never into the app log or the event log.
- **One send at a time.** `send_report` runs inside `spawn_blocking` and takes a process-wide guard. A second call while one is running returns `Busy`. A network timeout (30 s) bounds the call.
- **Stale selection.** `send_report` re-reads the list. If any selected id is no longer on today's list (for example after midnight or a removal), it returns `StaleSelection` and sends nothing. The dialog then reloads the preview.

## Phase 1: The `report` block and the "Raport" section

### Overview

Settings can hold the report's configuration, and the docs carry the narrow exception that makes sending allowed.

### Changes Required:

#### 1. The `report` block

**File**: `src-tauri/src/settings/report.rs` (new), `src-tauri/src/settings.rs` (module wiring)

**Intent**: Load and validate the top-level `report` block on its own, like `issueNotes`. An absent or `null` block means "not configured". `Debug` shows nothing, because recipients, hosts and the footer are work data.

**Contract**: `ReportSettings { mailbox_host, mailbox_username, smtp_host, smtp_port: u16, security: SmtpSecurity (Tls | Starttls), from: Option<String>, recipients: Vec<String>, subject: String, footer: String }`. `load_report(path) -> Result<Option<ReportSettings>, ReportSettingsInvalid>`. JSON shape:

```json
"report": {
  "mailbox": { "host": "imap.example.test", "username": "anna@example.test" },
  "smtpHost": "smtp.example.test", "smtpPort": 587, "security": "starttls",
  "from": null, "recipients": ["lead@example.test"],
  "subject": "Raport: {date}", "footer": "Anna\nZespół"
}
```

Validation:
- Recipients: 1–20 addresses, each with one `@`, no whitespace, at most 254 characters, and no duplicates ignoring case.
- `from`: `null` or an address checked the same way.
- Subject: 1–200 characters with no CR/LF; `{date}` is the only allowed placeholder.
- Footer: at most 1000 characters.
- Port: 1–65535.
- `security`: `tls` or `starttls`.
- Mailbox host and username: non-empty.

Whether the mailbox exists in `mail` is checked at use time, not here.

#### 2. Section wiring

**File**: `src-tauri/src/settings/sections.rs`, `src-tauri/src/settings/commands.rs`

**Intent**: Add `report` as the tenth section that `save_settings_section` can write, with the usual form, view, field errors and changed-on-disk refusal.

**Contract**:
- `SectionInput::Report(ReportForm)`, `name() = "report"`, `block_keys() = &["report"]`, and `check_block("report", …)`.
- `ReportForm` holds the fields as strings, with recipients as a list.
- The section's view also carries `mailboxOptions: [{ host, username, label }]` from the saved `mail` block, so the UI can offer a select. The labels are shown only, never stored in `report`.
- `SettingsError` and logs carry no value.

#### 3. "Raport" section UI

**File**: `src/settings/sections/ReportSection.tsx` (new), `src/settings/SettingsDialog.tsx`, `src/settings/types.ts`

**Intent**: Edit the block with the existing section shell and controls, and save through `useSectionSave`.
- The mailbox select lists the saved "Poczta" mailboxes.
- If there is none, the section says so and links to "Poczta".
- Recipients are an add/remove list.
- The footer is a textarea.

**Contract**: `LABELS.report = "Raport"`. The TS mirror of `ReportForm` and of the section view goes in `src/settings/types.ts`, with the same `kind`-tagged error union as other sections.

#### 4. Docs: the exception

**File**: `context/foundation/prd.md`, `AGENTS.md`

**Intent**: Write down that the app may send exactly one kind of mail, the day report, and under which limits, before any SMTP code exists.

**Contract**:
- PRD:
  - add `FR-030` (Raport dnia: preview, sections, recipients from settings, SMTP of a "Poczta" mailbox, manual send only);
  - amend the mail Non-Goal and the integrations and secrets lines: no new secret, and the IMAP password is also used for that mailbox's SMTP.
- AGENTS.md, Hard Rules: a "Report" bullet. It says:
  - SMTP only from `src-tauri/src/report/smtp.rs`;
  - implicit TLS or required STARTTLS, certificate verification always on;
  - only the day report, only to `report.recipients`, only on the user's click;
  - content built in Rust from today's list without private own tasks;
  - own-task notes go into the mail but never into logs or the event log.
- AGENTS.md, other updates:
  - the settings rule (the `report` block is a dialog section);
  - the app-data list (event log `reportSent`: kind, local time, counts only);
  - Project Structure (`src-tauri/src/report/`; "ten sections").

### Success Criteria:

#### Automated Verification:

- Validator tests for the `report` block pass (valid block, absent/null block, each field's bounds, CR/LF in subject, a placeholder other than `{date}`, duplicate recipients): `cargo test settings::`
- Save tests cover the `report` section (written atomically, unknown keys and order kept, changed-on-disk refused): `cargo test settings::save`
- `npm run lint`, `npm run format:check`, `npm run build` pass
- `cargo fmt --check` and `cargo clippy --all-targets -- -D warnings` pass

#### Manual Verification:

- The "Raport" section shows in the settings dialog, offers the saved "Poczta" mailboxes and saves a block that reads back the same
- With no "Poczta" mailbox, the section explains it and links to "Poczta"
- PRD FR-030 and the AGENTS.md rules read as the agreed exception and nothing wider

**Implementation Note**: After automated verification passes, pause for manual confirmation before Phase 2.

---

## Phase 2: Composing the report in Rust

### Overview

Pure rules build the rows, subject, HTML and text. The `report_preview` command gives the dialog what it needs.

### Changes Required:

#### 1. Report rules

**File**: `src-tauri/src/report/mod.rs`, `src-tauri/src/report/rules.rs` (new)

**Intent**: Turn today's list into rows and compose the message. The rules have no `tauri` import, and the day and time zone are parameters, as in `day_summary`.

**Contract**:
- `ReportRow { todo_id: i64, source: own|gitlab|github, reference: Option<String>, title: String, web_url: Option<String>, note: Option<String>, status: Done | ClosedInSource | Open }`.
- `candidates(list: &TodoList, notes: &HashMap<i64 /* own task id */, String>) -> Vec<ReportRow>`:
  - drops `Own` entries whose space is private;
  - keeps list order;
  - attaches the note only to own tasks, only when it is not blank.
- `compose(day, rows, today_ids: &BTreeSet<i64>, settings: &ReportSettings) -> Result<ReportMail, ReportError>`, where `ReportMail { subject, html, text, done_count, next_count }`. The two sections are:
  - **Dziś**: the rows whose id is in `today_ids`, in list order. The UI pre-selects the ticked rows, and the user may uncheck them or add open rows.
  - **Dalej**: every `Open` row.
- `compose` returns `Empty` when both sections are empty and `StaleSelection` when an id in `today_ids` is not a candidate.
- HTML: heading `Raport: <date>`, then the "Dziś" table (No | Zadanie | Status), then the "Dalej" table (No | Zadanie), then the footer.
  - Zadanie is `<reference> <title>`, with the title linked when the URL is `https`.
  - A note goes on its own line under the title, with line breaks kept.
  - Inline styles only.
  - A section with no rows shows "Brak pozycji."
- Text: the same order, as numbered lines with the URL and the indented note under each item.

#### 2. Preview command

**File**: `src-tauri/src/report/commands.rs` (new), `src-tauri/src/lib.rs`

**Intent**: Read today's list (with the configured limit, as `todo/commands.rs:21-27` does), the notes of its own tasks and the `report` block in one store call on the blocking pool. Return the preview.

**Contract**: `report_preview() -> Result<ReportPreview, ReportError>` (async, `on_store`).
- `ReportPreview { day, rows: Vec<ReportRow>, subject, recipients_count, footer, last_sent_at: Option<String /* HH:MM */> }`.
- `last_sent_at` comes from today's `reportSent` events. It stays `None` until Phase 3 adds the kind.
- `ReportError` is a `thiserror` + `Serialize` enum tagged on `kind`. Its variants: `NotConfigured`, `SettingsInvalid`, `MailboxMissing`, `Empty`, `StaleSelection`, `NoPassword`, `Connect`, `Tls`, `Auth`, `Rejected`, `Busy`, `Store`. Phase 3 uses the send-side variants. None carries a value.

#### 3. TS mirror

**File**: `src/report/types.ts`, `src/report/api.ts` (new)

**Intent**: Typed mirror and one function per command, following the feature-folder convention.

**Contract**: `ReportRow`, `ReportPreview` and the `ReportError` union on `kind`. `api.ts` is the only file in `src/report/` importing `invoke`.

### Success Criteria:

#### Automated Verification:

- Rules tests pass: `cargo test report::`. They cover:
  - private own tasks dropped;
  - a note only for own tasks, and a blank note omitted;
  - ticked entries in "Dziś", open entries in "Dalej", and a checked open entry in both;
  - an unknown id gives `StaleSelection`; both sections empty gives `Empty`;
  - HTML escaping of title, reference, note and footer;
  - a non-`https` URL is not linked;
  - the subject `{date}` is rendered;
  - the text part mirrors the HTML order.
- `npm run lint`, `npm run format:check`, `npm run build` pass
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` pass

#### Manual Verification:

- With a list of a ticked GitLab issue, an open GitHub issue, an open own work task with a two-line note and an own private task, calling `report_preview` from DevTools returns three rows, with the note and without the private task

**Implementation Note**: After automated verification passes, pause for manual confirmation before Phase 3.

---

## Phase 3: Sending over SMTP

### Overview

`send_report` composes and sends the mail through the chosen mailbox's SMTP and records the send in the event log.

### Changes Required:

#### 1. SMTP transport

**File**: `src-tauri/Cargo.toml`, `src-tauri/src/report/smtp.rs` (new)

**Intent**: Add `lettre` with only the features needed (`builder`, `smtp-transport`, `native-tls`; `default-features = false`). Wrap it behind a trait so tests never touch a server.

**Contract**:
- `trait ReportTransport { fn send(&self, mail: &ReportMail, envelope: &Envelope) -> Result<(), ReportError>; }`.
- The real `SmtpReportTransport` builds `SmtpTransport::builder_dangerous(host)` with:
  - an explicit port;
  - `Tls::Wrapper(TlsParameters::new(host))` for `tls`, or `Tls::Required(…)` for `starttls`;
  - credentials from `Secret`;
  - a 30 s timeout.

  `builder_dangerous` is used only to set the TLS mode explicitly. `TlsParameters` is never given `dangerous_accept_invalid_*`.
- A guard test reads `smtp.rs` with `include_str!` and fails if it contains `dangerous_accept_invalid`, `Tls::None` or `Tls::Opportunistic`.
- The message is `multipart/alternative` (text first, then HTML), UTF-8, with From = `from` or the mailbox username, To = recipients, and the rendered subject.
- lettre errors map to `Connect`, `Tls`, `Auth` or `Rejected` without their text.

#### 2. Send command

**File**: `src-tauri/src/report/commands.rs`, `src-tauri/src/lib.rs`

**Intent**: Do the whole send in Rust on the blocking pool, under a one-at-a-time guard.

**Contract**: `send_report(input: SendReportInput { today_ids: Vec<i64> }) -> Result<SentReport { sent_at: String /* HH:MM */ }, ReportError>`. The steps:
1. Load `report`; `NotConfigured` when it is absent.
2. Find the `mail` mailbox with the same `(host, username)`, ignoring case; `MailboxMissing` when there is none.
3. Read the password through `CredentialStore::get(credential_key(..))`; `NoPassword` when it is missing.
4. Re-read the list and notes, then `compose`.
5. Send.
6. On success, write `NewEvent::ReportSent { done, next }`. A failed event write is logged without values and does not fail the send.

The core is a function generic over `&dyn CredentialStore` and `&dyn ReportTransport`. The command passes `WindowsCredentials` and the SMTP transport.

#### 3. `reportSent` event

**File**: `src-tauri/src/store/schema.rs`, `src-tauri/src/events/mod.rs`, `src/events/types.ts`, `src/todo/EventLogPanel.tsx`

**Intent**: Record that a report went out, with counts only, so the dialog can show "Wysłano dziś o HH:MM" and the event log lists it.

**Contract**:
- Append Migration v19: rebuild `events` as v18 did, adding `'reportSent'` to the `kind` CHECK. Never edit v18.
- `NewEvent::ReportSent { done: u32, next: u32 }` is stored with a title built from the counts only (e.g. `Raport: 3 zrobione, 2 dalej`).
- `EventView::ReportSent` gets a TS mirror and a row label in the event log panel.
- `report_preview` fills `last_sent_at` from the latest today's `reportSent`.

### Success Criteria:

#### Automated Verification:

- Send tests with `FakeCredentials` and a fake transport pass: `cargo test report::`. They cover:
  - not configured, mailbox missing, no password;
  - stale selection sends nothing;
  - `Busy` when the guard is held;
  - each transport error kind passes through;
  - success writes exactly one `reportSent` event with the counts;
  - the envelope has the configured recipients and From;
  - the message has both parts.
- The guard test for forbidden TLS options passes
- Migration v19 applies on a v18 database and keeps existing events: `cargo test store::`
- `cargo audit` reports no vulnerability for the new dependencies
- `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` pass

#### Manual Verification:

- After backing up the database, a dev run migrates it to v19 and today's existing events still show

**Implementation Note**: After automated verification passes, pause for manual confirmation before Phase 4.

---

## Phase 4: The preview and send dialog

### Overview

The user opens the report from the day summary or "Do zrobienia", adjusts "Dziś", and sends.

### Changes Required:

#### 1. Report dialog

**File**: `src/report/ReportDialog.tsx`, `src/report/useReport.ts`, `src/report/ReportDialog.css` (new)

**Intent**: The shared `Dialog` with loading, error (`ErrorState`) and data states. The data state shows:
- the "Dziś" rows with checkboxes (ticked ones pre-checked; open ones unchecked; a checked open one reads "W toku");
- the "Dalej" rows;
- notes under own tasks;
- the subject, the recipients count, the footer, and "Wysłano dziś o HH:MM" if present.

"Wyślij":
- is disabled while sending and when both sections would be empty;
- on success, shows the time and leaves the dialog open with "Zamknij";
- on failure, shows a specific message per `ReportError` kind; `StaleSelection` reloads the preview.

`NotConfigured`, `MailboxMissing` and `NoPassword` show a calm message with a link that opens the right place:
- `openAt('report')` for the first two;
- the "Poczta" view for the password.

**Contract**: `useReport()` keeps the selection in memory only. Component CSS uses `dn-` classes and tokens only, with no literal colours.

#### 2. Entry points

**File**: `src/day-summary/DaySummaryPanel.tsx`, `src/todo/TodoView.tsx`

**Intent**: A "Raport dnia" button in the after-STOP panel and in the "Do zrobienia" view's toolbar opens the dialog. Both open the same component; there is no global state.

**Contract**: Use an existing button from `src/components/`. The header is untouched, so `kitchen-header.html` is unaffected.

### Success Criteria:

#### Automated Verification:

- `npm run lint`, `npm run format:check`, `npm run build` pass
- `cargo test` still passes

#### Manual Verification:

- A real report to the user's own address over the configured port arrives with both sections, working links, own-task notes and the footer. It renders cleanly in the user's mail client, and the text part reads well.
- Unchecking a ticked entry and checking an open one changes "Dziś" accordingly. A private own task never shows.
- A wrong password gives the login message; a wrong host or port gives the connection message. Nothing is sent and the app stays calm.
- After a send, reopening shows "Wysłano dziś o HH:MM", and the event log shows the `reportSent` row.
- In a built app (`npm run tauri build -- --debug --no-bundle`), DevTools shows no CSP violation while previewing and sending.

**Implementation Note**: After automated verification passes, pause for manual confirmation that the real send succeeded.

---

## Testing Strategy

### Unit Tests:

- `settings::report`: every field bound, CR/LF refusal, placeholder check, absent/null block.
- `report::rules`: selection, private exclusion, notes, escaping, link policy, subject, text part, `Empty`, `StaleSelection`.
- `report::smtp`: forbidden-TLS-options guard; error mapping from lettre error kinds.

### Integration Tests:

- The send core with a temp store (`test_store_dir()`), `FakeCredentials` and a fake transport: the full path from settings file to a `reportSent` event. Invented data only (`example.test` hosts and addresses).
- Migration v18 → v19 keeps rows.

### Manual Testing Steps:

1. Configure "Raport" with a "Poczta" mailbox, your own address as the only recipient, and the SMTP port your server offers.
2. Build today's list: one ticked GitLab issue, one open GitHub issue, one own work task with a two-line note, one own private task.
3. Stop the timer and open "Raport dnia" from the summary. Check the preview, check the open GitHub issue, send.
4. Read the mail (HTML and text views), then reopen the dialog for "Wysłano dziś o".
5. Repeat with a wrong password and with a wrong port.

## Performance Considerations

None beyond the 30 s network timeout. The list holds at most a few dozen entries.

## Migration Notes

Migration v19 rebuilds `events` (today's rows only). Back up the database before the first dev run (`backups/`, and the project memory note about backing up before dev runs). Rollback means restoring the backup, since a newer database is refused by an older build.

## References

- Old tracker report (structure only): `panelalpha-helper` `src/Commands/SendReportCommand.php`, `src/Templates/ReportEmail.php`
- Day summary split: `src-tauri/src/day_summary/mod.rs:46-74`
- To do entries: `src-tauri/src/todo/mod.rs:55-89`
- Credentials: `src-tauri/src/mail/credentials.rs:59-75`, `src-tauri/src/mail/commands.rs:102-115`
- Settings section pattern: `src-tauri/src/settings/sections.rs:185-196, 477-488, 602-630`, `src-tauri/src/settings/issue_notes.rs`
- Event migration pattern: `src-tauri/src/store/schema.rs:379-405`, `src-tauri/src/events/mod.rs:96-102`
- Prior plans: `context/archive/2026-12-01-email-management/`, `context/archive/2026-11-26-end-of-day-summary/`, `context/archive/2026-11-26-month-report-copy/`

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: The `report` block and the "Raport" section

#### Automated

- [x] 1.1 Validator tests for the `report` block pass — 2280c64
- [x] 1.2 Save tests cover the `report` section — 2280c64
- [x] 1.3 npm lint, format check and build pass — 2280c64
- [x] 1.4 cargo fmt and clippy pass — 2280c64

#### Manual

- [ ] 1.5 "Raport" section offers saved mailboxes and saves a block that reads back the same
- [ ] 1.6 With no "Poczta" mailbox the section explains it and links to "Poczta"
- [ ] 1.7 PRD FR-030 and AGENTS.md rules read as the agreed exception and nothing wider

### Phase 2: Composing the report in Rust

#### Automated

- [x] 2.1 Report rules tests pass — 39e0665
- [x] 2.2 npm lint, format check and build pass — 39e0665
- [x] 2.3 cargo fmt and clippy pass — 39e0665

#### Manual

- [ ] 2.4 report_preview returns the expected rows with note and without the private task

### Phase 3: Sending over SMTP

#### Automated

- [x] 3.1 Send tests with fake credentials and fake transport pass — 91b7b91
- [x] 3.2 Guard test for forbidden TLS options passes — 91b7b91
- [x] 3.3 Migration v19 applies on a v18 database and keeps events — 91b7b91
- [x] 3.4 cargo audit reports no vulnerability for the new dependencies — 91b7b91
- [x] 3.5 Full lint, format, build, clippy and test suite passes — 91b7b91

#### Manual

- [ ] 3.6 Dev run migrates a backed-up database to v19 and today's events still show

### Phase 4: The preview and send dialog

#### Automated

- [x] 4.1 npm lint, format check and build pass — 81c734b
- [x] 4.2 cargo test still passes — 81c734b

#### Manual

- [ ] 4.3 Real report to own address arrives complete and renders cleanly
- [ ] 4.4 Dziś selection follows the checkboxes and private tasks never show
- [ ] 4.5 Wrong password and wrong host give calm specific messages and send nothing
- [ ] 4.6 Reopening shows the last send time and the event log shows reportSent
- [ ] 4.7 Built app shows no CSP violation while previewing and sending
