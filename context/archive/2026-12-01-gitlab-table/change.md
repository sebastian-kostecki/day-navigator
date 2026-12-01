---
change_id: gitlab-table
title: GitLab table on a narrow window - readable title and a second row line
status: archived
created: 2026-12-01
updated: 2026-12-01
archived_at: 2026-12-01T08:11:55Z
---

## Notes

popraw widok tabeli na wąskim ekranie, może niektore dane w wierszu rozwijanym? bo obecnie tytuł to tylko krotkie info a tam jest najważniejsza tresc zadania

- Widok (jeden): tabela „Praca (GitLab)” — `src/gitlab/GitlabView.tsx` i `.css`, `src/components/DataTable/`.
- Źródło tokenów i komponentów: `src/styles/tokens.css` i `src/components/`. Wariant kontraktu UI: istniejący system projektowy (rozszerzamy go).
- Decyzja (2026-12-01, po obejrzeniu mocków): wariant A — stały drugi wiersz, bez rozwijania.
- Wymaganie: elementy drugiej linii są wyrównane względem siebie (wspólna linia bazowa; na mocku nazwa projektu stała nierówno względem reszty).
- Decyzja (2026-12-01, po researchu): tytuł zawija się do 2 linii na każdej szerokości okna, także w szerokim układzie.
