# Tabela „Praca (GitLab)”: wiersz dwuliniowy z czytelnym tytułem — plan implementacji

## Overview

Wiersz tabeli „Praca (GitLab)” dostaje jeden układ dwuliniowy na każdej szerokości okna (od 800 px). Linia 1: typ, tytuł do 2 linii z flagami po prawej, akcje. Linia 2: numer, projekt, data i etykiety w stałych torach, wyrównane między wierszami. Zmiana obejmuje tylko CSS i TSX widoku (`src/gitlab/`) oraz nową stronę kitchen sink z pomiarem. Powód: przy 901 px tytuł ma dziś 67 px, a w wierszach z flagami 0 px; przy 1280 px ucięte są 2 z 3 zmierzonych tytułów (`research.md`, Pomiary).

## Current State Analysis

- Każdy wiersz `DataTable` jest osobnym gridem z szablonem `--dn-table-cols` (`src/components/DataTable/DataTable.css:1-7`), z `gap: var(--space-3)`, `align-items: center` i bez pionowego paddingu.
- Widok ustawia 7 kolumn, z czego 688 px jest stałych (`src/gitlab/GitlabView.css:55`). Do 900 px chowa projekt i etykiety przez `display: none` (`:109-118`). Blok `@media (max-width: 600px)` (`:120-130`) jest nieosiągalny, bo `minWidth` okna to 800 (`src-tauri/tauri.conf.json:17`).
- Tytuł jest w jednej linii z wielokropkiem, bez atrybutu `title` (`GitlabView.tsx:180-198`, `GitlabView.css:82-87`). Flagi i „ukryte <data>” stoją w tej samej komórce (`GitlabView.tsx:199-214`).
- `GitlabTable` (`GitlabView.tsx:278-325`, nieeksportowany) obsługuje trzy tabele: przypisane (`:614`), „Do review” (`:450`) i zamknięte (`:399`, bez akcji). Inni konsumenci `DataTable` (`src/worktime/DaysTable.tsx`, `WeekSummary.tsx`) nie mają klasy `.gitlab-table`.
- Zmienione zgłoszenie ma 4 przyciski po 40 px (`Button.css:30-35`), czyli 172 px w torze 136 px. Przyciski ściskają się do ok. 31 px.
- Kitchen sink nagłówka (`kitchen-header.html`, `src/kitchen/main.tsx`, `src/kitchen/HeaderKitchen.tsx`) to wzorzec bramki: prawdziwe komponenty, konteksty z wymyślonymi wartościami, `window.measure()`. Strona nie jest wejściem builda (`vite.config.ts:15`).

## Desired End State

- Na każdej szerokości od 800 do 1280 px każdy wiersz trzech tabel GitLaba ma:
  - w linii 1: chip typu, tytuł zawinięty do najwyżej 2 linii, flagi i „ukryte <data>” po prawej stronie tytułu, akcje;
  - w linii 2: numer, projekt, datę i etykiety.
- Kolumny numeru, projektu i daty mają tę samą pozycję x we wszystkich wierszach na stronie. Teksty linii 2 stoją na jednej linii bazowej.
- Tytuł dłuższy niż 2 linie kończy się wielokropkiem i pokazuje pełny tekst w podpowiedzi (`title`).
- Wszystkie przyciski akcji mają pełne 40 px.
- Strona nigdy nie przewija się w poziomie.
- `kitchen-gitlab.html` (`npm run dev`) pokazuje to w ramkach 800/900/901/1000/1280 px. `window.measure()` raportuje wynik, a AGENTS.md wskazuje tę stronę jako bramkę tabeli.

### Key Discoveries:

- Drugą linię da się zrobić samym `grid-template-areas` w CSS widoku na istniejących płaskich komórkach. `DataTable` zostaje bez zmian, więc design system nie wymaga synchronizacji (`research.md`, Charge 5 i Architecture Insights; precedens `context/archive/2026-11-26-dashboard-fix-v1/plan.md:15,45`).
- Wyrównanie między wierszami wymaga stałych torów, bo każdy wiersz jest osobnym gridem. Tory `auto` dałyby różne pozycje w każdym wierszu.
- `.dn-sr-only` (`src/styles/layout.css:68-78`) ma `position: absolute`, więc wypada z siatki. Nagłówki Nr, Projekt, Etykiety i Zmiana zostają w drzewie dostępności (7 `columnheader` jak 7 `cell`) i nie zajmują miejsca.
- `.link-button` ma już `text-align: left` (`layout.css:81-89`), więc zawinięty tytuł w przycisku nie będzie wyśrodkowany.
- Klasy tekstu z tokenów: `.item` 14/20 (`tokens.css:169-173`) odpowiada dzisiejszym literałom tytułu (`GitlabView.css:78-79`); `.meta` i `.code` mają 12/16 (`tokens.css:181-185,218-222`).
- `GitlabListViewContext` jest eksportowany (`src/gitlab/useGitlabListView.ts:18`), więc kitchen sink poda tabeli kontekst bez IPC. `TodoPicks` to `ReturnType<typeof useTodoPicks>` (`src/todo/useTodoPicks.ts:58`), a kitchen sink składa jego zaślepkę.

## What We're NOT Doing

- Bez zmian w `DataTable`, `Flag`, `LabelChip`, `Button`, `SourceChip` i w tokenach, więc bez synchronizacji artefaktu design systemu.
- Bez wiersza rozwijanego (wariant B odrzucony 2026-12-01).
- Bez szerokiego układu 7-kolumnowego nad progiem i bez `@media`/`@container` dla tabeli. Jeden układ na każdej szerokości (decyzja z planowania).
- Bez zmian w tabelach czasu pracy, w pasku filtrów i w nagłówku widoku.
- Bez testów zrzutów ekranu (repo nie ma runnera UI) i bez nowych zależności.
- Bez zmian w Rust, kontraktach IPC i danych.

## Implementation Approach

Najpierw bramka, potem układ. Faza 1 buduje `kitchen-gitlab.html` na dzisiejszym kodzie i zapisuje pomiar wyjściowy. Faza 2 przebudowuje CSS/TSX widoku i ten sam pomiar musi pokazać cel. Faza 3 dokłada macierz stanów, regułę w AGENTS.md i sprawdzenie w prawdziwym WebView2.

Kitchen sink używa ramek `iframe` o stałej szerokości (każda ładuje `kitchen-gitlab.html?frame`). W ramce `@media` reaguje na jej szerokość, więc pomiar wyjściowy z Fazy 1 pokazuje prawdziwe zachowanie progu 900 px. Ramka renderuje też prawdziwy `main.container` z panelem, więc narzut strony jest taki jak w aplikacji.

Docelowa siatka wiersza (Faza 2): tory `typ 56px | nr 56px | projekt 96px | data 96px | etykiety minmax(0,1fr) | akcje 172px`.
- Wiersz danych ma dwa wiersze obszarów:
  - `"type title title title title actions"`;
  - `"type nr project when labels actions"`.
- Wiersz nagłówka ma jeden wiersz obszarów: `"type title title title title actions"`.

Wyliczenie (nie pomiar), z narzutem strony ok. 42 px z `research.md`:

| Okno | Komórka tytułu | Obszar etykiet |
| --- | --- | --- |
| 800 px | ok. 474 px | ok. 190 px |
| 1280 px | ok. 954 px | ok. 670 px |

## Critical Implementation Details

- **Linia bazowa drugiej linii.** `LabelChip` ma `overflow: hidden` (`LabelChip.css:8`), a dla takich pudełek przeglądarki potrafią liczyć linię bazową od dolnej krawędzi. Dlatego wszystkie teksty linii 2 dostają tę samą wysokość linii 16 px: numer i data mają już `.code`, projekt dostaje `.meta`, chipy mają 16 px z `Chip.css`/`LabelChip`. Wtedy `align-items: baseline` i środkowanie dają ten sam wynik. Bramka mierzy rozrzut (≤ 1 px) i ona rozstrzyga, którą metodę zostawić.
- **Odstępy siatki.** `gap` z `DataTable.css:4` działa też między liniami obszarów. Widok nadpisuje w `.gitlab-table .dn-table-body` odstęp wierszy (`row-gap: var(--space-1)`) i dodaje pionowy padding `var(--space-2)`. `min-height: var(--size-row)` zostaje.
- **Clamp tytułu na wewnętrznym `span`, nie na `button`.** Przycisk zostaje elementem klikalnym z `title`. Ograniczenie do 2 linii (`display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden`) dostaje `span` w środku. Wariant bez przycisku (MR bez URL) to sam `span`.

## Phase 1: Kitchen sink tabeli i pomiar wyjściowy

### Overview

Strona dev-only z prawdziwą `GitlabTable` w ramkach o stałych szerokościach, na zmyślonych danych, z `window.measure()`. Pomiar dzisiejszego układu trafia do folderu zmiany jako punkt odniesienia.

### Changes Required:

#### 1. Eksport tabeli z widoku

**File**: `src/gitlab/GitlabView.tsx`

**Intent**: Kitchen sink ma renderować tę samą `GitlabTable`, którą widzi użytkownik, a nie kopię.

**Contract**: `GitlabTable` oraz typy `RowActions` i `TableRow` stają się eksportami nazwanymi. Sygnatury i zachowanie zostają bez zmian.

#### 2. Strona `kitchen-gitlab.html`

**File**: `kitchen-gitlab.html`, `src/kitchen/gitlabMain.tsx`, `src/kitchen/GitlabKitchen.tsx`, `src/kitchen/GitlabKitchen.css`

**Intent**: Bramka wizualna tabeli na wzór `kitchen-header.html`. Bez `?frame` strona pokazuje ramki `iframe` o szerokościach 800, 900, 901, 1000 i 1280 px (wysokość dopasowana do treści). Z `?frame` renderuje `main.container` z trzema panelami: przypisane (z akcjami), „Do review” i zamknięte (bez akcji, nagłówek „Zamknięte”).

**Contract**:
- Strona nie jest wejściem `build.rollupOptions.input` w `vite.config.ts`.
- Komentarz na górze wejścia mówi, że strona jest dev-only (jak `src/kitchen/main.tsx:1`).
- Kontekst i akcje:
  - konteksty podane bezpośrednio (`GitlabListViewContext` ze stałą `selection` i no-opami);
  - `RowActions` z zaślepką `TodoPicks` i no-opami;
  - zbiór `busy` z jednym kluczem dla stanu disabled w Fazie 3;
  - bez wywołań IPC przy renderze.
- Wiersze (wszystkie dane zmyślone: projekty `acme/*`, URL-e `https://gitlab.example.invalid/...`):
  - tytuł krótki;
  - tytuł na ok. 3 linie przy 800 px;
  - tytuł z jednym bardzo długim słowem;
  - wszystkie flagi naraz (Nowe, Zmienione, Draft, Do review, W Do zrobienia);
  - ukryty z datą;
  - zmienione zgłoszenie z 4 przyciskami;
  - MR bez URL;
  - wiele etykiet i etykiety `klucz::wartość`;
  - bez etykiet;
  - długa ścieżka projektu;
  - daty względne („12 min temu”, „2 godz. temu”) i starsze („3 dni”, „tydz.”).

#### 3. `window.measure()`

**File**: `src/kitchen/GitlabKitchen.tsx`

**Intent**: Liczby zamiast oceny na oko, także przy 901 px (lekcja z `context/archive/2026-11-30-app-nav-layout/reviews/impl-review.md:36-53`).

**Contract**: `window.measure()` w stronie zewnętrznej czyta dokumenty ramek (to samo pochodzenie). Dla każdej szerokości zwraca:
- `titleCell`: najmniejszą szerokość komórki tytułu;
- `titleText`: najmniejszą szerokość tekstu tytułu;
- dla każdego wiersza: liczbę linii tytułu (wysokość tekstu / 20 px), obecność `title` przy ucięciu i czy wszystkie flagi mieszczą się w komórce;
- `xSpread`: rozrzut pozycji x komórek numeru, projektu i daty między wszystkimi wierszami ramki, w px;
- `baselineSpread`: rozrzut dolnej krawędzi tekstu numeru, projektu, daty i pierwszej etykiety w każdym wierszu (największy), w px;
- `hScroll`: czy `scrollWidth` dokumentu ramki przekracza jego `clientWidth`;
- `minActionWidth`: najmniejszą szerokość przycisku akcji;
- `headers`: liczbę `columnheader` i liczbę `cell` w wierszu danych;
- `summary`: krótkie podsumowanie pass/fail dla progów z Fazy 2.

Elementy, których dziś brak (np. projekt i etykiety ukryte przy ≤ 900 px), raportuje jako `null`, a nie jako błąd skryptu.

#### 4. Zapis pomiaru wyjściowego

**File**: `context/changes/gitlab-table/measurements.md`

**Intent**: Wartości mają być w repo, nie tylko w czacie. Plik zawiera wynik `window.measure()` na dzisiejszym kodzie: datę, szerokości i liczby, bez danych z pracy.

**Contract**: Sekcja `## Przed (Faza 1)` z tabelą: szerokość, `titleCell`, `titleText`, `xSpread`, `baselineSpread`, `hScroll`, `minActionWidth`. Faza 2 dopisuje sekcję `## Po (Faza 2)`.

### Success Criteria:

#### Automated Verification:

- `npm run build` kończy się bez błędów, a `dist/` nie zawiera `kitchen-gitlab.html`
- `npm run lint` i `npm run format:check` przechodzą
- Skan wartości zakodowanych na sztywno nie znajduje literalnych kolorów (hex, `rgb()`, `hsl()`, `oklch()`) w `src/kitchen/GitlabKitchen.css` ani w `src/gitlab/GitlabView.css`

#### Manual Verification:

- Pod `npm run dev` strona `http://localhost:1420/kitchen-gitlab.html` pokazuje 5 ramek z trzema tabelami, a konsola nie ma błędów
- `window.measure()` przy dzisiejszym kodzie odtwarza obraz z `research.md`: komórka tytułu ok. 67 px przy 901 px, 0 px tekstu w wierszu z flagami; wynik zapisany w `measurements.md`
- Dane na stronie są wyłącznie zmyślone (`acme/*`, `gitlab.example.invalid`)

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 2: Wiersz dwuliniowy

### Overview

Przebudowa siatki tabeli w CSS widoku i drobne zmiany znaczników w `GitlabRow`/`GitlabTable`, bez progów szerokości.

### Changes Required:

#### 1. Siatka i obszary

**File**: `src/gitlab/GitlabView.css`

**Intent**: Jeden układ na każdej szerokości. Tytuł dostaje całą szerokość od numeru do etykiet, a linia 2 ma stałe, wyrównane tory.

**Contract**:
- `.gitlab-table` ustawia `--dn-table-cols: 56px 56px 96px 96px minmax(0, 1fr) 172px`.
- Obszary:
  - wiersz nagłówka (`.dn-table-head`): jeden wiersz obszarów;
  - wiersz danych (`.dn-table-body`): dwa wiersze obszarów, jak w Implementation Approach.
- Każda komórka dostaje `grid-area` przez swoją klasę: `gitlab-col-type`, `-nr`, `-title`, `-project`, `-labels`, `-when`, `-actions`.
- Wiersz danych:
  - `row-gap: var(--space-1)`, pionowy padding `var(--space-2)`;
  - typ wyrównany do pierwszej linii tytułu;
  - akcje wyśrodkowane w pionie na całej wysokości wiersza.
- Usunięte: oba bloki `@media` (900 i 600 px) oraz komentarze, które je opisują (`:51-52` uaktualniony, `:107-108` usunięty).
- Bez literałów kolorów. Nowe px to wyłącznie szerokości torów.

#### 2. Tytuł, flagi i typografia

**File**: `src/gitlab/GitlabView.css`, `src/gitlab/GitlabView.tsx`

**Intent**: Pełniejszy tytuł i podpowiedź z całym tekstem. Flagi zostają po prawej stronie tytułu (decyzja z planowania), więc nigdy nie są ucinane.

**Contract**:
- Tytuł:
  - komórka tytułu to flex z `align-items: flex-start`;
  - tekst tytułu (`flex: 1 1 auto; min-width: 0`) jest ograniczony do 2 linii na wewnętrznym `span` (klasa `gitlab-title-text`);
  - `button.link-button` z tytułem dostaje `title={item.title}`, a wariant bez przycisku `span` z tym samym `title`;
  - `aria-label` się nie zmienia (przycisk ma nazwę z treści).
- `.gitlab-hidden-at` i flagi zostają `flex: none` po prawej.
- Literały typografii:
  - `font-size`/`line-height` z `.gitlab-col-title` usunięte, a komórka dostaje klasę `item` (`tokens.css:169-173`);
  - `font-size: 11px` z `.gitlab-col-labels` usunięty, bo chipy mają własny rozmiar;
  - przycisk projektu dostaje klasę `meta`.

#### 3. Nagłówki ukryte wizualnie

**File**: `src/gitlab/GitlabView.tsx`

**Intent**: Wiersz nagłówka pokazuje Typ, Tytuł i Akcje, a czytnik ekranu nadal łączy każdą komórkę z jej nagłówkiem.

**Contract**:
- Komórki nagłówka Nr, Projekt, Etykiety i `whenHeader` dostają dodatkowo klasę `dn-sr-only`. Nie dostają `display: none`.
- Liczba `columnheader` (7) równa się liczbie `cell` w wierszu danych (7).
- Komórka typu w nagłówku i w wierszach dostaje klasę `gitlab-col-type`.
- Kolejność DOM się nie zmienia (tabulacja: tytuł, projekt, etykiety, akcje).

#### 4. Pomiar po zmianie

**File**: `context/changes/gitlab-table/measurements.md`

**Intent**: Dowód, że cel osiągnięty, obok pomiaru wyjściowego.

**Contract**: Sekcja `## Po (Faza 2)` z tą samą tabelą co w Fazie 1.

### Success Criteria:

#### Automated Verification:

- `npm run build`, `npm run lint` i `npm run format:check` przechodzą
- W `src/gitlab/GitlabView.css` nie ma już `@media`, a skan wartości zakodowanych na sztywno nie znajduje literalnych kolorów
- W `src/gitlab/GitlabView.css` nie ma `font-size` ani `line-height`

#### Manual Verification:

- `window.measure()` w `kitchen-gitlab.html` dla każdej z 5 szerokości:
  - `titleCell` ≥ 450 px przy 800 px i rośnie z szerokością;
  - żaden tytuł nie ma 0 px tekstu;
  - tytuł 3-liniowy ma 2 linie i `title`, krótki ma 1 linię;
  - wszystkie flagi mieszczą się w komórce;
  - `xSpread` ≤ 0,5 px, `baselineSpread` ≤ 1 px;
  - `hScroll` = false;
  - `minActionWidth` = 40 px;
  - `headers` = 7/7.
- Wynik zapisany w `measurements.md` (`## Po (Faza 2)`)
- Na oko w ramkach 800 i 1280 px: druga linia wygląda równo (numer, projekt, data i etykiety w jednej linii i w tych samych kolumnach między wierszami i między trzema tabelami)

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Phase 3: Stany, reguła i sprawdzenie w aplikacji

### Overview

Macierz stanów w kitchen sink, reguła dla kolejnych agentów i przegląd w prawdziwej aplikacji (WebView2).

### Changes Required:

#### 1. Macierz stanów w kitchen sink

**File**: `src/kitchen/GitlabKitchen.tsx`, `src/kitchen/GitlabKitchen.css`

**Intent**: Każdy stan wiersza widoczny naraz, zgodnie z 7-stanową macierzą `/10x-ui`.

**Contract**: Każda ramka zawiera:
- **default**: wszystkie wiersze z Fazy 1;
- **hover**: oglądany ręcznie, bez nowej sekcji;
- **focus-visible**: oglądany ręcznie przez Tab po tytule, projekcie, etykiecie i akcjach;
- **disabled**: wiersz z kluczem w `busy` (przyciski ukryj/OK wyłączone) oraz zaślepka `TodoPicks` z `buttonDisabled` w osobnej tabeli;
- **empty**: panel z `<p className="dn-empty">` jak w `GitlabView.tsx:611`.

Error i loading to stany widoku (`ErrorState`, `dn-loading`), a nie wiersza: w kitchen sink oznaczone jako N/A z tym powodem w podpisie strony.

#### 2. Reguła w AGENTS.md

**File**: `AGENTS.md`

**Intent**: Kolejny agent ma wiedzieć, gdzie jest bramka tabeli i że tabela nie ma progów szerokości.

**Contract**: W sekcji „Frontend Conventions”, w punkcie „UI:”, obok zdania o `kitchen-header.html`, jedno zdanie w tym duchu:
- `kitchen-gitlab.html` (`npm run dev`) to wizualna bramka tabel GitLaba;
- po każdej zmianie wiersza `window.measure()` musi pokazać w każdej ramce wyrównaną drugą linię (`xSpread` ≤ 0,5, `baselineSpread` ≤ 1), brak poziomego przewijania i przyciski 40 px;
- tabela ma jeden układ dwuliniowy bez `@media`.

Bez zmian poza tym punktem.

#### 3. Uzupełnienie `research.md`

**File**: `context/changes/gitlab-table/research.md`

**Intent**: Otwarte pytania 2–4 mają ślad rozstrzygnięcia.

**Contract**: W Open Questions punkty 2–4 przekreślone z dopiskiem: jeden układ bez progu, czyli brak wyboru `@container`/`@media`, oraz tor akcji 172 px (decyzje z planowania 2026-12-01).

### Success Criteria:

#### Automated Verification:

- `npm run build`, `npm run lint` i `npm run format:check` przechodzą
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` i `cargo test` w `src-tauri/` przechodzą (wymóg przed commitem z AGENTS.md; Rust bez zmian)

#### Manual Verification:

- W `kitchen-gitlab.html`:
  - hover tytułu i projektu pokazuje podkreślenie (`.link-button:hover`);
  - Tab pokazuje obrys fokusu (`--accent`) na tytule, projekcie, etykiecie i każdym przycisku akcji;
  - przyciski wiersza z `busy` wyglądają na wyłączone i nadal są czytelne;
  - panel pusty pokazuje komunikat.
- W `npm run tauri dev` (najpierw kopia bazy danych aplikacji), na realnej liście:
  - przy 800 px, ok. 905 px i 1280 px tytuły są czytelne w 2 liniach;
  - druga linia jest równa;
  - nie ma poziomego przewijania;
  - klik w tytuł zgłoszenia otwiera notatkę, a klik w projekt lub etykietę przełącza filtr widoku.
  - Zrzutów z prawdziwymi danymi nie zapisujemy w repo.
- Narrator (opcjonalnie): komórka projektu w wierszu ogłasza nagłówek „Projekt”

**Implementation Note**: After completing this phase and all automated verification passes, pause here for manual confirmation from the human that the manual testing was successful before proceeding to the next phase.

---

## Testing Strategy

### Unit Tests:

- Brak: zmiana jest czysto wizualna, a UI nie ma runnera testów (AGENTS.md, Testing). Reguły domenowe w Rust się nie zmieniają.

### Integration Tests:

- Bramka `kitchen-gitlab.html` z `window.measure()` zastępuje test zrzutów ekranu: liczby z Fazy 1 i 2 w `measurements.md`.

### Manual Testing Steps:

1. `npm run dev`, otwórz `http://localhost:1420/kitchen-gitlab.html`, w konsoli uruchom `window.measure()` i porównaj z progami z Fazy 2.
2. Tab po wierszu w ramce 800 px: kolejność tytuł → projekt → etykiety → akcje, fokus widoczny.
3. Wykonaj kopię bazy, potem `npm run tauri dev`. Zmieniaj szerokość okna od 800 do ok. 1300 px, zwłaszcza w okolicy 900/901 px, i sprawdź tytuły, drugą linię oraz brak poziomego paska.

## Performance Considerations

Brak: ta sama liczba elementów DOM, bez JS mierzącego w aplikacji. `-webkit-line-clamp` jest tani.

## Migration Notes

Nie dotyczy (bez danych i schematu). Wycofanie: revert commitów fazy.

## References

- Research: `context/changes/gitlab-table/research.md`
- Decyzje: `context/changes/gitlab-table/change.md` (Notes)
- Wzorzec kitchen sink: `kitchen-header.html`, `src/kitchen/HeaderKitchen.tsx:189-216`
- Wymagania wiersza: `context/foundation/prd.md:179-182`
- Lekcja pomiaru 900/901: `context/archive/2026-11-30-app-nav-layout/reviews/impl-review.md:36-53`

## Progress

> Convention: `- [ ]` pending, `- [x]` done. Append ` — <commit sha>` when a step lands. Do not rename step titles. See `references/progress-format.md`.

### Phase 1: Kitchen sink tabeli i pomiar wyjściowy

#### Automated

- [x] 1.1 `npm run build` kończy się bez błędów, a `dist/` nie zawiera `kitchen-gitlab.html` — b1c7535
- [x] 1.2 `npm run lint` i `npm run format:check` przechodzą — b1c7535
- [x] 1.3 Skan wartości zakodowanych na sztywno nie znajduje literalnych kolorów w `src/kitchen/GitlabKitchen.css` ani w `src/gitlab/GitlabView.css` — b1c7535

#### Manual

- [x] 1.4 Strona `kitchen-gitlab.html` pokazuje 5 ramek z trzema tabelami, konsola bez błędów — b1c7535
- [x] 1.5 `window.measure()` przy dzisiejszym kodzie odtwarza obraz z `research.md`; wynik zapisany w `measurements.md` — b1c7535
- [x] 1.6 Dane na stronie są wyłącznie zmyślone — b1c7535

### Phase 2: Wiersz dwuliniowy

#### Automated

- [x] 2.1 `npm run build`, `npm run lint` i `npm run format:check` przechodzą — 33e90f9
- [x] 2.2 W `src/gitlab/GitlabView.css` nie ma `@media`, skan nie znajduje literalnych kolorów — 33e90f9
- [x] 2.3 W `src/gitlab/GitlabView.css` nie ma `font-size` ani `line-height` — 33e90f9

#### Manual

- [x] 2.4 `window.measure()` spełnia progi Fazy 2 we wszystkich 5 szerokościach — 33e90f9
- [x] 2.5 Wynik zapisany w `measurements.md` (`## Po (Faza 2)`) — 33e90f9
- [x] 2.6 Druga linia wygląda równo w ramkach 800 i 1280 px — 33e90f9

### Phase 3: Stany, reguła i sprawdzenie w aplikacji

#### Automated

- [x] 3.1 `npm run build`, `npm run lint` i `npm run format:check` przechodzą — 3ce3448
- [x] 3.2 `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` i `cargo test` przechodzą — 3ce3448

#### Manual

- [x] 3.3 Kitchen sink: hover, focus-visible, disabled i empty wyglądają poprawnie — 3ce3448
- [x] 3.4 `npm run tauri dev` na realnej liście: tytuły, druga linia, brak poziomego przewijania, kliki tytułu/projektu/etykiety działają — 3ce3448
- [ ] 3.5 Narrator (opcjonalnie): komórka projektu ogłasza nagłówek „Projekt”
