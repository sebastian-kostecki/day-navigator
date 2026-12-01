---
date: 2026-12-01T07:54:11+01:00
researcher: Claude (Sonnet 5.5)
git_commit: 41934f7b30c3c3b9cc95ba2a923ae1ba3ded09aa
branch: develop
repository: day-navigator
topic: "Tabela „Praca (GitLab)” na wąskim oknie: pełny tytuł i druga linia wiersza"
tags: [research, ui, GitlabView, DataTable, 10x-ui]
status: complete
last_updated: 2026-12-01
last_updated_by: Claude (Sonnet 5.5)
last_updated_note: "Użytkownik zdecydował: tytuł do 2 linii na każdej szerokości okna; Open Question 1 rozstrzygnięte."
---

# Research: tabela „Praca (GitLab)” na wąskim oknie (gitlab-table)

**Date**: 2026-12-01T07:54:11+01:00
**Researcher**: Claude (Sonnet 5.5)
**Git Commit**: 41934f7b30c3c3b9cc95ba2a923ae1ba3ded09aa
**Branch**: develop
**Repository**: day-navigator

## Research Question

Audyt UI jednego widoku: tabela „Praca (GitLab)” (`src/gitlab/GitlabView.tsx` i `.css`, `src/components/DataTable`) przy 800–1280 px. Zapisać zarzuty `/10x-ui`, porównać stały drugi wiersz z rozwijanym (dostępność, role tabeli, wpływ na tabele czasu pracy), zmierzyć szerokości w przeglądarce na zmyślonych danych, zaproponować kitchen sink.

Decyzja podjęta w rozmowie przed researchem (`change.md`): **wariant A, stały drugi wiersz**, z elementami drugiej linii wyrównanymi względem siebie. Porównanie wariantów poniżej jest uzasadnieniem, nie otwartym wyborem.

## Summary

- **Najgorszy punkt to okno tuż powyżej 900 px.** Przy 901 px kolumna tytułu ma 67 px, a w zmierzonych wierszach z flagami tekst tytułu ma 0 px i flagi nachodzą na kolumnę „Projekt”. Przy 900 px ta sama kolumna ma 410 px.
- **Domyślne 1280 px też obcina:** w 2 z 3 zmierzonych wierszy (oba z flagami) tytuł jest ucięty.
- **Drugą linię da się zrobić w samym widoku** (`GitlabView.css/.tsx`), bez zmiany `DataTable`. Tabele czasu pracy i design system zostają bez zmian.
- **Wyrównanie wymaga stałych szerokości** torów numeru, projektu i daty: każdy wiersz jest osobnym gridem (`DataTable.css:1-7`), więc tory `auto` dałyby inne pozycje w każdym wierszu.
- **Nagłówków kolumn nie wolno chować przez `display:none`**, jeśli ich dane zostają widoczne w drugiej linii.

## Pomiary

Warunki: panel przeglądarki, `npm run dev`, prawdziwy `GitlabView` z zamockowanym IPC Tauri, 3 zmyślone zgłoszenia (bez flag; z „Zmienione”; z „Nowe” i „Draft”), brak pionowego paska przewijania. Nie mierzone w WebView2 ani w zbudowanej aplikacji.

| Okno | Kolumna tytułu | Tekst: bez flag | z 1 flagą | z 2 flagami |
| --- | --- | --- | --- | --- |
| 800 px | 310 px | 310 | 229 | 207 |
| 900 px | 410 px | 410 | 329 | 307 |
| 901 px | 67 px | 67 | 0 | 0 |
| 1000 px | 166 px | 166 | 85 | 63 |
| 1100 px | 266 px | 266 | 185 | 163 |
| 1280 px | 446 px | 435 z 435 (cały) | 365 z 527 | 343 z 453 |

W tych sześciu szerokościach: wysokość wiersza 53 px, brak poziomego przewijania strony, przycisk tytułu bez atrybutu `title`. Przy 800 i 900 px ukryte są 2 komórki nagłówka (Projekt, Etykiety).

W układzie 7 kolumn kolumna tytułu = szerokość okna − 834 px (zgodne z pomiarem przy 901, 1000, 1100 i 1280). Pionowy pasek przewijania przy długiej liście odejmie od tego swoją szerokość (nie mierzona).

## Charges

Status mapowania na fazy ustali `/10x-plan`.

1. **Przypadkowa architektura — próg 900 px i 688 px stałych kolumn.** `src/gitlab/GitlabView.css:55`, `:109-118`.
   *Wpływ:* w oknie nieco szerszym niż 900 px nie da się rozpoznać zadania po tytule.
2. **Przypadkowa architektura — tytuł w jednej linii bez podpowiedzi.** `src/gitlab/GitlabView.tsx:180-198`, `GitlabView.css:82-87`. Karta DataTable w design systemie prosi o pełny tekst w `title` przy obcinaniu.
   *Wpływ:* pełną treść widać dopiero po otwarciu notatki lub GitLaba.
3. **Przypadkowa architektura — flagi i data ukrycia w komórce tytułu.** `src/gitlab/GitlabView.tsx:199-214`, `GitlabView.css:74-99`.
   *Wpływ:* nowa lub zmieniona pozycja, czyli ta do przeczytania, ma najmniej miejsca na tytuł (przy 901 px: zero).
4. **Przypadkowa architektura — do 900 px projekt i etykiety znikają.** `src/gitlab/GitlabView.css:114-117`.
   *Wpływ:* nie widać projektu ani etykiet, a filtr po kliknięciu zostaje tylko w listach nad tabelą.
5. **Wiersz nie ma drugiej linii.** `src/components/DataTable/DataTable.tsx:35-52`, `DataTable.css:1-17`.
   *Wpływ:* widok ma dziś do wyboru tylko ukrywanie kolumn.
   *Korekta po researchu:* nie trzeba rozszerzać `DataTable`; wystarczy `grid-template-areas` w CSS widoku na istniejących płaskich komórkach. Slot w `DataTable` miałby jednego użytkownika.

## Detailed Findings

### Układ i konsumenci

- `GitlabTable` obsługuje trzy tabele: przypisane (`GitlabView.tsx:614`), „Do review” (`:450`), zamknięte (`:399`). Zmiana dotknie wszystkich trzech; zamknięte nie mają akcji (`:310-312`).
- Pozostali użytkownicy `DataTable`: `src/worktime/DaysTable.tsx:152-178` i `src/worktime/WeekSummary.tsx:197-221`. Zmiana ograniczona do `.gitlab-table` ich nie dotyka.
- W przejrzanym `src` nie znaleziono selektorów `nth-child` na tabeli, JS mierzącego wiersze ani testów UI.
- Blok `@media (max-width: 600px)` (`GitlabView.css:120-130`) jest nieosiągalny przy zwykłym powiększeniu: `minWidth` okna to 800 (`src-tauri/tauri.conf.json:17`).

### Druga linia (wariant A) — szkic dla planu

- Obszary w wąskim układzie: linia 1 `typ | tytuł (przez nr–etykiety) | akcje`, linia 2 `· | nr | projekt | data | etykiety | akcje`.
- Stałe tory, np. nr 56 px, projekt 96 px z wielokropkiem, data 96 px, etykiety `minmax(0,1fr)` z zawijaniem. Z tymi wartościami i akcjami 136 px tytuł dostałby przy 800 px ok. 510 px (dziś 207–310 px). To wyliczenie, nie pomiar.
- Linia bazowa: `align-items: baseline` dla komórek drugiej linii. Ryzyko: komórki z `overflow: hidden` (`.gitlab-project-btn` `:154-160`, `LabelChip`) i różne czcionki (projekt sans 13 px, data mono 12 px, etykiety 11 px). Niesprawdzone; musi to mierzyć bramka wizualna.
- `DataTable` ma `gap` używany też jako odstęp między liniami, brak pionowego paddingu i `align-items: center` (`DataTable.css:1-17`): widok musi je nadpisać.
- Tytuł do 2 linii: obecnie `nowrap` (`GitlabView.css:82-87`). Clamp lepiej na wewnętrznym `span` niż na `button`; w WebView2 niesprawdzone.

### Role tabeli i dostępność

- Dziś: `role="table"` z etykietą, `row`, `columnheader`/`cell`, bez `rowgroup` (`DataTable.tsx:18,38,77`).
- Wiersz dwuliniowy musi zostać jednym `role="row"`.
- `display:none` usuwa komórkę z drzewa dostępności. Nagłówki Nr, Projekt, Etykiety, Zmiana należy w wąskim układzie ukryć wizualnie (technika `.dn-sr-only`, `src/styles/layout.css`), inaczej nagłówek ma 3 komórki, a wiersz 7.
- Kolejność czytania i tabulacji idzie po DOM (etykiety przed datą), a na ekranie data stoi przed etykietami. Data nie przyjmuje fokusu, więc tabulacja się nie zmienia.
- Ocena z wiedzy o WAI-ARIA, bez testu z czytnikiem ekranu.

### Stały drugi wiersz a rozwijany

| | A: stały (wybrany) | B: rozwijany |
| --- | --- | --- |
| Dostępność | bez nowych kontrolek | przycisk z `aria-expanded` na każdym wierszu, dodatkowy przystanek Tab |
| Role tabeli | jeden wiersz, nagłówki ukryte wizualnie | to samo oraz szczegóły wewnątrz komórek wiersza |
| Stan | brak | zbiór rozwiniętych wierszy |
| Tabele czasu pracy | bez wpływu przy CSS tylko w widoku | tak samo |

W przeszukanym archiwum nie znaleziono decyzji odrzucającej wiersze dwuliniowe ani rozwijane.

### Dodatkowe ustalenie: 4 przyciski w 136 px

Zmienione zgłoszenie ma 4 przyciski (`GitlabView.tsx:249-272`). `.dn-btn-icon` ma 40 px (`Button.css:30-35`), więc 4 z odstępami to 172 px przy torze 136 px; przyciski ściskają się do ok. 31 px (widoczne na zrzucie przy 901 px). Poza pięcioma zarzutami; plan powinien zdecydować, czy poszerzyć tor akcji.

## Kitchen sink (propozycja)

- `kitchen-gitlab.html` + `src/kitchen/` (jak `kitchen-header.html`, `src/kitchen/main.tsx`), poza `build.rollupOptions.input` w `vite.config.ts`.
- Prawdziwa `GitlabTable` (dziś nieeksportowana, `GitlabView.tsx:278`) z `GitlabListViewContext` i zaślepionymi akcjami; dane tylko zmyślone (`acme/*`, `gitlab.example.invalid`).
- Szerokości: 800, 900, 901, przy nowym progu (próg−1 i próg), 1280.
- Wiersze: długi tytuł, wszystkie flagi, ukryty, wiele etykiet i etykiety `klucz::wartość`, bez etykiet, długa nazwa projektu, daty względne i pełne, 4 przyciski, tabela zamkniętych.
- `window.measure()`: szerokość i liczba linii tytułu, brak poziomego przewijania, ta sama pozycja x numeru, projektu i daty we wszystkich wierszach, różnica linii bazowych w drugiej linii.
- Stany: default, hover, focus-visible (tytuł, projekt, etykieta, akcje), disabled (przyciski w trakcie akcji), empty (`dn-empty` w panelu). Error i loading należą do widoku, nie do wiersza: N/A w tym kitchen sink.
- Kitchen z ramkami o stałej szerokości nie uruchomi `@media`; wtedy potrzeba `@container` albo zmiany rozmiaru okna.

## Architecture Insights

- `DataTable` to szkielet; szablon kolumn, ukrywanie i typografia należą do CSS widoku (`context/archive/2026-11-24-shared-ui-tools/plan.md:145`).
- Zmiana tylko w CSS/TSX widoku nie wymaga synchronizacji design systemu (precedens: `context/archive/2026-11-26-dashboard-fix-v1/plan.md:15,45`). Zmiana `DataTable`, `Flag`, `LabelChip` lub `Button` by wymagała.
- Próg przez `@container`: kontener musi być przodkiem `.gitlab-table` (np. `.gitlab-lists`, który obejmuje trzy tabele). Wzorzec: `src/components/AppHeader/AppHeader.css:2-3,81`. Wpływ `container-type` na popovery `MultiSelect` wewnątrz tego kontenera: niesprawdzony.
- Literały typografii w widoku (`GitlabView.css:67,78-79`) powielają style tekstu z `tokens.css`; porządek przy okazji, nie osobny zarzut. Skan nie znalazł literalnych kolorów w `src/gitlab` i `DataTable`.

## Historical Context (from prior changes)

- `context/archive/2026-11-25-gitlab-issue-labels/plan.md:19,164,177` — chipy etykiet zawijają się, ukryte poniżej 900 px. Zmiana A odwraca ukrywanie.
- `context/archive/2026-11-30-issue-notes/plan.md:30,288` — tytuł zgłoszenia otwiera notatkę, GitLab ma osobny przycisk. Obowiązuje.
- `context/archive/2026-11-30-app-nav-layout/reviews/impl-review.md:36-53` — pomiar tylko w dyskretnych szerokościach przeoczył przepełnienie tuż powyżej 900 px. Stąd 900/901 w bramce.
- `context/foundation/prd.md:179-182` — z wiersza muszą być dostępne: flaga NOWE i data ukrycia, etykiety, „+” i „W Do zrobienia”.
- `context/archive/2026-11-30-app-nav-layout/artifact/project/README.md:33` — „szeroka tabela w przewijanym poziomo pudełku” przeczy komentarzowi w `GitlabView.css:107-108`. Wariant A nie potrzebuje przewijania.

## Related Research

- `context/archive/2026-11-30-app-nav-layout/research.md` — wzorzec pomiaru i kitchen sink.

## Open Questions

1. ~~Tytuł do 2 linii także w szerokim układzie?~~ **Rozstrzygnięte (2026-12-01): tak, na każdej szerokości.** Powód: przy 1280 px ucięte były 2 z 3 zmierzonych tytułów. Dla planu: wiersz szerokiego układu może być wyższy niż dzisiejsze 53 px; atrybut `title` zostaje potrzebny dla tytułów dłuższych niż 2 linie; kitchen sink mierzy liczbę linii także przy 1280 px.
2. ~~**Próg wąskiego układu.** W rozmowie: ok. 1100 px; przy 1100 px szeroki układ daje tytułowi 266 px, z flagami 163 px. Przy 1200 px byłoby to ok. 366 px (wyliczenie).~~ **Rozstrzygnięte (2026-12-01, planowanie): jeden układ dwuliniowy na każdej szerokości, bez progu.**
3. ~~`@container` czy `@media` (sprawdzić popovery).~~ **Rozstrzygnięte (2026-12-01, planowanie): bez progu nie ma czego wybierać; tabela nie używa ani `@container`, ani `@media`.**
4. ~~Tor akcji: 136 px czy 172 px.~~ **Rozstrzygnięte (2026-12-01, planowanie): 172 px.**
