# Send report — Plan Brief

> Full plan: `context/changes/send-report/plan.md`

## What & Why

The user wants to e-mail a daily report like the old tracker's `work:report` did. The report lists the work and GitLab/GitHub issues done or worked on today, and the ones still to be worked on. Day Navigator already holds that information in today's "Do zrobienia" list, but nothing can leave the app today.

## Starting Point

Today's "Do zrobienia" list holds:
- every entry ticked today and every open entry;
- each entry's source, reference, title and URL;
- own tasks with their space (work or private) and a note.

The day summary already splits the list into done and open. Mail is IMAP only (move and trash). The only secret is each "Poczta" mailbox's IMAP password, kept in Windows Credential Manager.

## Desired End State

"Raport dnia" in the after-STOP summary and in "Do zrobienia" opens a preview with two sections:
- **"Dziś"**: ticked entries pre-checked; open ones can be checked as "W toku".
- **"Dalej"**: the open entries.

Own work tasks show their notes. Private tasks never appear. "Wyślij" sends an HTML + text e-mail over SMTP from a chosen "Poczta" mailbox to the recipients from a new "Raport" settings section. The event log records the send.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) |
| --- | --- | --- |
| Channel | SMTP from the app | Matches the old tracker: one click, configured recipients, full HTML with links. |
| SMTP account | A mailbox from "Poczta", same login and password | No new secret and no new Credential Manager prefix. |
| TLS | 465 implicit TLS or 587 required STARTTLS, verification always on | Covers most servers without any plaintext or opportunistic fallback. |
| "Worked on today" | Ticked today plus open entries checked in the preview | Mirrors the old manual `Today` flag, with a sensible default. |
| "Will work on" | Open entries of today's "Do zrobienia" list | Already computed, and it is exactly what carries over to tomorrow. |
| Trigger | Button and preview in the after-STOP summary and in "Do zrobienia" | Nothing is sent without a look. A STOP for a break never sends anything. |
| Private own tasks | Never included, not even in the preview | Private matters cannot leak into a work e-mail by accident. |
| Extras | Plain-text footer from settings; own-task notes under each own task | Recreates the old signature; notes were added at the user's request. |
| Webview role | Sends only selected todo ids; Rust builds the text and reads the password | The command cannot become a general mail sender, and the password never crosses IPC. |

## Scope

**In scope:**
- the `report` settings block and a tenth dialog section "Raport";
- the report rules (rows, HTML, text, subject);
- `report_preview` and `send_report`;
- the SMTP transport (lettre + native-tls);
- the `reportSent` event (migration v19);
- the preview dialog and two entry points;
- PRD FR-030 and the AGENTS.md exception.

**Out of scope:**
- automatic or scheduled sending;
- CC/BCC, attachments, a remarks field, time spent, milestone or labels;
- assigned items outside "Do zrobienia" in "Dalej";
- a separate SMTP credential;
- any write to GitLab or GitHub, or any change to the list on send;
- a fix of the day summary's default limit.

## Architecture / Approach

`report::rules` (pure) builds rows from today's `TodoList` plus own-task notes and composes the subject, HTML and text. `report_preview` returns the rows to a `Dialog`. `send_report` receives the selected ids, re-reads the store and recomposes the mail. It then reads the password through `mail::credentials` and sends through a `ReportTransport` trait. That trait's only real implementation, `report/smtp.rs`, is the only code that speaks SMTP. Tests use `FakeCredentials` and a fake transport.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. `report` block and "Raport" section | Configuration, validator, section UI, PRD/AGENTS exception | Header injection through the subject or From; keeping the exception narrow |
| 2. Composing the report | Pure rules, HTML and text, `report_preview` | Escaping and link policy; private-task exclusion |
| 3. Sending over SMTP | lettre transport, `send_report`, `reportSent` + v19 | A new dependency passing `cargo audit`; leaking server text in errors |
| 4. Preview and send dialog | Dialog with selection, states and two entry points | Rendering in the user's real mail client |

**Prerequisites:**
- at least one "Poczta" mailbox with a stored password;
- the SMTP host and port of that account;
- a database backup before the v19 dev run.

**Estimated effort:** about 3–4 sessions across 4 phases.

## Open Risks & Assumptions

- The SMTP password is assumed to equal the IMAP password of the same account. If the server needs another one, the plan has no place for it.
- The work mail server is assumed to offer 465 or 587 with a valid certificate. Self-signed certificates are refused by design.
- lettre's `native-tls` path uses SChannel like the IMAP code. Its error kinds must be mappable without quoting server text.

## Success Criteria (Summary)

- From the after-STOP summary, one preview and one click send a correct two-section report to the configured recipients.
- Private tasks never appear. Own work tasks carry their notes. Links open the issues.
- Failures are specific and calm, nothing is sent twice by accident, and no password, address or note reaches logs.
