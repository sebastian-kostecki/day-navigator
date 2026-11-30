# Issue notes in Obsidian — Plan Brief

> Full plan: `context/changes/issue-notes/plan.md`

## What & Why

Clicking a GitLab issue in Day Navigator should open that issue's local Markdown note straight in Obsidian. Helper App normally syncs a note per issue into the work vault's `Issues/`, but it doesn't always run. So when the note is missing, the app creates a stub first, so one click always lands in a note.

## Starting Point

Today the issue title opens the GitLab web page. The app never touches a vault: this is a hard rule in AGENTS.md and a Non-Goal in the PRD. Opening files from Rust through `app.opener()` already exists for `settings.json` and the backups folder.

## Desired End State

In "Praca (GitLab)" and "To do", an issue title opens its note in Obsidian. If there is no note, the app creates a Helper App-style one and then opens it. The web page is one "external" icon away. An issue that is no longer on the GitLab lists (app just started, VPN off, an older To do entry) still opens its existing note, but no note is created for it. Failures appear as a calm message and nothing is created: not configured, folder missing, issue not on the list and no note yet, Obsidian not launched.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) |
| --- | --- | --- |
| Vault boundary | Check whether the note exists, and create a missing note (create-new, never overwrite); never read note text | Helper App doesn't always sync, and this is the smallest exception that still lands in a note every time. |
| Finding the note | Folder plus a file name pattern in settings (`{iid}`, `{project}`, `{title}`) | Helper App's naming isn't documented; a pattern fits it and survives changes. |
| Where it opens | `obsidian://open?path=<absolute path>`, launched from Rust | Always Obsidian, right vault picked from the path; no webview capability change. |
| Who creates the file | The app, with create-new | Obsidian's docs don't say whether `new` overwrites an existing file. |
| Stub content | Helper App-shaped frontmatter (Status, Milestone, Priority, Labels, Today), H1 title, GitLab link | A created note behaves like a synced one in queries and dashboards. |
| Click UX | Title opens the note; a separate external icon opens GitLab | "Click the issue, the note opens"; matches the GitHub row layout. |
| Scope | GitLab issues only, in GitLab view and To do | Matches `Issues/` in the vault; MRs and GitHub stay web-only. |
| Not configured | Message with a link to the "Notatki" settings section | Surfaces the failure instead of silently opening the web page. |
| Issue off the list | Open an existing note using the iid from the reference and the title from To do; never create one | The note is local, so starting without VPN or a closed To do entry still lands in it; creation stays tied to fresh GitLab data. |
| Helper App naming | Confirmed in Phase 1: `{iid} {title}`, forbidden characters removed | A wrong sanitising rule would create a duplicate note for every title with special characters. |
| Find by iid | When the exact name is missing, open the one file in the folder named `<iid> …` (names only, never contents); two matches give a message | A renamed issue or a small naming difference must not create a second note. |

## Scope

**In scope:**
- PRD, AGENTS.md and roadmap exception
- The ninth settings section "Notatki" (`issueNotes.folder`, `issueNotes.fileName`)
- The `issue_notes` Rust module and the `open_issue_note` command
- GitLab view and To do row changes

**Out of scope:**
- Reading or parsing notes, or searching the vault
- Updating existing notes
- Notes for merge requests and GitHub issues
- Template files
- `obsidian://new` and `obsidian://search`
- "Has a note" markers on rows
- Renaming notes when an issue is renamed

## Architecture / Approach

The UI sends only the issue reference. Rust then:
1. reads the `issueNotes` settings;
2. parses the iid and project from the reference, then finds the issue in the kept GitLab list or its closed section, and falls back to the To do entry's title (open-only);
3. renders the file name from the pattern;
4. checks the folder (never creates it);
5. creates the note with create-new if it is missing;
6. opens `obsidian://open?path=…` through an opener seam that tests replace with a fake.

The pure rules (file name, sanitising, stub YAML, URI encoding) are separate and fully unit-tested. Logs and errors never carry a title, path or vault name.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. Rules and the "Notatki" setting | The written exception and a saved `issueNotes` block | The exception is worded wider in one document than in another |
| 2. Opening a note in Rust | `open_issue_note`: find, create-once, open in Obsidian | Overwriting a real note (guarded by create-new and tests) |
| 3. UI in GitLab and To do | Title opens the note, external button opens the web page, clear errors | Losing quick access to the web page (mitigated by the icon) |

**Prerequisites:** Obsidian is installed with the notes folder inside a registered vault. The user can show one real Helper App note (name and frontmatter shape) at the end of Phase 1.
**Estimated effort:** about 2–3 sessions across 3 phases.

## Open Risks & Assumptions

- Helper App's file naming and exact frontmatter are assumed from `notes/idea.md` until the Phase 1 check confirms them.
- If the pattern uses `{title}`, renaming an issue on GitLab leads to a second note being created.
- Helper App may later overwrite or duplicate a note the app created; that is outside this app's control.
- Without Obsidian installed, Windows may show its own "choose an app" dialog instead of an error.

## Success Criteria (Summary)

- One click on a GitLab issue opens its note in Obsidian, creating it once when it is missing.
- No existing note is ever changed, and no note text is read.
- No title, path or vault name appears in the app log.
