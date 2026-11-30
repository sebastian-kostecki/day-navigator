---
date: 2026-11-30T14:04:16+01:00
researcher: Claude (Opus 5.5) dla Sebastian Kostecki
git_commit: 8cfeea93458b5b79291ebea86716209fb6fe3b30
branch: develop
repository: day-navigator
topic: "Nagłówek aplikacji bez zawijania na każdej szerokości: pomiar slotów, panel boczny vs jeden pasek, sync DS"
tags: [research, ui, AppHeader, WorkTimerHeader, BreakIndicator, design-system, 10x-ui]
status: complete
last_updated: 2026-11-30
last_updated_by: Claude (Opus 5.5)
last_updated_note: "Użytkownik wybrał wariant B (jeden pasek) po makiecie; Open Questions 1 i 2 rozstrzygnięte, dopisane pytania dla planu B."
---

# Research: nagłówek aplikacji bez zawijania (app-nav-layout)

**Date**: 2026-11-30T14:04:16+01:00
**Researcher**: Claude (Opus 5.5)
**Git Commit**: 8cfeea93458b5b79291ebea86716209fb6fe3b30
**Branch**: develop
**Repository**: day-navigator

## Research Question

Audyt nagłówka (AppHeader + WorkTimerHeader + BreakIndicator + przycisk ustawień): zmierzyć szerokość każdego slotu przy 800/1024/1280/1600 px we wszystkich stanach licznika (wczytywanie, błąd, zatrzymany, biegnie, pytanie, błąd akcji) i wskaźnika przerw (off, czeka, wstrzymany, przerwa); porównać pionowy panel boczny z jednym paskiem bez zawijania; zapisać zarzuty `/10x-ui`, rozbieżności DS AppHeader (README + preview) i `AGENTS.md:33`.

## Summary

- **Dziś nagłówek mieści się w jednym rzędzie przy 1600 px w większości stanów, przy domyślnych 1280 px w mniej niż połowie, a przy 800 px w żadnym.** W 168 zmierzonych kombinacjach (4 szerokości × 7 stanów licznika × 6 stanów przerw) jeden rząd (wysokość 65 px) wychodzi: przy 1600 px w 34/42, przy 1280 px w 16/42, przy 1024 px w 1/42 (tylko „wczytywanie” bez przerw), przy 800 px w 0/42. Dla zatrzymanego/biegnącego licznika granica jednego rzędu to ok. 1056 px bez wskaźnika przerw i ok. 1292 px z „Przerwy wstrzymane do HH:MM”.
- **Przy 800 px nawet sam znak + nawigacja (694 px z paddingiem i odstępem) zostawia ok. 106 px na prawy slot**, a najwęższy realny licznik ma 274 px. Wariant „jeden pasek” przy 800 px wymaga więc jednoczesnego zwinięcia zakładek do numerów lub ikon **i** skrócenia prawego slotu; stany błędu (Notice 648–711 px w naturalnej szerokości) nie zmieszczą się w żadnym pasku 800 px bez przeniesienia ich treści gdzie indziej.
- **Panel boczny, który mieści też licznik, wskaźnik przerw i ustawienia (wszystko pionowo), jest jedynym sprawdzonym układem, w którym żaden stan nie tworzy drugiego poziomego rzędu z konstrukcji.** Koszt: treść traci ~200–220 px (przy 800 px zostaje ~580 px, wnętrze `.container` ~540 px); `GitlabView` (szeroka siatka 688 px stałych kolumn, przełączana `@media` od szerokości okna) i dni w `WorkTimeView` (396 px stałych) trzeba przestawić na `@container`. Wariant „nawigacja w panelu, licznik w górnym pasku” nadal zawija przy 800 px w stanach pytania i błędu.
- **PRD wymaga licznika „zawsze widocznego u góry okna”** (`context/foundation/prd.md:106`, FR-013 `prd.md:153`); panel boczny musi trzymać licznik na górze (pod znakiem), nie na dole panelu. Zawijanie przy 800 px było **zaakceptowaną decyzją** Konsoli (`context/archive/2026-11-23-konsola-design-system/plan.md:470`); ta zmiana ją odwraca.
- **DS jest nieaktualny wobec kodu:** README i preview karty AppHeader nie znają wskaźnika przerw ani przycisku ustawień, a README opisuje zawijanie jako kontrakt. `AGENTS.md:33` mówi o „fixed header”.
- **Decyzja (2026-11-30): wariant B, jeden pasek** — wybór użytkownika po makiecie; pytania dla planu B w Open Questions.

## Charges

Zarzuty `/10x-ui` (każdy: plik:linia + wpływ na użytkownika). Status mapowania na fazy ustali `/10x-plan`.

1. **Przypadkowa architektura — nagłówek jako jeden zawijany rząd, do którego każda funkcja dokłada slot.**
   `src/components/AppHeader/AppHeader.css:6` (`flex-wrap: wrap` na `.dn-header`), `AppHeader.css:25-27` (`.dn-nav` z `flex-wrap: wrap` i `flex: 1 1 480px`), `src/worktime/WorkTimerHeader.css:3` (`.dn-timer` też `flex-wrap`), `src/App.tsx:84-86` (licznik, `BreakIndicator`, przycisk ustawień jako dzieci slotu); wskaźnik przerw doszedł w focus-bloker (`context/archive/2026-11-30-focus-bloker/plan.md:394`), przycisk ustawień w settings-button.
   *Wpływ:* przy domyślnym oknie 1280 px zakładki/licznik spadają do drugiego rzędu w 26 z 42 stanów (np. pytanie „Zakończyć pracę?”, każdy błąd licznika, „Przerwy wstrzymane do HH:MM”), nagłówek rośnie z 65 do 91–139 px i treść widoku podskakuje w chwili kliknięcia START/STOP albo zmiany stanu przerw.
2. **Przypadkowa architektura / rozjazd DS — kontrakt opisuje zawijanie i nie zna dwóch slotów.**
   DS `project/components/AppHeader/README.md` (ostatni punkt: „Nagłówek zawija się na wąskim oknie: zakładki schodzą pod znak, licznik zostaje w całości”), DS `project/components/AppHeader/preview.html` (cztery stany licznika, bez `BreakIndicator` i przycisku ustawień), `AGENTS.md:33` („renders a fixed header (the work-time counter, always visible)”).
   *Wpływ:* następny agent czyta w DS, że zawijanie jest zamierzone, i odtworzy błąd; podgląd nie pokazuje najszerszych stanów, więc regresji szerokości nie widać w DS.
3. **Brakujące tokeny — literały typografii i odstępów w plikach nagłówka.**
   `src/components/AppHeader/AppHeader.css:16-19` (`.dn-brand`: mono 700 13px 0.04em = styl tekstu `.brand` z `src/styles/tokens.css:229-235`, ale komponent nie używa klasy `brand` — znak zdefiniowany dwa razy), `AppHeader.css:27` (`480px`), `AppHeader.css:55` (`11px`), `src/worktime/WorkTimerHeader.css:5` (odstęp `14px` spoza skali `--space-*`, `tokens.css:102-111`), `WorkTimerHeader.css:26-27` i `:45-46`, `src/breaks/BreakIndicator.css:8-9` (mono `12px/16px` = styl tekstu `.code`, `tokens.css:217-221`).
   *Wpływ:* zmiana skali typografii lub odstępów w tokenach nie obejmuje nagłówka; ten sam znak `DAY/NAV` może się rozjechać między nagłówkiem a innymi miejscami używającymi `.brand`.
   Skan wartości: 0 literałów koloru, 13 literałów `px` w 6 plikach nagłówka (bez `1px` obramowań: 11).
4. **Brakujący współdzielony komponent — ręcznie zbudowany przycisk wskaźnika przerw.**
   `src/breaks/BreakIndicator.css:1-17` (`.dn-break-indicator`: własne obramowanie `--line`, padding 4/8, radius, hover) użyty w `src/breaks/BreakIndicator.tsx:47-54`, obok `Button` (`src/components/Button/Button.tsx`, warianty `primary|secondary|quiet|dashed`, rozmiary `sm` 36 / `md` 40 / `lg` 44 px).
   *Wpływ:* trzy różne wysokości kontrolek w jednym pasku (~26 px wskaźnik, 36 px ustawienia, 44 px START/STOP) i różne zachowanie hover. Najbliższy odpowiednik to `variant="quiet"` + `className="dn-btn-mono"`, ale zmienia rozmiar (36 px, 13px bold) — do decyzji w planie: nowy rozmiar `Button` (np. `xs`) albo zostawienie z uzasadnieniem (deferred).

## Detailed Findings

### Pomiar slotów (harness)

Metoda: statyczny harness `context/changes/app-nav-layout/measure/header-widths.html` ładuje prawdziwy CSS aplikacji (`tokens.css`, `layout.css`, CSS `AppHeader`, `Button`, `Notice`, `Icon`, `WorkTimerHeader`, `BreakIndicator`) z lokalnymi fontami Plex/JetBrains Mono i odtwarza markup komponentów ręcznie (bez Reacta). Przycisk ustawień mierzony jako `.dn-btn-icon` = 40 px (`src/components/Button/Button.css:30-35`). Szerokości naturalne (max-content) przy 1600 px:

| Slot | Stan | px |
| --- | --- | --- |
| padding `.dn-header` | — | 20 + 20 |
| odstęp `.dn-header` | — | 24 (×liczba slotów−1) |
| znak `DAY/NAV` | — | 58 |
| nawigacja (6 zakładek) | — | 572 (114, 76, 80, 115, 101, 76 + 5×2) |
| licznik | wczytywanie | 154 |
| licznik | zatrzymany | 280 |
| licznik | biegnie | 274 |
| licznik | pytanie „Zakończyć pracę?” | 500 |
| licznik | błąd akcji (Notice obok STOP) | 648 |
| licznik | błąd licznika (Notice z „Spróbuj ponownie”) | 711 |
| wskaźnik przerw | off | 0 (nie renderuje się, `BreakIndicator.tsx:43`) |
| wskaźnik przerw | „Przerwa za 45 min” | 140 |
| wskaźnik przerw | „Długa przerwa za 120 min” | 191 |
| wskaźnik przerw | „Przerwy wstrzymane do 14:30” | 212 |
| wskaźnik przerw | „Przerwy wstrzymane” | 148 |
| wskaźnik przerw | „Przerwa trwa” | 104 |
| ustawienia | — | 40 |

Teksty błędów w harnessie to najdłuższe realne komunikaty z kodu: `storeErrorMessage` „Busy” (`src/components/storeError.ts`) i `timerActionErrorMessage` dla STOP (`src/worktime/api.ts:183`). Notice błędu ma `max-width: 100%` (`WorkTimerHeader.css:14-17`) i zawija tekst wewnątrz, więc w praktyce rośnie w pionie zamiast przekraczać okno.

Wysokość nagłówka (65 = jeden rząd; więcej = zawinięty) — liczba stanów jednorzędowych na 42 (7 stanów licznika × 6 stanów przerw):

| Szerokość okna | Jeden rząd | Które kombinacje mieszczą się w jednym rzędzie |
| --- | --- | --- |
| 1600 | 34/42 | wszystko poza: błąd licznika z dowolnym z 5 widocznych wskaźników przerw (5) oraz błąd akcji z „Długa przerwa…”, „wstrzymane do…”, „wstrzymane” (3) |
| 1280 | 16/42 | wczytywanie (6/6); zatrzymany i biegnie z off/czeka/długa/wstrzymane bez godziny/trwa (5 + 5; bez „wstrzymane do 14:30”); 0 dla pytania, błędu licznika i błędu akcji |
| 1024 | 1/42 | tylko wczytywanie + off |
| 800 | 0/42 | — (wysokość 101–151 px; przy „wczytywaniu” nawigacja sama łamie się na 2 rzędy) |

Policzone progi jednego rzędu (suma szerokości naturalnych + padding 40 + odstępy 24):
- zatrzymany/biegnie, przerwy off: 40 + 58 + 572 + 274…280 + 40 + 3×24 = **1056–1062 px**
- biegnie + „Przerwa za N min”: 1220 px; + „Przerwy wstrzymane do HH:MM”: **1292 px** (stąd zawijanie przy 1280)
- pytanie + off: 1282 px; pytanie + „wstrzymane do”: 1518 px
- błąd licznika + off: 1493 px (bez zawijania tekstu Notice)

### Wariant B — jeden pasek bez zawijania

- Budżet przy 800 px: znak (58) + pełna nawigacja (572) + padding (40) + odstęp (24) = 694 px → na prawy slot zostaje 106 px. Najwęższy realny licznik ma 274 px, więc pełne etykiety przy 800 px są wykluczone.
- Zakładki jako same numery: ok. 30 px każda (klawisz 11px mono + padding `--space-3` ×2), 6 × 30 + 5 × 2 ≈ 190 px (szacunek, nie mierzone). Nawet wtedy „biegnie + wstrzymane do HH:MM + ustawienia” = 40 + 58 + 190 + 274 + 212 + 40 + 4 × 24 = **910 px > 800**. Trzeba by też: skrócić wskaźnik przerw (np. ikona + `14:30`), ukryć znak albo zmniejszyć odstępy.
- Pytanie START/STOP (500 px) i oba błędy (648–711 px) nie mieszczą się w pasku 800 px obok nawigacji w żadnej z rozważanych kompresji; trzeba je przenieść (np. błąd jako ikona + skrót z pełną treścią w Notice pod paskiem lub w dialogu, pytanie jako popover) — co jest drugim rzędem pod inną nazwą albo zmianą zachowania opisanego w DS.
- Zalety: treść widoków bez zmian (wnętrze 760 px przy 800 px, `src/styles/layout.css:3-11`), brak zmian w `@media` widoków.
- Numery-zamiast-etykiet obniżają czytelność (6 cyfr bez nazw); ikony widoków nie istnieją — `src/components/Icon/Icon.tsx` ma `clock`, `repo`, `folder`, `settings`, `check-circle`, `edit` itd., brak ikon GitLab/GitHub/listy/źródeł (dodanie = ścieżka SVG w `PATHS`, bez assetów; CSP nie dopuszcza nowych obrazów).

### Wariant A1 — panel boczny ze wszystkimi elementami

- Kolumna od góry: znak, licznik (REC + zegar w jednym wierszu ≈ 40 + 14 + 125 ≈ 180 px; START/STOP pod spodem na pełną szerokość), wskaźnik przerw, nawigacja pionowa (najszersza zakładka 115 px), na dole ustawienia. Szerokość ~200–220 px wystarcza dla wiersza zegara (szacunek z pomiarów slotów, nie zmierzony prototyp).
- Pytanie START/STOP: pytanie w jednym wierszu, `[TAK, STOP] [Anuluj]` w drugim (88 + ~80 + 8 ≈ 176 px) — pionowy przyrost, nie poziomy rząd. Błędy (Notice) zawijają tekst w pionie w obrębie panelu.
- Licznik zostaje „u góry okna” (górna część panelu) — zgodne z literą `prd.md:106/153` przy takiej interpretacji; do potwierdzenia przez użytkownika.
- Koszt dla treści (raport z przeglądu widoków):
  - `src/gitlab/GitlabView.css:55` `--dn-table-cols: 56 72 1fr 120 200 104 136` (688 px stałych) przełączane `@media (max-width: 900px)` / `600px` od **szerokości okna** (`GitlabView.css:109`, `:120`) — z panelem 220 px przy oknie 900–1100 px tabela dostaje < 700 px przy szerokiej siatce. Wymaga `@container`.
  - `src/github/GithubView.css:13` `@media (max-width: 900px)` — ten sam problem, ale tylko ukrywa etykiety.
  - `src/worktime/WorkTime.css:30` `.wt-days` 396 px stałych + 1fr (HoursBar) — przy wnętrzu 540 px ciasno; brak reguł responsywnych.
  - `TodoView` (`@container` w `src/todo/TodoView.css:20`), `OwnTasks` (`.dn-columns` flex-wrap), `Health` (`auto-fit minmax(300px)`) — przechodzą do jednej kolumny bez zmian.
- Zależności od paska górnego są małe: `--size-header` użyte tylko w `AppHeader.css:10`; `position: sticky` tylko na `.dn-header` (`AppHeader.css:2-4`; komentarz w `src/components/MultiSelect/MultiSelect.css:32`); brak `scroll-margin`/`100dvh`; dialogi są natywnym `<dialog>` w top layer. `body` nie ma układu (`index.html` = `#root`), więc potrzebny jest nowy szkielet (np. grid `auto 1fr`) w `App.tsx`; `DaySummaryPanel` (`src/App.tsx:88`) trafia do kolumny treści.
- `App.tsx:62-66` szuka `.dn-nav [data-view=…]` przy skrótach 1–6 — klasa i atrybut muszą zostać.

### Wariant A2 — nawigacja w panelu, licznik w górnym pasku (pełna szerokość)

- Pasek: znak + licznik + wskaźnik + ustawienia. Przy 800 px: biegnie + „wstrzymane do” = 40 + 58 + 274 + 212 + 40 + 3 × 24 = 696 px — mieści się; ale pytanie + „Długa przerwa…” = 901 px, pytanie + „wstrzymane do” = 922 px, błąd licznika = 897 px, błąd akcji ≥ 834 px (bez wskaźnika przerw) — **zawija** w tych stanach. Wymaga tych samych kompresji prawego slotu co wariant B, przy kosztach treści jak w A1.

### Design system (artefakt `RAuK11sMerfzyBMr2gkiYY`)

- Odczytana wersja `1795862090-7262`; `project/design-system.json` `lastChange` 2026-11-28 (M-4 fala 3, Flag/ItemRow) — po focus-bloker (2026-11-30) nie było synchronizacji.
- `project/components/AppHeader/README.md`: opisuje sześć zakładek, slot licznika, skróty 1–6, pytanie START/STOP i zawijanie na wąskim oknie; nie wspomina `BreakIndicator` ani przycisku ustawień.
- `project/components/AppHeader/preview.html` (`@dsCard group="Nawigacja" height=460`): cztery nagłówki (żywy, pytanie, zatrzymany, błąd) — bez wskaźnika przerw i ustawień, bez szerokości wąskiego okna.
- Pliki DS, których dotknie zmiana AppHeader wg procedury F-05: `components/AppHeader/README.md`, `preview.html`, sekcja AppHeader w `components/bundle.js` i `bundle.css`, `components/index.d.ts` (jeśli zmienią się propsy), korzeń `README.md` (zasada nawigacji), na koniec indeks `design-system.json` (`lastChange`). Procedura: `context/archive/2026-11-24-design-system-artifact-sync/plan.md:92-94` (kopia robocza + sha256), `:354-363` (publikacja, indeks ostatni).

## Code References

- `src/components/AppHeader/AppHeader.tsx:12-39` — znak, `nav.dn-nav` z przyciskami `[data-view]`, slot `children`
- `src/components/AppHeader/AppHeader.css:1-58` — sticky pasek, `flex-wrap`, `flex: 1 1 480px`, aktywna zakładka `inset 0 -2px` accent
- `src/App.tsx:20-30` — sześć widoków; `:50-70` skróty 1–9 (`/^[1-9]$/`, tylko 1–6 mają widok); `:75-87` montaż nagłówka
- `src/worktime/WorkTimerHeader.tsx:52-121` — stany licznika: wczytywanie, błąd (Notice z akcją), zatrzymany/biegnie, pytanie, błąd akcji
- `src/worktime/WorkTimerHeader.css:1-54` — `.dn-timer` z `margin-left: auto`, `flex-wrap`, `max-width: 360px` dla błędu akcji
- `src/breaks/BreakIndicator.tsx:13-31` — teksty wskaźnika; `:40-43` brak renderu przy `off`/nie wczytanym
- `src/breaks/BreakIndicator.css:1-17` — ręczny przycisk
- `src/styles/tokens.css:102-125` — skala odstępów i rozmiarów (`--size-header: 64px`); `:196-235` style tekstu (`.clock`, `.code`, `.brand`)
- `src/styles/layout.css:3-11` — `.container` (max 1360, padding 20)
- `src/gitlab/GitlabView.css:55`, `:109`, `:120`; `src/github/GithubView.css:13`; `src/worktime/WorkTime.css:30` — siatki i `@media` zależne od szerokości okna
- `src-tauri/tauri.conf.json:15-17` — okno 1280 × 800, `minWidth: 800`
- `context/changes/app-nav-layout/measure/header-widths.html` — harness pomiarowy (otwierać przez serwer HTTP z katalogu repo; `window.measure()` zwraca tabelę)

## Architecture Insights

- Wzorzec projektu to „zawijaj/układaj w kolumnie przy 800 px” (`.dn-columns`, `.todo-bottom`, nagłówek Konsoli). Zasada „nic nie spada do drugiego rzędu” byłaby nową zasadą tylko dla nawigacji.
- Responsywność widoków jest mieszana: `@container` w `TodoView`, `@media` od okna w GitLab/GitHub. Każdy wariant, który odbiera szerokość treści (A1/A2), wymaga przejścia tych dwóch widoków na `@container`; wariant B tego nie wymaga.
- Prawy slot rośnie skokowo z akcjami użytkownika (pytanie +226 px, błąd akcji +374 px). W układzie poziomym każda decyzja „bez zawijania” musi uwzględnić najszerszy stan, nie stan spoczynkowy.

## Historical Context (from prior changes)

- `context/archive/2026-11-23-konsola-design-system/plan.md:142` — nagłówek „zawijany do 800px” (supported: zamierzone).
- `…/konsola-design-system/plan.md:470` — kryterium 2.4: przy 1280 px jeden rząd, przy 800 px licznik schodzi do drugiego rzędu (supported jako decyzja; dziś przy 1280 px jeden rząd tylko w 16 z 42 stanów, bo doszły skróty, pytanie, wskaźnik przerw i ustawienia).
- `context/foundation/roadmap.md:255` — F-04: ręczna kontrola układu przy 1280 i 800 px (supported).
- `context/foundation/prd.md:106`, `:153` — licznik „zawsze widoczny u góry okna” (supported; obowiązuje każdy wariant).
- `context/archive/2026-11-24-design-system-artifact-sync/plan.md:92-94`, `:354-363` — procedura sync DS (supported; jedyna pełna synchronizacja).
- `context/archive/2026-11-28-settings-button/plan.md:550-556` — sync DS tylko „dopisania” (Dialog, ChipListField, ikona), bez karty AppHeader (supported wg raportu; nie czytane w całości).
- `context/archive/2026-11-30-focus-bloker/plan.md:394-400` — `BreakIndicator` w nagłówku; brak kroku DS w planie (wg raportu z grepa folderu).
- Panel boczny nie był wcześniej rozważany: przeszukano `context/` pod „sidebar”, „panel boczny”, „boczn”, „pionow”, „vertical” — trafienia dotyczą tylko układów wewnątrz widoków.

## Related Research

- Makieta wariantów A1 i B przy 1280 i 800 px (prywatne płótno, stany licznika i przerw w Tweaks): https://claude.ai/artifact/6ApPeDduM9sJuKe3e1XbQP

- `context/archive/2026-11-23-konsola-design-system/` — źródło obecnego nagłówka i tokenów.
- `context/archive/2026-11-24-design-system-artifact-sync/` — wzorzec synchronizacji artefaktu DS.
- `context/archive/2026-11-26-dashboard-fix-v1/mockup.html` — kopia `AppHeader.css` w makiecie (nieaktualna).

## Open Questions

1. ~~Wariant~~ — **rozstrzygnięte 2026-11-30: B, jeden pasek** (wybór użytkownika po makiecie https://claude.ai/artifact/6ApPeDduM9sJuKe3e1XbQP). Treść widoków bez zmian; A1/A2 odrzucone.
2. ~~„U góry okna” dla panelu bocznego~~ — nie dotyczy (wariant B trzyma licznik w górnym pasku).
3. ~~Zwijanie panelu A1~~ — nie dotyczy.

Pytania dla planu wariantu B (z makiety):
- Progi kompresji: pełne etykiety od ~1160 px (szacunek z sumy slotów), niżej tylko aktywna zakładka z nazwą, reszta numerami; znak `DAY/NAV` znika przy ~800 px. `@container` na pasku czy `@media` od okna — pasek ma szerokość okna, więc oba działają; do decyzji.
- Zakładki-numery mają ~32 px szerokości (wysokość 44 px) i nazwę tylko w `aria-label`/`title` — do akceptacji przez użytkownika.
- Wskaźnik przerw zawsze krótki (ikona pauzy/zegara + `14:30` / `N min`, pełny tekst w `aria-label`) — zmienia teksty z `BreakIndicator.tsx:13-31` w widoku, nie w logice.
- Pytanie START/STOP i błędy licznika (`WorkTimerHeader.tsx:56-69`, `:85-119`) jako dymek pod paskiem — nowy wzorzec: w repo jest tylko modalny `Dialog` (`src/components/Dialog/`); dymek nie jest modalem. Do decyzji: nowy współdzielony komponent (np. `Popover` na natywnym atrybucie `popover`, sprawdzić CSP i `freezePrototype`) czy pozycjonowany element w slocie. Zmienia zachowanie opisane w DS README („Licznik z pytaniem START/STOP”).
- Zapas przy 800 px ~45 px (szacunek, odstęp paska 16 px) — plan powinien zmierzyć go harnessem `measure/header-widths.html` po implementacji dla wszystkich 42 stanów.
4. `BreakIndicator`: nowy rozmiar `Button` (`xs`) czy zostawić jako deferred.
5. Stan „wczytywanie” mierzony z tekstem „Czas pracy: wczytywanie…”; czy plan ma zarezerwować szerokość licznika, by uniknąć skoku po wczytaniu (stan loading w macierzy 7 stanów).
