# Sync checklist: design-system artifact vs. the one-row header

- Artifact: https://claude.ai/artifact/RAuK11sMerfzyBMr2gkiYY (type "Design System")
- Base version read: `1795862090-7262`
- Working copy: `context/changes/app-nav-layout/artifact/project/` (only changed and new files, plus `design-system.json`). Files were downloaded with CRLF line endings and edited keeping them.
- **Published 2026-11-30 after the user's yes:** files in version `1796050453-d8b4`, then the index in `1796050472-3613`. Read back: file listing (85 files, both `Popover` files new) and index. The cards on the live page were not looked at (row 5.4).

## Hash base (sha256 of each pulled file as read)

Compare with the live file before publishing. With `core.autocrlf=true` a checkout restores CRLF; a copy with LF endings will not match.

| path (under `project/`) | sha256 as read |
|---|---|
| `README.md` | `6a71fcb55fa47b2cb541e4a42dcad49cb5b64686b953cbd8dc0d8b258d2bd539` |
| `tokens.json` | `1daec9e0563ddb311f7a85d76e28fe2ebbfca30826c1a9607e2cbb88debc2ea0` |
| `design-system.json` | `63b9b23ef89160e993d752fbdc16678cd1580a990e74a302947d939a6728af4d` |
| `components/bundle.js` | `0d4a2678ad82050c46f4b3cc6f6e51a65ee3f04d589621fd0cf3d7abf26beab1` |
| `components/bundle.css` | `9456a6343995ba81a045a171ca52abdaa2fdcec8dc7629e2f225e2c19073b27e` |
| `components/index.d.ts` | `1158c735f2e5473fc870f27fb34122344c32210cc5c7f22cd237bbbac4cc3027` |
| `components/AppHeader/README.md` | `63c3992e520d6146b2d66437a10f9f3ef7e3b8f5b690d4ad8d0f0c8817af8f2e` |
| `components/AppHeader/preview.html` | `7456042cb97bbff6c2f2a929b4be5cfcff71a62ca7a2d3791bb158c24447beb1` |
| `components/Icon/README.md` | `e94f5d8608c9ca12b9efb05b650ddc64d389f71bfac672f5ae8f8b2b54105c1d` |
| `components/Icon/preview.html` | `633d56d177de9fce37401d1e0770427d1ed81d1675cf59012faf3ea44bde6f49` |

`components/Popover/README.md` and `components/Popover/preview.html` are new (not in the base listing).

## Items

Status: `published` = live in the artifact.

| # | item | code source | target file | change | status |
|---|------|-------------|-------------|--------|--------|
| 1 | AppHeader rules | `src/components/AppHeader/AppHeader.tsx`, `AppHeader.css`, `src/worktime/WorkTimerHeader.tsx`, `src/breaks/BreakIndicator.tsx` | `components/AppHeader/README.md` | one row, three steps (1200 / 900 px), break indicator, settings, question and errors in `Popover`; wrapping sentence removed | published |
| 2 | AppHeader preview | same, `src/kitchen/HeaderKitchen.tsx` | `components/AppHeader/preview.html` | 1280, 1024 and 800 px; running, question, action error, counter error chip, paused break; invented data | published |
| 3 | Popover card (new) | `src/components/Popover/Popover.tsx`, `Popover.css` | `components/Popover/README.md`, `preview.html` | neutral and error tones, group "Komunikaty" | published |
| 4 | Pause icon card | `src/components/Icon/Icon.tsx` | `components/Icon/README.md`, `preview.html` | `pause` added to the name list | published |
| 5 | Bundle runtime | `AppHeader.tsx`, `Popover.tsx`, `Icon.tsx` | `components/bundle.js` | AppHeader markup, new `Popover`, `pause` path, header component list | published |
| 6 | Bundle styles | `AppHeader.css`, `Popover.css`, `src/worktime/WorkTimerHeader.css`, `src/styles/tokens.css` | `components/bundle.css` | AppHeader and Popover sections verbatim; the counter's preview styles (needed by item 2) replaced verbatim; `.kbd` in the mono family group | published |
| 7 | Types | `Popover.tsx`, `Icon.tsx` | `components/index.d.ts` | `PopoverProps`, `pause` in `IconName`, `DayNav.Popover` | published |
| 8 | Text style `.kbd` | `src/styles/tokens.css` | `tokens.json` | style `kbd` (mono, 11px/16px, 400) after `code` | published |
| 9 | Brand book | items 1, 3, 4 | `README.md` | "Nawigacja i licznik" rewritten (one row, `Popover` as the non-modal pattern); `pause` in "Ikony"; `Popover` in "Komponenty" (21) | published |
| 10 | Index | | `design-system.json` | `lastChange` only | published |

## Files to publish

`project/README.md`, `project/tokens.json`, `project/components/bundle.js`, `project/components/bundle.css`, `project/components/index.d.ts`, `project/components/AppHeader/README.md`, `project/components/AppHeader/preview.html`, `project/components/Icon/README.md`, `project/components/Icon/preview.html`, `project/components/Popover/README.md`, `project/components/Popover/preview.html`, and last `project/design-system.json`.

## Publish order (done)

Adapted from `context/archive/2026-11-24-design-system-artifact-sync/plan.md`; this change has no SVG uploads and no fonts.

1. Re-read the index and every file to be replaced, and compare with the hash base above. If one differs, merge onto the newer text; do not overwrite it.
2. One publish with `url` = the artifact, `root` = `context/changes/app-nav-layout/artifact`, `file_path` = the absolute path of `project/README.md`, and `files` = the other changed and new `project/` paths (not the index).
3. Re-read the index, then publish `project/design-system.json` with only `lastChange` changed (set `at` to the actual publish time), keeping every other key as read.
4. Read back: the file listing, the index and the README; open the artifact and check the AppHeader, Popover and Icon cards and that the component list has Popover. Record the new version id here.

## Local preview check (2026-11-30)

Throwaway harness in the session scratchpad (`tokens.json` variables, `bundle.css`, React 18.3.1 UMD from jsDelivr, `bundle.js`, preview body), served on 127.0.0.1 and stopped afterwards.

- AppHeader, Popover, Icon: no console errors.
- AppHeader: all six bars 65 px high (one row plus the border) at 1280, 1024 and 800 px, no overflow.
- Live frame: STOP opens the question with focus on "Anuluj"; Escape closes it and returns focus; a second click on STOP cancels; "TAK, STOP" after 400 ms stops; key 2 switches the view; the error chip opens its bubble.

## Fixed after the first publish (asked by the user)

- `components/Notice/README.md`, the brand book's "Komunikaty" section and the `compact` comment in `components/index.d.ts` no longer say a compact `Notice` is used in the header (published in `1796050599-aab6`, then the index). `src/components/Notice/Notice.tsx:27` still has the old comment.

## Review fixes (not published)

Edited in the working copy after the implementation review (`reviews/impl-review.md`, F1-F8), CRLF kept. The live artifact does not have these yet; `design-system.json` is unchanged. Compare with the live files before publishing (the hash base above predates the first publish).

| target file (under `project/`) | change |
|---|---|
| `components/bundle.css` | middle step: bar gap `space-4`; `.dn-popover` gets `overflow-wrap: anywhere` |
| `components/bundle.js` | `Popover` ignores Escape that is already handled or belongs to an open dialog |
| `components/index.d.ts` | `AppHeader.children` comment |
| `components/AppHeader/README.md` | middle-step gap, a stale question is forgotten, opening a question puts the action error away |
| `components/AppHeader/preview.html` | the live frame forgets a stale question |
| `components/Popover/README.md` | Escape rule |
| `README.md` | `kbd` in the number styles ("Typografia") |

The old `compact` comment in `src/components/Notice/Notice.tsx` (see above) is fixed.
