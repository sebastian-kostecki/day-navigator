# Header measurements (kitchen page, 2026-11-30, after the review fixes)

Page: `kitchen-header.html` (`npm run dev`), "Moje zadania" active (the widest nav). Browser pane, not the built app; Windows text scaling not checked.

## `window.measure()`

At rest and with every question and error popover open: `oneRow` 168/168, `overflowing` empty.

## Smallest free width per header width

All minima are "stopped" with breaks "do 14:30".

| header width | free px | one row |
|---|---|---|
| 783 (800 window with a scrollbar) | 34.14 | 42/42 |
| 800 | 51.14 | 42/42 |
| 899 | 150.14 | 42/42 |
| 900 | 31.88 (was -0.13 before F2) | 42/42 |
| 1024 | 155.88 | 42/42 |
| 1199 | 330.88 | 42/42 |
| 1200 | 11.13 | 42/42 |
| 1280 | 91.13 | 168-frame run |
| 1600 | 411.13 | 168-frame run |

Free width = bar width minus its padding, gaps and the slots' widths. 783, 899, 900, 1199 and 1200 are the 800 px frames resized by hand; the page itself measures 800, 1024, 1280 and 1600 only.

## Baseline before the change

One row at rest in 0/42 (800), 1/42 (1024), 26/42 (1280) and 34/42 (1600) states; with the questions open, 16/42 at 1280.
