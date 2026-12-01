# Tabela „Praca (GitLab)”: wiersz dwuliniowy — Plan Brief

> Full plan: `context/changes/gitlab-table/plan.md`
> Research: `context/changes/gitlab-table/research.md`

## What & Why

Tytuł zgłoszenia to najważniejsza treść wiersza, a tabela daje mu tylko resztę szerokości po 688 px stałych kolumn. Przy 901 px tytuł ma 67 px, a w wierszach z flagami 0 px. Przy 1280 px ucięte były 2 z 3 zmierzonych tytułów. Zmiana daje tytułowi szerokość i 2 linie na każdej szerokości okna.

## Starting Point

`GitlabTable` (`src/gitlab/GitlabView.tsx:278`) renderuje trzy tabele: przypisane, „Do review” i zamknięte. Ma 7 kolumn w jednej linii, a do 900 px chowa projekt i etykiety. Tytuł jest w jednej linii bez podpowiedzi, flagi zabierają mu miejsce, a 4 przyciski akcji ściskają się w torze 136 px.

## Desired End State

Od 800 px w górę każdy wiersz ma dwie linie:
- linia 1: tytuł do 2 linii (pełny tekst w podpowiedzi) z flagami po prawej i akcje;
- linia 2: numer, projekt, data i etykiety, w tych samych kolumnach w każdym wierszu i na jednej linii bazowej.

Strona nie przewija się w poziomie, a przyciski mają pełne 40 px. `kitchen-gitlab.html` mierzy to w 5 szerokościach.

## Key Decisions Made

| Decision | Choice | Why (1 sentence) | Source |
| --- | --- | --- | --- |
| Druga linia czy rozwijanie | Stały drugi wiersz (wariant A) | Bez nowych kontrolek, przystanków Tab i stanu rozwinięcia | Research (rozmowa) |
| Wyrównanie linii 2 | Stałe tory nr 56 / projekt 96 / data 96 px, wspólna linia bazowa | Każdy wiersz jest osobnym gridem, więc tory `auto` rozjechałyby się | Research |
| Tytuł | Do 2 linii na każdej szerokości, `title` z pełnym tekstem | Przy 1280 px tytuły też były ucinane | Research (decyzja) |
| Liczba układów | Jeden dwuliniowy wszędzie, bez `@media` | Tytuł ok. 474 px przy 800 i ok. 954 px przy 1280 (wyliczenie); znika przepaść 900/901 i pytanie `@container`/`@media` | Plan |
| Flagi i „ukryte <data>” | Na prawo od tytułu w linii 1 | Tytuły zaczynają się równo, a flagi nigdy nie są ucinane | Plan |
| Tor akcji | 172 px | 4 przyciski po 40 px nie mieszczą się w 136 px | Plan |
| Nagłówki Nr/Projekt/Etykiety/Zmiana | Ukryte wizualnie przez `.dn-sr-only`, nie `display:none` | 7 nagłówków na 7 komórek: czytnik zachowuje powiązanie | Research |
| `DataTable` i design system | Bez zmian; `grid-template-areas` w CSS widoku | Slot w `DataTable` miałby jednego użytkownika; bez synchronizacji DS | Research |
| Bramka | `kitchen-gitlab.html` z ramkami `iframe` 800/900/901/1000/1280 i `window.measure()` | Ramki odwzorowują szerokość okna; pomiar wyjściowy pokazuje dzisiejszy próg | Plan |

## Scope

**In scope:**

- `src/gitlab/GitlabView.css` i `GitlabView.tsx`: siatka, tytuł, nagłówki, typografia z `.item`/`.meta`, usunięcie bloków `@media` 900 i 600 px.
- `kitchen-gitlab.html`, `src/kitchen/gitlabMain.tsx`, `GitlabKitchen.tsx` i `.css`: dane zmyślone, macierz stanów, `window.measure()`.
- `measurements.md` w folderze zmiany (przed i po) oraz jedno zdanie reguły w AGENTS.md.

**Out of scope:**

- `DataTable`, `Flag`, `LabelChip`, `Button`, tokeny i artefakt design systemu.
- Wiersz rozwijany, szeroki układ nad progiem i `@container`.
- Tabele czasu pracy, pasek filtrów, Rust, IPC i dane.
- Testy zrzutów ekranu i nowe zależności.

## Architecture / Approach

Tory `typ 56 | nr 56 | projekt 96 | data 96 | etykiety 1fr | akcje 172`.
- Wiersz danych ma dwa wiersze obszarów: `type title title title title actions` / `type nr project when labels actions`.
- Wiersz nagłówka ma tylko pierwszy.

Każda komórka dostaje `grid-area` przez swoją klasę `gitlab-col-*`. Teksty linii 2 mają wysokość linii 16 px, więc linia bazowa i środkowanie dają ten sam wynik. Tytuł jest ucinany do 2 linii na wewnętrznym `span`, a przycisk niesie `title`.

## Phases at a Glance

| Phase | What it delivers | Key risk |
| --- | --- | --- |
| 1. Kitchen sink i pomiar wyjściowy | `kitchen-gitlab.html` z prawdziwą `GitlabTable`, `window.measure()`, `measurements.md` „Przed” | Zaślepka `TodoPicks` i kontekstów bez IPC |
| 2. Wiersz dwuliniowy | Nowa siatka, tytuł do 2 linii z `title`, nagłówki sr-only, akcje 172 px, bez `@media` | Linia bazowa przy chipach z `overflow: hidden`; rozstrzyga pomiar |
| 3. Stany, reguła, aplikacja | Macierz stanów, zdanie w AGENTS.md, przegląd w WebView2 | Różnice WebView2 względem przeglądarki dev |

**Prerequisites:** wolny port 1420 dla `npm run dev`; kopia bazy danych aplikacji przed `npm run tauri dev`.
**Estimated effort:** ok. 1–2 sesje w 3 fazach.

## Open Risks & Assumptions

- Szerokości tytułu ok. 474 px przy 800 i ok. 954 px przy 1280 to wyliczenie z narzutem ok. 42 px, a nie pomiar. Fazę 2 rozlicza `window.measure()`.
- Wiersz rośnie z 52 px do ok. 64 px (tytuł w 1 linii) lub ok. 84 px (2 linie), więc na ekranie mieści się mniej wierszy. Użytkownik zaakceptował to przy wyborze jednego układu.
- Pionowy pasek przewijania przy długiej liście odejmuje swoją szerokość od obszaru etykiet; nie mierzony.
- Bez testu z czytnikiem ekranu poza opcjonalnym sprawdzeniem w Narratorze.

## Success Criteria (Summary)

- W każdej szerokości od 800 do 1280 px tytuł zgłoszenia jest czytelny w 2 liniach, a flagi są widoczne w całości.
- Druga linia jest równa w każdym wierszu i w trzech tabelach (`xSpread` ≤ 0,5 px, `baselineSpread` ≤ 1 px), bez poziomego przewijania i ze ściśniętymi przyciskami naprawionymi.
- Kolejny agent znajduje bramkę tabeli w AGENTS.md.
