# Repository Guidelines

Day Navigator is a personal Windows 11 desktop app built on Tauri 2: a Rust backend in `src-tauri/` and a React 19 + TypeScript UI (Vite) in `src/`. Requirements (in Polish, brownfield MVP): `@context/foundation/prd.md`.

## Hard Rules

- No secrets anywhere: no passwords, tokens or keys in code, settings or the repo. Reach GitLab and GitHub only through the logged-in `glab` / `gh` CLIs; if logged out, report it instead of adding credentials. The one exception: IMAP mailbox passwords in Windows Credential Manager under the target prefix `com.sebas.day-navigator/mail/`, written, read and deleted only by `src-tauri/src/mail/credentials.rs`, never returned to the webview and never in `settings.json`, app files, logs, errors or the repo.
- Run `glab` / `gh` from Rust with a fixed program name and fixed argument lists: no shell, no string-built commands, no user-supplied flags. Read-only: never call a subcommand that creates, edits, closes, comments or assigns. An unreachable work GitLab (no VPN) is a calm "unavailable" state, not an alarm; a logged-out CLI is an error.
- Mail: IMAP is spoken only from `src-tauri/src/mail/`, over implicit TLS with certificate verification always on (no switch to skip it). The only source folder is INBOX. The only actions are moving a message to a configured folder or to Trash (a trashed one is also marked `\Seen`). Never create, delete or rename folders; never delete permanently: no `EXPUNGE` except `UID EXPUNGE` of exactly the UIDs just copied (the fallback for a server without `MOVE`).
- Work data (work vault content, company issues, hostnames, and mailbox labels, hosts, usernames, folder names and sender patterns) never goes into the repo, tests, fixtures, logs or the private space. Tests use invented data only.
- Vaults: the app never reads note text and never changes an existing vault file. The one exception is `issue_notes`: in `issueNotes.folder` it may check whether an issue note exists and create a missing one (create-new, never overwrite), then open it with `obsidian://open`. In that folder only, with a pattern starting with `{iid}`, it may also list the file names directly in the folder (no recursion, no note text) and open the one note whose name matches the pattern with any title.
- `settings.json` is written only by the `save_settings_section` command (`src-tauri/src/settings/`), on the user's "Zapisz": one section at a time (the settings dialog's sections, and the `mail` block, which "Poczta" edits), atomically through a transient `settings.json.tmp` in the same folder, keeping unknown top-level keys and the top-level order. A malformed or wrong-version file is never overwritten, a block changed on disk is refused, an invalid block is replaced only after confirmation, and the config dir is never created. Settings errors and logs carry no value.
- The `notices` block of `settings.json` gates three toasts only: new assignments (with review requests), GitLab/GitHub/mail source problems, and the tray STOP day summary. An invalid block keeps all on.
- Outside folders configured in settings, the app writes only its own state under its bundle identifier: the app config dir (`settings.json`, its transient `settings.json.tmp` and the window-state plugin's file), the app data dir (own tasks, the "To do" list, hidden-item snapshots (GitLab issues and merge requests by host and global id; GitHub issues by the lowercase `owner/name` repo key and issue number; each with a status fingerprint (GitLab issue scoped labels, empty for GitLab merge requests and GitHub), the baseline `updated_at`, the hide, settle, absent and change instants and the change reason; no title, URL, comment text or login), seen-assignment keys (opaque account key, kind, id) and their seeding markers (the opaque account key, or that key with a `:reviews` suffix for the review set, and one instant), the GitLab view's seen-until mark (opaque account key, one instant), GitHub seen-issue keys (lowercase `owner/name` repo key, issue number and two instants) with their per-repo seeding markers (the repo key and one instant), the GitHub view's seen-until mark (one instant), the GitLab view's remembered type choice and hidden-section expansion (one row: `all`/`issue`/`mergeRequest` and on/off; no filter values or other work data), work-time entries (start, end and an optional one-line note the user typed), today's event log (kind, local time, and the item reference and title or source name the dashboard shows; break records carry kind and local time only; `mail_run`: kind, local time and run counts only; other days are pruned)) and the app log dir. Nothing else there: no vault data and no work-source content beyond what is listed. Notes the user types (own tasks, work-time entries) stay in the app data dir, never in the app log or the event log. If a configured path is missing, show an error; never create it silently. In the configured `issueNotes.folder` the app only creates new issue notes (create-new, never overwrite) and never changes an existing file. The one write outside these folders: in a release build, while `autostart.enabled` is `true`, one value `com.sebas.day-navigator` under `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` holding the quoted exe path and `--autostart`; it is removed when the key is off. No other registry value is read or written (`StartupApproved` included). The app also keeps one Windows Credential Manager entry per mailbox under the target prefix `com.sebas.day-navigator/mail/`, holding its IMAP password, and no other credential; the mailboxes and their rules are the `mail` block of `settings.json`, which holds no password.
- Never render an empty plan or list in place of a failed source; surface the failure.
- Never bypass the pre-push hook (`--no-verify`) and never commit the denylist or its terms. `core.hooksPath` is relative, so push only from a checkout that contains `.githooks/pre-push`.
- Change-scoped docs (research, plans, reviews) go in `context/changes/<change-id>/`.

## Project Structure

- `src/` — React UI; entry `main.tsx`, root component `App.tsx`. One folder per feature (`src/health/`, `src/own-tasks/`); shared UI in `src/components/`.
- `src-tauri/src/lib.rs` — Tauri builder: register plugins and `#[tauri::command]` handlers here. `main.rs` only calls `day_navigator_lib::run()`.
- `src-tauri/capabilities/default.json` — permissions for the `main` window; add a plugin's permissions here when you add the plugin. `capabilities/break.json` holds the `break` window's (event listen/unlisten only).
- `src-tauri/tauri.conf.json` — app identity, window and bundle config; it declares the hidden `break` window (`break.html`, the second Vite entry next to `index.html`) and so holds two copies of `--bg` (`backgroundColor` of `main` and `break`): change all together.
- `src-tauri/src/breaks/` — the break rhythm (pure rules in `rules.rs`, `BreakEngine` and its thread in `engine.rs`); `idle.rs` is the only code that reads Windows idle time and plays the chime (tests use the `FakeIdle`). Every input goes through `BreakEngine::dispatch`; the tray and window events call it inside `spawn_blocking`. The break window never takes focus. The heads-up toast is not gated by `notices`. The settings dialog has nine sections (`issueNotes` is the ninth); the writer also takes `mail`, which the dialog does not show.
- `src-tauri/src/issue_notes/` — GitLab issue notes: pure rules in `rules.rs` (file name with a long title shortened to fit, stub, `obsidian://open` URI, find-by-iid matching where `{title}` is the only wildcard), IO in `mod.rs` that lists file names in `issueNotes.folder` only, never reads note text, and creates a missing note (create-new), and the `open_issue_note` command in `commands.rs`. While the GitLab lists hold another project's issue with the same iid, find-by-iid skips that issue's exact note and opens nothing if another candidate is left. It is the only code that touches a note file, under the vault exception above.
- `src-tauri/src/autostart/` — the only code that touches the Windows registry (`hkcu.rs`); tests use the in-memory `RunEntry` fake, never the real registry.
- `src-tauri/src/cli/` — the only code that starts `glab` / `gh`. A new call is a new `CliCall` variant with fixed arguments (read-only, covered by the guard test). Tests use the `fake-cli` bin (test-support only), never real work data.
- `src-tauri/src/source_refresh.rs` — the shared refresh skeleton (snapshot cell, thread with the `ThreadDown` stand-in, wait loop, publication, round tail). A source module (`gitlab_refresh.rs`, `github_refresh.rs`) keeps its fetch, rules and locks and calls the skeleton instead of copying it; skeleton log calls pass the source's `module_path!()` as the target.

## Frontend Conventions (React 19, no router)

- A feature folder holds `<Name>View.tsx` (the screen), `api.ts` (the only file that imports `invoke` from `@tauri-apps/api/core`; one typed function per command), `types.ts` (TS mirrors of Rust serde types) and `use<Name>.ts` (loading/error/data state).
- Navigation: `App.tsx` owns the active view in one piece of state and renders a one-row header bar that never wraps from 800 px (the work-time counter, always visible) plus the active view. No router or global state library without a plan that says so. The timer state is one `WorkTimerProvider` (a React context, `src/worktime/`) around the header and the views; read it through `useWorkTimer()` and never subscribe to the timer status a second time. The break status is one `BreakStatusProvider` (`src/breaks/`) read through `useBreakStatusContext()`; only the break window page (`src/break-window/`) calls `useBreakStatus()` itself. The list state of "Praca (GitLab)" (type, hidden, view filter) is one `GitlabListViewProvider` (`src/gitlab/`) read through `useGitlabListView()`; the type and the hidden expansion are remembered in the app data store (`gitlab_view_state`), the view filter stays in memory only (work data). The "Pokaż ukryte" toggle of "Projekty (GitHub)" is view state in memory only. The settings dialog (`src/settings/`) is held by `SettingsDialogProvider` around `<App />`; `useSettingsDialog()` is the only way to open it (`openAt(section)`).
- Modals: the shared `Dialog` (`src/components/Dialog/`, a native `<dialog>`) is the one modal pattern. `Popover` (`src/components/Popover/`) is the one non-modal bubble pattern.
- UI: check `src/components/` before adding a control. Header slots must fit the one-row budget; anything wider goes into a `Popover`. Header container-query thresholds are the only px literals allowed in header CSS, apart from `1px` borders. `kitchen-header.html` (`npm run dev`) is the header's visual gate: after any header change `window.measure()` must report 168/168 one row.
- Every view that shows a source renders loading, error (via `src/components/ErrorState.tsx`, with the time of the last successful refresh) and data. "Empty" is a data state with an explicit message.
- Styles: `src/styles/tokens.css` is the only place for values; no literal colours in any other CSS. Component CSS sits next to the component with a `dn-` prefix; view CSS is layout only. The theme is always dark (no `prefers-color-scheme`). The only copies of a token value are the two windows' `backgroundColor` in `src-tauri/tauri.conf.json` (`--bg`); change them together with `tokens.css`. `ErrorState` renders `SourceState kind="error"`. Design system: https://claude.ai/artifact/RAuK11sMerfzyBMr2gkiYY
- Domain rules (hidden-issue reappearance, "To do" limit and carry-over, work-time norm and deviation) live in Rust and are unit-tested there; the UI only displays results and sends user actions.

## Rust ↔ TypeScript Contracts

- `#[tauri::command]` input/output types are serde structs with `#[serde(rename_all = "camelCase")]`; error enums derive `thiserror::Error` + `Serialize` with `#[serde(tag = "kind", content = "detail")]` (see `SettingsError` in `src-tauri/src/settings.rs`).
- The TS mirror is a tagged union on `kind`. Change the Rust type and its TS mirror in the same commit.

## App Data Store

- App-owned records go only through `store::StoreHandle` (`src-tauri/src/store/`: SQLite, WAL, daily backup in `backups/`, 7 kept). No ad-hoc files for app data.
- A schema change = append a `Migration` to `store/schema.rs`; never edit a shipped one. Changes spanning records happen in one `write`. Store errors never carry row values or paths.
- Store commands are `async` and call `with_store` inside `spawn_blocking` (the `on_store` helper in `lib.rs`; the work-time commands use the generic `blocking`), never from a sync command: the health round holds the store lock during reopen and backup.
- The tray reports the store as "Dane aplikacji" (`app-data`). A damaged, newer or lost database is refused, never reset.
- Restoring: quit the app, copy a file from `backups/` over `day-navigator.db`, delete `day-navigator.db-wal` and `-shm`. Starting over on purpose: quit the app and clear both `day-navigator.db*` and `backups/` (a missing database next to existing backups is refused as `Missing`).
- Data slices reuse the crash harness in `src-tauri/tests/common/crash.rs`.

## Tauri 2 Only

- No v1 idioms: no `allowlist` in `tauri.conf.json`, no `tauri::api::*`, no `@tauri-apps/api/tauri` (use `@tauri-apps/api/core`).
- Adding a plugin = crate in `src-tauri/Cargo.toml` + `.plugin(...)` in `lib.rs` + npm `@tauri-apps/plugin-*` on the same major.minor + its permissions in `capabilities/default.json`. A plugin used only from Rust gets no npm package and no permissions (`window-state`).
- CSP: `app.security.csp` in `tauri.conf.json` allows only same-origin and IPC, and `freezePrototype` is on. A new kind of webview resource or connection (image, external request, inline `<style>`, a plugin with its own protocol, the asset protocol) needs a policy change. CSP applies only in a built app (`npm run tauri build -- --debug --no-bundle`), not in `tauri dev`, so check it there: the DevTools console must show no CSP violation and no "IPC custom protocol failed" (a blocked `connect-src` does not break the app, Tauri silently falls back to `postMessage`). `http://ipc.localhost` holds only while `useHttpsScheme` is off; turning it on needs `https://ipc.localhost`. `freezePrototype` applies in `tauri dev` too.
- Docs: https://v2.tauri.app/ , https://v2.tauri.app/plugin/ , https://docs.rs/tauri/2

## Build and Development Commands

- `npm install` — install frontend dependencies.
- `npm run tauri dev` — run the app; Vite serves on fixed port 1420 (`strictPort`), so free that port first.
- `npm run build` — `tsc` type check plus Vite build into `dist/`.
- `npm run lint` / `npm run format:check` (`npm run format` to fix) — ESLint and Prettier for `src/`.
- In `src-tauri/`: `cargo build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo audit`.

## Coding Style and Versions

- TypeScript runs `strict` with `noUnusedLocals` and `noUnusedParameters` (`@tsconfig.json`); `npm run build` must finish with zero errors.
- Versions: React 19, TypeScript 6 (do not upgrade to 7 until `typescript-eslint` supports it; 8.73 refuses TS 7.0), Vite 8. Prefer current React 19 APIs over older patterns.
- Rust uses edition 2024 and needs rustc 1.90 or newer (required by tauri 2.12). Code is `rustfmt`-formatted and clippy-clean.
- Keep the npm `@tauri-apps/*` packages and the Rust `tauri*` crates on the same major.minor; `npm run tauri dev` prints a mismatch error otherwise.

## Testing

Run `cargo test` in `src-tauri/` (unit, property and integration tests). Tests use invented data only. `src-tauri/tests/common` holds `test_store_dir()` and the crash harness (`crash.rs`). The UI has no test runner. Before every commit run `npm run lint`, `npm run format:check`, `npm run build`, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test`.

## Commits and Pull Requests

The remote is a public GitHub repository (MIT, see `LICENSE`), reached only through `gh`. Everything pushed is public: the work-data rule and the pre-push denylist matter all the more. CI is `.github/workflows/ci.yml`: every push runs secret scan, audits, lint/format (ESLint, Prettier, rustfmt, clippy) and build/test; a push to `main` also publishes the NSIS installer as a GitHub Release.

- Release: bump `version` in `src-tauri/Cargo.toml`, run `cargo build` to refresh `Cargo.lock`, commit both and push to `main`. No bump means nothing is published (CI still runs). `Cargo.toml` is the only version source; the `package.json` version is unused.
- One-time setup per clone: `git config core.hooksPath .githooks`, and a denylist of work terms at `%USERPROFILE%\.day-navigator\push-denylist.txt` (the pre-push hook blocks pushes without it).
- Stack background: `@context/foundation/tech-stack.md`, `@context/foundation/stack-assessment.md`.
