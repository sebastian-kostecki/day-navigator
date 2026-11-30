---
change_id: app-nav-layout
title: App nav layout
status: archived
created: 2026-11-30
updated: 2026-11-30
archived_at: 2026-11-30T15:32:36Z
---

## Notes

Zmiana UI (`/10x-ui`): nawigacja aplikacji — trzeba przemyśleć, jak zmieścić wszystkie elementy, aby na żadnej szerokości okna nic nie zawijało się do dolnego wiersza; do tego sync z design systemem.

- **Jeden widok:** nagłówek aplikacji z nawigacją — `src/components/AppHeader/` wraz ze slotami z `App.tsx` (`WorkTimerHeader`, `BreakIndicator`, przycisk ustawień).
- **Źródło tokenów:** `src/styles/tokens.css` (wartości i style tekstu); komponenty w `src/components/`.
- **Wariant kontraktu:** istniejący design system — rozszerzamy, bez drugiej palety. Sync do artefaktu DS: https://claude.ai/artifact/RAuK11sMerfzyBMr2gkiYY (`components/AppHeader/README.md` + `preview.html`).
- **Decyzja (2026-11-30): wariant B — jeden górny pasek bez zawijania** (okno min. 800 px, domyślne 1280 px). Makieta: https://claude.ai/artifact/6ApPeDduM9sJuKe3e1XbQP
