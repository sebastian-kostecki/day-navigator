<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: Send report: e-mail the day's work and what comes next

- **Plan**: context/changes/send-report/plan.md
- **Scope**: Full plan
- **Reviewed phases**: 1, 2, 3, 4
- **Date**: 2026-12-08
- **Verdict**: NEEDS ATTENTION
- **Findings**: 0 critical, 5 warnings, 4 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | PASS |
| Scope Discipline | PASS |
| Safety & Quality | WARNING |
| Architecture | PASS |
| Pattern Consistency | PASS |
| Success Criteria | FAIL |

Automated checks run on 2026-12-08: `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` pass. `cargo audit` fails (F1). Manual checks were not run by this review.

After the fixes (2026-12-08): the checks above pass again, `cargo audit` included (no vulnerabilities, allowed warnings only). The verdicts above describe the state before the fixes.

## Findings

### F1 — `cargo audit` fails on serde_json 1.0.154

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Success Criteria
- **Location**: src-tauri/Cargo.lock
- **Detail**: Three vulnerabilities: RUSTSEC-2026-0649, -0650 (stack overflow parsing untrusted input) and -0659, all in serde_json 1.0.154, patched in 1.0.156/1.0.157. The first two are dated 2026-12-06, as is the third. This branch does not touch serde_json (it adds lettre and its dependencies only), but CI runs `cargo audit` on every push, so the push and a release from `main` would fail.
- **Fix**: `cargo update -p serde_json` in `src-tauri/` (to >= 1.0.157), rerun `cargo test` and `cargo audit`, commit `Cargo.lock`.
- **Decision**: FIXED (serde_json 1.0.157)

### F2 — The sent report can differ from the preview, and an item can silently drop out

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/report/send.rs:71-76, src-tauri/src/report/rules.rs:151-162, src/report/useReport.ts:67
- **Detail**: `send_report` gets only `todayIds` and recomposes from the current store and settings. `StaleSelection` fires only when a selected id is gone. (a) An open row shown under "Dalej" is ticked as closed in source by a background GitLab/GitHub round before the click: it is then in neither section and the mail goes out without it. (b) A preview opened before midnight, with only open rows, sends with the next day's date. Changed titles, notes, subject, footer or recipients are not detected either. The plan's stale check covers only removed ids, so this is a gap in the plan too.
- **Fix A ⭐ Recommended**: The preview returns a token (hash of day, rows with status/title/note, subject, footer, recipients); the webview sends it back and a mismatch returns `StaleSelection`.
  - Strength: What goes out is exactly what was shown; the webview still supplies no text or address; the reload path already exists.
  - Tradeoff: A new field on both sides of the IPC contract and a few tests.
  - Confidence: HIGH — compose is pure and already takes all these inputs.
  - Blind spot: How often a background round lands while the dialog is open.
- **Fix B**: Send back only the preview's day and open ids, and compare those.
  - Strength: Smaller; closes both concrete scenarios.
  - Tradeoff: Text and settings changes still go out unseen.
  - Confidence: HIGH — two comparisons.
  - Blind spot: None significant.
- **Decision**: FIXED via Fix A (preview token)

### F3 — The IMAP password goes to whatever SMTP host is saved; changing the mailbox keeps the old server

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src/settings/sections/ReportSection.tsx:61-65, src-tauri/src/report/send.rs:83-89
- **Detail**: `chooseMailbox` changes the mailbox and keeps `smtpHost` and port. Switching from mailbox A to B without editing the server sends B's password to A's provider on the next click. A mistyped host with a valid certificate receives it too. IMAP passwords are keyed by `username@host`; SMTP has no such binding. This follows the plan and AGENTS.md.
- **Fix A ⭐ Recommended**: Clear `smtpHost` and `smtpPort` when a different mailbox is chosen.
  - Strength: A few lines; closes the most likely accident.
  - Tradeoff: Retyping the server when two mailboxes share one; typos stay possible.
  - Confidence: HIGH — local form state only.
  - Blind spot: None significant.
- **Fix B**: Bind the confirmed SMTP host to the mailbox in Rust and require confirmation for a new pair.
  - Strength: Also covers typos and a webview-driven settings save.
  - Tradeoff: New state and UI; widens what the app stores, so AGENTS.md changes.
  - Confidence: LOW — needs its own design.
  - Blind spot: Where the binding would live.
- **Decision**: FIXED via Fix A (a mailbox change clears server and port)

### F4 — GitHub entries ("Prywatne" in the PRD) are mailed to the report recipients

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/report/rules.rs:159-162, context/foundation/prd.md:235
- **Detail**: Private own tasks are excluded, but every open GitHub entry goes to "Dalej" and cannot be unchecked there. The PRD says GitHub issues belong to the private space ("zgłoszenia z GitHuba do Prywatne"). The plan includes "GitLab/GitHub items" on purpose, so the code matches it; the plan and the PRD space rule disagree. The only way to keep a personal GitHub issue out is to remove it from "Do zrobienia".
- **Fix A ⭐ Recommended**: If intended, say so in FR-030 (GitHub entries on today's list are part of the report).
  - Strength: Keeps the planned behaviour; removes the contradiction.
  - Tradeoff: Personal repo titles can reach work recipients.
  - Confidence: MED — the plan names GitHub explicitly, but only the user knows what those repos hold.
  - Blind spot: Whether any configured repo is personal.
- **Fix B**: Drop GitHub entries from the report, or let the user uncheck rows in "Dalej".
  - Strength: Honours the space split.
  - Tradeoff: Changes planned behaviour, tests and FR-030.
  - Confidence: MED — depends on what the report should show.
  - Blind spot: None significant.
- **Decision**: FIXED via Fix A (FR-030 names GitHub entries); chosen on the recommendation, not confirmed separately by the user

### F5 — After the 120 s deadline the send keeps running; a retry can duplicate the mail

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/report/smtp.rs:115-130
- **Detail**: `within` abandons the worker thread but does not cancel it. It returns `Connect`, the `SENDING` guard is released, and the thread may still deliver: no `reportSent` event, and a second click sends again. The plan asked for a 30 s timeout under a one-at-a-time guard; the extra deadline is explained only in a code comment. The UI message does tell the user to check delivery first.
- **Fix**: Let the worker own the guard and record the event itself on success, so a retry gets `Busy` while the first send is alive.
  - Strength: Keeps "one send at a time" true and the log accurate.
  - Tradeoff: Moves guard and event handling across a thread boundary; a fully silent server keeps `Busy` until restart.
  - Confidence: MED — needs a `'static` store handle in the worker.
  - Blind spot: Not reproduced against a slow server.
- **Decision**: FIXED (the worker keeps the guard and records the event)

### F6 — Some SMTP failures give misleading messages; no Message-ID header

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/report/smtp.rs:75-87, 154-164
- **Detail**: 454 maps to `Auth` but is also "TLS not available" to STARTTLS. 421/450/451 (service down, greylisting) map to `Rejected`, which tells the user to check the addresses. The message is built without `.message_id(None)`, so it relies on the server to add `Message-ID` (spam scoring).
- **Fix**: Map the other 4xx replies to a "try again later" kind (Rust and TS mirror) and add `.message_id(None)`.
- **Decision**: FIXED (new TryLater kind, Message-ID)

### F7 — Configuration mistakes surface only at send time, or are blamed on the wrong section

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/settings/report.rs:282-288, src-tauri/src/report/send.rs:115-116
- **Detail**: `is_address` accepts values lettre refuses (e.g. a trailing `;`), and a non-address mailbox username with an empty From also saves; both fail only on "Wyślij" as a generic `SettingsInvalid`. An invalid `mail` block also gives `SettingsInvalid`, which points the user to "Raport" instead of "Poczta".
- **Fix**: Validate addresses at save time with the parser used for sending, and give the broken `mail` block its own message.
- **Decision**: FIXED (addresses checked with the sender parser, new MailInvalid kind)

### F8 — The "not configured" hint is inaccurate; `ErrorNote` is duplicated

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Pattern Consistency
- **Location**: src/settings/sections/ReportSection.tsx:28-36, 150-153
- **Detail**: The hint says clearing mailbox, server, port and recipients means "not configured", but `report_block` also needs an empty From and footer and an empty or default subject; otherwise saving returns field errors. `ErrorNote` repeats the error block inside `TextSetting` in `controls.tsx`.
- **Fix**: Correct the hint ("all fields empty") and export the error note from `controls.tsx`.
- **Decision**: FIXED

### F9 — All manual checks are still open

- **Severity**: 👁 OBSERVATION
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Success Criteria
- **Location**: context/changes/send-report/plan.md (Progress 1.5-4.7)
- **Detail**: Every Manual row is unchecked, although the plan was closed out (e20702a). Not yet verified: a real send and its rendering, wrong password and host messages, the v19 migration on a real (backed-up) database, and the CSP check in a built app.
- **Fix**: Run the plan's manual testing steps before merging, backing up the database first.
- **Decision**: PENDING (manual checks need the user)
