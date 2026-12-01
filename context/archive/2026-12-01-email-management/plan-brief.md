# Mailbox rules ("Poczta") — Plan Brief

> Full plan: `context/changes/email-management/plan.md`

## What & Why

The user cleans several IMAP mailboxes with the work Helper App's `email:clean`: per mailbox, rules that delete mail from a sender pattern (optionally only older than some age) and rules that move mail from a sender pattern to another folder, run at `work:start`. This change brings that into Day Navigator, so mailboxes and rules are managed in the app and run with the app's own work START.

## Starting Point

Day Navigator has nothing mail-related: no IMAP/TLS crates, no FR, no roadmap item. Its written rules forbid stored secrets (`AGENTS.md:7`, `prd.md:204,223`) and keep it read-only toward external services, so the feature starts by writing narrow exceptions, as `issue-notes` did.

## Desired End State

A "Poczta" tab lists mailboxes; each has host, username, an enabled switch, a password stored in Windows Credential Manager, and ordered delete and move rules by sender pattern (`*`/`?`). After every successful START (header or tray) and on "Uruchom teraz", a background worker applies the rules to INBOX over verified TLS: delete = move to Trash (marked read), move = move to a folder picked from the server's list. The view shows per-mailbox counts and errors; failures show as source "Poczta" in "Źródła"/tray; the event log gets one counts-only line per run.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) |
| --- | --- | --- |
| Password storage | Windows Credential Manager, prefix `com.sebas.day-navigator/mail/` | Encrypted per user by Windows; nothing secret in any app file, settings or repo. |
| UI placement | New top-level "Poczta" view | Nested mailbox → rules editing and run results don't fit the settings dialog. |
| Config storage | `mail` block in `settings.json` via `save_settings_section` | Reuses the hardened atomic writer with conflict/invalid handling. |
| Trigger | After successful work START + "Uruchom teraz" | Same rhythm as the helper's `work:start`, plus control when testing rules. |
| Delete semantics | Move to Trash (`\Trash` special-use or chosen folder), mark `\Seen` | A wrong rule is recoverable; no permanent delete anywhere. |
| Matching | Sender address pattern only, `*`/`?`, case-insensitive | Helper rules port 1:1. |
| Age | Optional "older than N days" | Stays meaningful over time, unlike a fixed date. |
| Preview | None | Smaller scope; Trash makes mistakes recoverable. |
| TLS | Always verified (Windows store), no opt-out | Password never goes to a spoofed server (the helper used `novalidate-cert`). |
| Reporting | View results + event-log line + health source "Poczta" (NIESKONFIGUROWANE with no enabled mailbox, like GitHub) | Failures visible without opening the view; reuses `sourceProblems` toast gating. |
| Folders | Picked from server LIST; Trash defaults to `\Trash` | No typos across server delimiters. |
| Missing target folder | Skip that rule with an error; never create | No surprise folders; other rules still run. |

## Scope

**In scope:**
- PRD FR-028/029 and narrowed constraints; AGENTS.md exceptions and module boundaries
- `mail` settings block + validator with nested field errors
- Pure matcher/planner; Credential Manager store; IMAP session with MOVE / UIDPLUS fallback
- Background worker on START and on demand; migration v18 (event kind `mail_run`); health source `mail`
- "Poczta" view, shared `RowList` control, shared `useSectionSave` hook (extracted from the dialog), header tab

**Out of scope:**
- Permanent delete, folder creation, sources other than INBOX, periodic runs
- Subject/body matching, absolute dates, preview/dry-run
- Skipping certificate checks, STARTTLS/port 143, OAuth
- New `notices` switch or summary toast; importing the helper's config

## Architecture / Approach

`src-tauri/src/mail/` holds `rules.rs` (pure), `credentials.rs` (the only Credential Manager code), `imap.rs` (the only IMAP code), `engine.rs` (worker thread with wake) and `commands.rs`. IMAP and credentials sit behind traits with in-memory fakes, so tests never touch a server or the real vault. `start_timer` wakes the worker after a successful START; the worker publishes `MailStatus`, emits `mail-changed`, writes one event and feeds the health source. The view edits a draft of the `mail` block and saves it through the existing settings writer.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. Rules, exceptions and the mail settings block | PRD/AGENTS exceptions, validated `mail` block, pure matcher/planner | Nested field errors must not change existing sections' error shape |
| 2. Passwords and IMAP client | Credential Manager store, IMAP session, password/folder commands | Crate choice must pass `cargo audit`; servers without MOVE/UIDPLUS |
| 3. Running and reporting | Worker on START + run now, event line, health source | START must never wait on IMAP; v18 table rebuild |
| 4. Poczta view and docs | View, `RowList`, shared save hook, header tab, docs, design system | Save-hook extraction regressing the nine dialog sections; header one-row budget (168/168) |

**Prerequisites:** A real mailbox and a sender the user controls for manual checks; `cargo audit` available.
**Estimated effort:** ~4 sessions, one per phase.

## Open Risks & Assumptions

- Assumes the user's IMAP servers offer implicit TLS with certificates trusted by Windows; a server that only worked with `novalidate-cert` will fail until its certificate is fixed or its CA is installed.
- Servers lacking both `MOVE` and `UIDPLUS` cannot run rules (reported as `NoMoveSupport`) rather than risking a plain `EXPUNGE`.
- Password login only; mailboxes requiring OAuth won't work.
- Until the user disables the helper's `email:clean`, both tools may act on the same INBOX (harmless, but double reporting).

## Success Criteria (Summary)

- The user adds a mailbox and rules in "Poczta", and after a normal START the INBOX is cleaned the way the helper did it, with deletions recoverable from Trash.
- No password appears in `settings.json`, logs, errors or the repo; failures show as "Poczta" in "Źródła".
- All gates (`cargo test`, clippy, fmt, lint, format, build, kitchen 168/168) pass.
