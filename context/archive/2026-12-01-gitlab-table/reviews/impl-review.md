<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: Tabela „Praca (GitLab)”: wiersz dwuliniowy z czytelnym tytułem

- **Plan**: context/changes/gitlab-table/plan.md
- **Scope**: Full plan (kroki automatyczne ukończone; wiersze Manual wszystkich faz oczekują)
- **Reviewed phases**: 1, 2, 3
- **Date**: 2026-12-01
- **Verdict**: NEEDS ATTENTION
- **Findings**: 0 critical, 3 warnings, 3 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | WARNING |
| Scope Discipline | PASS |
| Safety & Quality | WARNING |
| Architecture | PASS |
| Pattern Consistency | PASS |
| Success Criteria | PASS |

Kryteria automatyczne uruchomione ponownie na `fde96ba`: `npm run build` (bez `kitchen-gitlab.html` w `dist/`), `npm run lint`, `npm run format:check`, skany CSS, `cargo fmt --check`, `cargo clippy` i `cargo test` przechodzą. Wiersze Manual 1.4–1.6, 2.4–2.6 i 3.3–3.5 są nieodhaczone; sprawdzenia w WebView2 (3.4) nie było.

## Findings

### F1 — Przycisk tytułu zajmuje całą pustą szerokość komórki

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/gitlab/GitlabView.css:111
- **Detail**: `.gitlab-title { flex: 1 1 auto }` rozciąga sam przycisk. W ramce 1280 px przycisk ma 939 px przy tekście 109 px (zmierzone). Klik w puste miejsce wiersza zgłoszenia wywołuje `openNote`, które może utworzyć plik notatki i otworzyć Obsidiana; w wierszu MR otwiera przeglądarkę. Kolor hover i obrys fokusu też obejmują pustą przestrzeń. Przed zmianą przycisk nie rósł. Plan sam prosił o `flex: 1 1 auto` na tekście tytułu.
- **Fix**: `.gitlab-title { flex: 0 1 auto; min-width: 0; margin-right: auto; }` (przycisk kurczy się do tekstu, flagi zostają po prawej), potem ponowny `window.measure()`.
- **Decision**: FIXED (2026-12-01)

### F2 — Obrys fokusu na przycisku projektu jest ucięty

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src/gitlab/GitlabView.tsx:221
- **Detail**: Komórka projektu ma `truncate` (`overflow: hidden`), a obrys `:focus-visible` (2 px, offset 2 px) leży poza przyciskiem. Po Tab widać tylko cienką kreskę z prawej strony nazwy (sprawdzone na zrzucie). Zapewne istniało przed zmianą (ta sama komórka z `truncate`), ale ręczny krok 3.3 wymaga widocznego obrysu.
- **Fix**: Usunąć `truncate` z komórki danych projektu; przycisk sam ucina tekst wielokropkiem (`.gitlab-project-btn`).
- **Decision**: FIXED (2026-12-01)

### F3 — Bramka przepuszcza zepsute tytuły i brak etykiet

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src/kitchen/GitlabKitchen.tsx:458
- **Detail**: `judge()` sprawdza liczbę linii i `title` tylko w wierszach `#101` i `#102`, więc brak `title` w MR albo trzecia linia w innym wierszu przejdą. `baselineSpread` po cichu pomija ukryte chipy. Zdanie w AGENTS.md wymaga tylko wyrównania, braku przewijania i przycisków 40 px, więc da się je spełnić przy tytułach 0 px, czyli przy wadzie, którą ta zmiana usuwa.
- **Fix**: W `judge()` dodać dla wszystkich wierszy `lines <= 2` i `!truncated || hasTitle` oraz widoczność pierwszego chipa w wierszach z etykietami; w AGENTS.md wymagać `summary.pass` w każdej ramce.
- **Decision**: FIXED (2026-12-01)

### F4 — Stan disabled przycisku „OK” nie jest pokazany

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src/kitchen/GitlabKitchen.tsx:214
- **Detail**: Plan (Faza 3) mówi o wyłączonych przyciskach „ukryj/OK”. Jedyny wiersz w `busy` to `#103`, który nie ma `changed`, więc przycisku OK w nim nie ma.
- **Fix**: Dodać do `busy` także klucz zmienionego wiersza `#105`.
- **Decision**: FIXED (2026-12-01)

### F5 — Nieaktualne komentarze w kitchen sink

- **Severity**: 👁 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src/kitchen/GitlabKitchen.tsx:2
- **Detail**: Nagłówek mówi „so `@media` sees the frame's width”, a tabela nie ma już `@media`. Komentarz przy `judge()` wskazuje `context/changes/gitlab-table/plan.md`, który `/10x-archive` przeniesie.
- **Fix**: Poprawić pierwszy komentarz, a drugi skierować na regułę w AGENTS.md.
- **Decision**: FIXED (2026-12-01)

### F6 — Pięć flag naraz zostawia tytułowi ok. 60 px przy 800 px

- **Severity**: 👁 OBSERVATION
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src/gitlab/GitlabView.css:104
- **Detail**: Wiersz `!104` ma przy 800 px tytuł 60,6 px („Nowy formularz…”), a przy szerokości dokumentu 770 px 63 px, bez poziomego przewijania. Progi planu są spełnione, a flagi po prawej to decyzja z planowania. Pięć flag naraz to przypadek zmyślony; ile ich bywa na realnej liście, nie sprawdzono.
- **Fix A ⭐ Recommended**: Zostawić i ocenić przy ręcznym sprawdzeniu 3.4 na realnej liście.
  - Strength: Zgodne z decyzją z planowania; bez nowych wartości w CSS.
  - Tradeoff: Rzadki wiersz z wieloma flagami pozostaje słabo czytelny.
  - Confidence: MED — zależy od tego, ile flag mają realne wiersze.
  - Blind spot: Realna lista i WebView2.
- **Fix B**: Pozwolić flagom przejść pod tytuł, gdy zostaje mu za mało miejsca.
  - Strength: Tytuł zawsze czytelny.
  - Tradeoff: Wyższe wiersze, nowy próg szerokości tytułu w CSS, zmiana decyzji z planowania.
  - Confidence: MED — wymaga strojenia i nowego pomiaru.
  - Blind spot: Zachowanie przy ukrytym wierszu z datą i flagami.
- **Decision**: ACCEPTED (Fix A): bez zmiany w kodzie, ocena przy ręcznym sprawdzeniu 3.4
