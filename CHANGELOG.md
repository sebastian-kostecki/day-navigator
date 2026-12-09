# Changelog

All notable changes to Nawigator dnia. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

Releasing: add entries under `[Unreleased]` as you go. Before bumping `version`
in `src-tauri/Cargo.toml`, move them to a new `## [<version>] - <YYYY-MM-DD>`
section. CI publishes that section as the GitHub Release description and
refuses to publish a version without one (`scripts/release-notes.sh`).

## [Unreleased]

## [0.16.0] - 2026-12-09

### Added

- **Any GitLab issue in "Do zrobienia":** paste an issue link in "Dodaj z linku".
  The app validates the link, reads the issue through the read-only `glab` CLI
  and adds it as a linked entry marked "z linku". It ticks only when GitLab
  reports the issue closed. Issues you are not assigned to work too.
- Linked entries are re-checked in the GitLab refresh round (at most 10 reads per
  round); one that could not be checked shows "nie udało się sprawdzić w
  GitLabie". Linked entries can open or create their issue note.
- Clear Polish errors for a bad link, a missing `glab`, an unreachable or
  logged-out GitLab, and an invalid GitLab settings block.

### Changed

- The app data store moves to schema v20 (two nullable columns for the linked
  project and issue number). A backup is taken as usual.

## [0.15.1] - 2026-12-09

### Changed

- **Raport dnia:** a calmer look for the mail's HTML part. The date reads in
  Polish words under a "Raport dnia" label, with a summary line (done, in
  progress, next). Each section shows its count; rows drop the grid and the
  number column, keep the reference and the title on one line with the note
  below, and in "Dziś" show the status as a dot and a word. The subject, the
  plain-text part and which entries go where are unchanged.

## [0.15.0] - 2026-12-08

### Added

- **Raport dnia:** a button in the day summary after STOP and in "Do zrobienia"
  previews today's report and e-mails it on "Wyślij". "Dziś" holds what you ticked
  today plus the open entries you check, "Dalej" every open entry. GitLab, GitHub
  and your Work tasks (with their notes) are included; Private tasks never are.
- The mail has an HTML and a plain-text part. It is sent over SMTP (TLS or required
  STARTTLS, certificate always verified) from a mailbox of "Poczta", with the
  password already stored for it, to the recipients you set. It is never sent
  automatically.
- A **Raport** section in the settings dialog (the `report` block): sending
  mailbox, SMTP server, sender, recipients, subject and footer.
- Today's event log records a sent report with its counts only.

### Changed

- The database is upgraded on first start (schema v19). Version 0.14.0 cannot
  open it afterwards.

## [0.14.0] - 2026-12-01

### Added

- **Poczta:** a new view that keeps IMAP mailboxes tidy with ordered rules by
  sender address (`*` and `?` wildcards): delete (move to the server's Trash and
  mark as read, optionally only mail older than N days) or move to a folder. Only
  INBOX is read, nothing is deleted permanently and no folder is created.
- The rules run after every successful START and on "Uruchom teraz", with no
  preview: they act on real mail at once. Each mailbox shows what was trashed and
  moved, a finished run adds one line with counts to today's event log, and
  "Poczta" appears as a source in **Źródła** and the tray.
- Mailbox passwords are kept in Windows Credential Manager, never in
  `settings.json`, app files or logs. The connection is IMAP over TLS (usually
  port 993) with the certificate always verified: a server with an invalid or
  mismatched certificate is refused.

### Changed

- "Praca (GitLab)" rows have two lines at every window width: the title (up to two
  lines) with its flags and actions, then the number, project, date and labels in
  aligned columns.
- The "source problems" notice covers mail too. An unreachable mail server shows
  as unavailable, without a notice.
- Keys `1`–`7` switch between the views.
- The database is upgraded on first start (schema v18). Version 0.13.0 cannot
  open it afterwards.

## [0.13.0] - 2026-11-30

### Added

- Breaks: while the work timer runs on a working day or half day off, a micro
  break (20 seconds) every 20 minutes and a long break (5 minutes) as every third
  one. A Windows notice warns 10 seconds ahead, then a small always-on-top
  window that never takes the keyboard shows the countdown and an idea; you can
  skip it or postpone it once. Time away from the keyboard counts as a break.
  Breaks are on by default after this update.
- Pause the breaks for 30 minutes, 1 hour or 2 hours from the header or the tray
  menu. Done and skipped breaks go into today's event log, and "Czas pracy" shows
  today's count.
- A **Przerwy** section in the settings dialog (the `breaks` block).
- GitLab issue notes: clicking an issue title in "Praca (GitLab)" or "Do
  zrobienia" opens its Markdown note in Obsidian. A missing note is created for
  an issue that is on the lists; an existing file is never changed and no note
  text is read. The web page is behind a separate icon. A new **Notatki** section
  sets the folder and the file name pattern (the `issueNotes` block).

### Changed

- The header is one bar that never wraps to a second row, from the minimum window
  width up. Narrower windows show the inactive tabs as digits, then also drop the
  `DAY/NAV` mark and the `REC` / `STOP` word.
- The START/STOP question and the work-time errors open in a bubble under the
  header instead of widening it. A counter that cannot be read shows "Czas pracy
  niedostępny" with a retry button.
- The break indicator in the header is short ("12 min", "do 14:30"); the full
  sentence shows on hover.
- The database is upgraded on first start (schema v17). Version 0.12.0 cannot
  open it afterwards.

### Fixed

- A START/STOP question dropped because the counter changed elsewhere (for
  example from the tray) no longer comes back later.

## [0.12.0] - 2026-11-28

### Added

- "Projekty (GitHub)": "Ukryj do zmiany" hides an issue until it changes.
  "Pokaż ukryte (n)" shows the hidden rows dimmed with the hide date. A hidden
  issue comes back marked "Zmienione" when it leaves the open list and returns,
  or when someone other than you comments; labels, edits and reactions do not
  bring it back. Two new read-only `gh` calls read your login and the issue's
  comments. (#31)
- "Projekty (GitHub)": a "Nowe" flag on issues that appeared since your last
  visit to the view. It clears when you leave the view or hide the window; the
  first visit shows none. GitHub gives no Windows notifications. (#30)
- `"githubRefresh": { "minutes": 10 }` in `settings.json` sets GitHub's refresh
  interval (1–14, default 10). The "GitHub niedostępny" card and GitHub's error
  states show the interval and the next try (HH:MM). An invalid value shows a
  notice in "Projekty (GitHub)" and uses 10. (#29)
- "Praca (GitLab)": a "Do review" section lists the merge requests where you are
  a reviewer, under the same settings filter, with "+" to "Do zrobienia". A new
  review request gives a Windows notice like a new assignment, whatever the
  filter says. (#35)
- "Praca (GitLab)": merge requests can be hidden too, assigned ones and those in
  "Do review". A hidden merge request comes back marked "Zmienione" after a
  comment by someone else, or after it leaves the open lists and returns;
  approvals, pushes and pipelines do not bring it back. A new read-only
  `glab api` call reads the merge request's comments. (#33)
- An "Ustawienia" dialog, opened by the gear button in the header, shows and
  changes the app's settings in seven sections. Each section is saved on its own
  into `settings.json` and takes effect without a restart. Unknown top-level keys
  and the order of the top-level keys are kept; formatting is normalised. A
  malformed file is never overwritten, a block changed on disk is not
  overwritten, and an invalid block is replaced only after you confirm it.
- A `notices` block (`newAssignments`, `sourceProblems`, `daySummary`, all on by
  default) turns off the Windows notices for new GitLab assignments and review
  requests, for GitLab or GitHub problems, and for the day summary.

### Changed

- The "Ustawienia" buttons in "Czas pracy" and in the GitLab filter bar open the
  dialog at their section; "Otwórz settings.json" is in the dialog footer.
- Autostart saved from the dialog applies at once in release builds. A hand edit
  of `autostart` still needs a restart.
- "Praca (GitLab)" remembers the type choice ("Wszystko" / "Zgłoszenia" /
  "MR-y") and "Pokaż ukryte" between runs. The filter values still reset; they
  are never stored. (#34)
- GitLab and GitHub refresh through one shared mechanism, with no visible
  change. (#28)

### Fixed

- "Praca (GitLab)": without VPN, the calm "GitLab niedostępny" card now has the
  session's last list under it, dimmed, and the view header shows that list's
  counts instead of only "źródło niedostępne". (#32)

## [0.11.0] - 2026-11-27

### Added

- "Czas pracy": Polish public holidays count out of the month's norm and show
  in the days table like a day off, with their name; a Saturday holiday shows
  a hint that another day off is owed. Turn the calendar off with
  `"workTime": { "holidays": false }` in `settings.json`.
- "Czas pracy": the daily norm is set in `settings.json` with
  `"workTime": { "dailyNormHours": 8 }` (1–10 hours in whole minutes, default 8).
  There is one value and no history, so a change recalculates every month,
  closed ones included. An invalid value is reported and the dashboard tiles
  show "raport niedostępny".
- "Czas pracy": half a day off, in the "Wolne" control of the days table
  ("nie" / "½" / "tak") and in the "Dzień" control of the "Wybrany dzień"
  panel. It counts half the daily norm, and the "Dni wolne" tile counts it as
  0.5. Existing days off stay whole days.
- "Czas pracy": a "Bieżący tydzień" panel shows the current Monday–Sunday week,
  also across a month or year boundary, day by day against the week's norm (the
  month's rule: holidays and days off count out, a half day off counts half), with the deviation up to today
  and what remains.
- "Czas pracy": a "Kopiuj miesiąc" button copies the shown month to the
  clipboard as tab-separated text that pastes into a spreadsheet: a summary,
  one row per day (kind, holiday name, sum, norm, deviation) and one row per
  entry with its note. Numbers use a decimal comma, for pl-PL Excel and Google
  Sheets.
- "Czas pracy": a work-time entry can have a short one-line note (up to 200
  characters). Set it when adding or editing the entry; the day's entry list
  shows it under the times.
- After STOP in the header, a dismissible "Podsumowanie dnia" panel shows
  today's work time, the month's deviation, what was ticked off in "Do
  zrobienia" and what carries over to tomorrow (no question asked). After STOP
  from the tray, a Windows notification shows today's work time and the
  month's deviation.
- The tray menu has START/STOP for the work-time counter (no confirmation,
  logged in the event log like the header). The tray tooltip shows today's
  work time under the source state, and the tray icon has a "counter running"
  variant (a source error still shows the error icon).
- The app can start with Windows into the tray (window hidden) with
  `"autostart": { "enabled": true }` in `settings.json`. Off by default; the
  state shows as "Autostart" in "Źródła".

## [0.10.1] - 2026-11-26

### Changed

- "Do zrobienia": the list uses the full width of the window. "Do wyboru"
  sits below it with GitLab, GitHub and "Moje zadania" side by side in three
  columns (one list in a narrow window), and "Stan źródeł" and "Dziennik
  zdarzeń" sit next to each other at the bottom.

## [0.10.0] - 2026-11-25

### Added

- "Praca (GitLab)": labels show as chips in their GitLab colours, with scoped
  `key::value` labels split as in GitLab, on assigned, hidden and closed rows.
- "Praca (GitLab)": "Projekty", "Etykiety" and "Kamienie milowe" lists with
  counts narrow the list inside the view. Clicking a label chip or a project
  in a row toggles it, active choices show as removable chips with
  "Wyczyść", and they last until the app closes. The `settings.json` filter
  still applies first.

### Changed

- The window has a dark title bar, starts in the app's background colour
  instead of white, and opens centred on first start.
- The app sets a Content Security Policy (only its own files and the
  backend) and freezes `Object.prototype` against prototype pollution.
- The entry in Windows Settings > Apps links to the project repository.
- The project is open source under the MIT license (`LICENSE`). The README
  has a contributing section, and `Cargo.toml` and `package.json` declare the
  license.

## [0.9.0] - 2026-11-24

### Changed

- The README now describes the app: features, privacy, requirements,
  install, configuration (`settings.json`) and development. It replaces the
  Tauri template text.
- The "Day Navigator — Konsola" design-system artifact now matches the app.
  The app itself does not change.

## [0.3.0] - 2026-11-24

### Added

- Dashboard: a "Dziennik zdarzeń" panel under "Stan źródeł" lists today's
  events: new GitLab assignments, ticking or removing "Do zrobienia" items,
  START/STOP, and a source going into error and back.
- "Czas pracy": a table of the month's days with entries, a bar against the
  day's norm, the sum and the deviation. Today is highlighted, days off are
  hatched, and a day off can be marked straight from the table.
- "Czas pracy": a read-only "Przypomnienia" panel shows the reminder
  thresholds, whether each one is on, and which values are defaults. An
  "Ustawienia" button opens the settings file.
- "Praca (GitLab)": a NOWE flag on items that appeared since the last visit,
  and the date next to hidden rows ("ukryte 18.11").
- "Praca (GitLab)": a FILTR bar shows the active filter values with a link to
  the settings, and the "GitLab niedostępny" card shows the refresh interval
  and when the next try happens.
- "Projekty (GitHub)": each issue row shows its labels.
- "Stan źródeł": the "Dane aplikacji" card shows the time of the last backup,
  the number of kept backups, the schema version, and a button that opens the
  backups folder.

### Changed

- The header, the dashboard and "Czas pracy" share one work-timer state, and
  the views share common UI components. No change in behaviour.

## [0.2.1] - 2026-11-24

### Added

- "Praca (GitLab)" and "Projekty (GitHub)": a "+" button on each row adds the
  item to "Do zrobienia", blocked at the list limit with the same hint as the
  picker; items already on the list show the "W DO ZROBIENIA" flag and a
  filled button that takes them off again.

### Changed

- The exe and the installer show the author in their copyright field; the
  package description and author are no longer template values.
- Release descriptions come from this changelog, with a link to the full
  list of changes since the previous release.

### Removed

- The unused Obsidian vault layer, and the vault and exclusion cards in
  "Stan źródeł". An older `settings.json` with vault paths still loads.

## [0.2.0] - 2026-11-24

### Added

- Source health: GitLab, GitHub and app data status in a panel and in the tray.
- Work tasks from a template in the "Zadania" view.
- App data store (SQLite) with daily backups.
- Read-only access to GitLab and GitHub through the logged-in `glab` and `gh`.
- "Praca (GitLab)": assigned GitLab issues, refreshed in the background, with
  an optional assignee filter.
- Work timer with an always-visible header counter and the "Czas pracy" view.
- "Moje zadania": own tasks.
- "Do zrobienia": a daily to-do list reconciled with GitLab.
- Work-time norm report with the deviation in the header and days off.
- Hiding an issue until it changes.
- Notifications about new assignments, with a refresh-interval setting.
- Work-timer reminders.
- "Projekty (GitHub)": assigned GitHub issues, also in "Do zrobienia".
- GitLab visibility filter, including recently closed issues.
- Konsola design system across all views, with a new app icon, notices and
  START/STOP confirmation; transparent app and tray icons.

### Fixed

- Dependency `url` updated to 2.5.9 (RUSTSEC-2026-0592).
- The build picks up changes in `src-tauri/icons`.

## [0.1.0] - 2026-11-21

### Added

- Safe vault access: settings, path guard, line-level edits and a vault trash.
- Windows installer (NSIS), built and published by CI on a version bump.
- Local pre-push guard against work terms.
