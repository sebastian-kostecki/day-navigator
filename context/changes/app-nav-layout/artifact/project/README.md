Konsola to ciemny, gęsty interfejs Day Navigatora — osobistej aplikacji Windows, która pokazuje, co dziś zrobić i ile brakuje do normy czasu pracy. Jeden użytkownik, programista: ekran ma dawać odpowiedź na pierwszy rzut oka, bez dekoracji.

## Zasady treści

- Cały interfejs po polsku. Zdania krótkie, w drugiej osobie bez zaimka: „Zaloguj się w terminalu”, „Wybierz z listy obok”.
- Nazwy widoków zawsze te same: „Do zrobienia”, „Praca (GitLab)”, „Projekty (GitHub)”, „Moje zadania”, „Czas pracy”, „Stan źródeł”. W zakładkach skróty: GitLab, GitHub, Źródła.
- Czas zapisuj jako `G:MM` w `mono` (`7:35`, `+2:30`, `−1:10` ze znakiem minus U+2212). W zdaniach słownie: „2 h 30 min”.
- Daty krótko: `23.11`, `wczoraj 22:10`, `4 min temu`.
- Flagi i pigułki stanu WERSALIKAMI w `chip`: `NOWE`, `ZMIENIONE`, `DRAFT`, `W DO ZROBIENIA`, `Z PIĄTKU`, `NIEDOSTĘPNY`, `BŁĄD`. Wersaliki ustawia CSS (`text-transform: uppercase`), więc tekst możesz zapisać „Nowe”.
- Bez emoji. Glify stanu to znaki tekstowe: `●` OK, `○` niedostępny, `▲` błąd.
- Brak VPN to stan normalny, nie awaria: „GitLab niedostępny — brak VPN”, nigdy „Błąd połączenia”.
- Puste dane mówią to wprost: „Brak otwartych zgłoszeń przypisanych do Ciebie.” Nigdy pusty panel w miejscu błędu.

## Kolor

- Ziemia `bg`, nagłówek `bg-chrome`, panele `surface` z obrysem `line`. Zaznaczony wiersz `surface-raised` plus wewnętrzna kreska 2px w `accent` po lewej.
- Tekst `ink`; etykiety i meta `ink-faint`; drugi plan `ink-muted`. `ink-faint` nigdy na `surface-active`.
- `accent` (bursztyn) oznacza tylko trzy rzeczy: aktywną zakładkę (podkreślenie 2px), jedną główną akcję na widok, pozycję już dodaną do „Do zrobienia” (wypełniony przycisk +). Na wypełnieniu `accent` tekst `on-accent`.
- Dobrze = `info` (niebieski): źródło OK, odchylenie dodatnie, dzień wolny, flaga NOWE. Pod normą = `warn` (pomarańcz) ze znakiem `−`. Nie używaj zieleni ani pary zielony/czerwony.
- `danger` tylko dla prawdziwych błędów (wylogowane CLI, uszkodzona baza) i dla `● REC`. Blok błędu: `danger-bg`, obrys `danger-line`, nagłówek `danger-ink`.
- Źródła pozycji: chip `GL` w `src-gitlab`, `GH` w `src-github`, `MY` w `src-own`; typ `MR` w `kind-mr`, `ISS` w `src-gitlab`.
- Jeden motyw: ciemny. Jasnego nie ma.

## Typografia

- Dwie rodziny: `sans` (IBM Plex Sans) dla treści, `mono` (JetBrains Mono) dla wszystkiego, co jest liczbą, numerem, godziną, kodem lub stanem. Obie dołączone lokalnie jako woff2 (licencja OFL), bez sieci: IBM Plex Sans 400/500/600, JetBrains Mono 400/500/700 — lista w tokenach (`type.fonts`).
- Cyfry zawsze tabelaryczne (`font-variant-numeric: tabular-nums`).
- Skala: `view-title` raz na widok, `panel-title` w nagłówkach paneli, `item` dla tytułów pozycji, `body` bazowo, `meta` podpisy, `label-caps` etykiety kafli i kolumn. Liczby: `clock`, `stat`, `code`, `chip`, `brand`.

## Układ i gęstość

- Strona: maks. 1360px, padding `space-5`, odstęp paneli `space-5`. Panele w rzędzie `flex-wrap`, główny `flex: 3 1 440px`, boczne węższe; na wąskim oknie spadają pod spód.
- Panel: nagłówek `space-3`/`space-4`, kreska `line`, wiersze `size-row` (52px) z dzielnikiem `line-subtle`. Tabele gęste: `size-row-dense`. Szeroka tabela w pudełku z przewijaniem poziomym.
- Pasek wskaźników (`StatStrip`): kafle rozdzielone 1px szczeliną w kolorze `line`, bez cieni.
- Promienie małe: `radius-sm` chipy, `radius-md` kontrolki, `radius-lg` panele. Bez cieni, bez gradientów. Jedyny wzór to ukośne paski dnia wolnego w wierszach `DataTable`.
- Cele kliknięcia: nawigacja i START/STOP `size-touch`, przyciski-ikony `size-control` z `aria-label`.

## Flagi

- Wiersz może mieć kilka flag. W tabeli GitLaba stoją obok tytułu zawsze w tej kolejności: `NOWE`, `ZMIENIONE`, `DRAFT`, `W DO ZROBIENIA`.
- W `ItemRow` („Do zrobienia”) pierwsza flaga idzie do `flag`, pozostałe do `meta`, w kolejności: przeniesione (`Z PIĄTKU`), `ZMIENIONE`, `DZIŚ`, „zamknięte w źródle”.
- Ton `info` (niebieski) znaczy „zamknięte w źródle”. `new` też jest niebieski; `change` ma kolor `flag`.
- `Chip` to znacznik priorytetu (tony `warn`, `soft`, `faint`); sygnałem zmiany pozostaje `Flag`.

## Nawigacja i licznik

- Sześć numerowanych widoków: 1 Do zrobienia, 2 GitLab, 3 GitHub, 4 Moje zadania, 5 Czas pracy, 6 Źródła. Numer stoi przed etykietą i jest ustawiony jako `aria-keyshortcuts`.
- Klawisze 1–6 przełączają widok: bez modyfikatora, bez powtarzania przy przytrzymaniu, nie podczas pisania w polu. Fokus przechodzi na wybraną zakładkę.
- Nagłówek to jeden pasek, który nigdy nie zawija się do drugiego wiersza (okno od 800 px). Węższy pasek traci tekst w trzech krokach zamiast rosnąć: od 1200 px znak i pełne etykiety; 900–1199 px nieaktywne zakładki pokazują samą cyfrę; poniżej 900 px dodatkowo znika znak, a z `● REC` / `○ STOP` zostaje kropka. Szczegóły w karcie `AppHeader`.
- Po prawej stoją kolejno: licznik czasu pracy (zawsze widoczny), krótki wskaźnik przerwy i przycisk „Ustawienia” — wszystkie w slocie `AppHeader` (`children`).
- To, co nie mieści się w pasku (pytanie START/STOP, treść błędu), trafia do `Popover` pod paskiem. `Popover` to jedyny niemodalny dymek; modalny jest tylko `Dialog`.
- START/STOP najpierw pyta: „Rozpocząć pracę?” / „Zakończyć pracę?” z przyciskami [TAK, START | TAK, STOP] [Anuluj] w `Popover`. START/STOP zostaje w pasku, „Anuluj” dostaje fokus, a po zamknięciu fokus wraca na START/STOP. Pytanie zamyka klik w START/STOP (dwuklik anuluje), Escape, klik obok albo 6 s; „TAK” ignoruje kliknięcia przez pierwsze 400 ms.
- Wczytywanie: „Czas pracy: wczytywanie…”. Błąd licznika: przycisk „Czas pracy niedostępny” w kolorach `danger` i przycisk-ikona „Spróbuj ponownie”; pełna treść w `Popover` tonu `error`. Nieudany START/STOP otwiera `Popover` tonu `error` pod przyciskiem.

## Zasobnik

- Menu zasobnika: na górze pozycja `START` albo `STOP` (ten sam licznik co w nagłówku), separator, potem „Otwórz”, „Sprawdź teraz”, „Zakończ”. Przed pierwszym odczytem pozycja jest wyłączona i brzmi „Czas pracy: wczytywanie…”; gdy odczyt się nie uda — „Czas pracy niedostępny”, nigdy „0:00”.
- START/STOP z zasobnika działa od razu, bez pytania: wybór pozycji menu to już świadoma akcja. Otwarte pytanie w nagłówku znika, a dziennik zdarzeń zapisuje START/STOP jak z nagłówka.
- Podpowiedź ma dwie linie: stan źródeł, potem „Czas pracy dziś: 3:42”, z dopiskiem „ (trwa)”, gdy licznik biegnie. Limit Windows to 127 znaków; skraca się pierwsza linia, linia czasu pracy zostaje cała.
- Nieudany START/STOP z zasobnika pokazuje powiadomienie Windows ze stałym tekstem, bez wartości.
- Udany STOP z zasobnika pokazuje jedno powiadomienie „Nawigator dnia — koniec pracy” z treścią „Dziś: 7:45. Odchylenie miesiąca: −0:15.” — bez tytułów pozycji. Okno się nie otwiera.
- Autostart z Windows (klucz `autostart` w `settings.json`) uruchamia aplikację schowaną w zasobniku; w „Stanie źródeł” ma własny wiersz „Autostart”.

## Komunikaty

- `SourceState` / `ErrorState` zastępują całą listę źródła. `Notice` to baner w widoku, w tonach `calm` (niedostępny, nigdy czerwony), `info`, `warn`, `error`.
- Warianty `Notice`: `compact` (pod polem, w wierszu, w nagłówku) i `inset` (wewnątrz treści `Panel`).
- `lastOk` / ostatni sukces to gotowe zdanie, np. „ostatnio OK 08:52” — komponent nic nie dopisuje.

## Stany źródła

Każdy widok źródła ma cztery stany i pokazuje czas ostatniego udanego odświeżenia:
1. **dane** — lista;
2. **pusto** — `SourceState kind="empty"`, jedno zdanie;
3. **niedostępny** (tylko GitLab bez VPN) — `SourceState kind="calm"`, `role="status"`: szary `○`, bez alarmu, „Sprawdź teraz”;
4. **błąd** — `ErrorState` (`SourceState kind="error"`), `role="alert"`, `▲` w `danger`, jak to naprawić (np. `gh auth login`), „Spróbuj ponownie”.

## Dzień wolny

- Jedyny wzór to ukośne paski na wierszach `DataTable` (`hatched`): `--hatch-bg` na tokenie `hatch-stripe`.
- Święto państwowe w dzień roboczy wygląda jak dzień wolny (`hatched`), z nazwą święta w wierszu i bez przełącznika dnia wolnego. Święto w sobotę dostaje dopisek „· należy się inny dzień wolny”; ten dzień użytkownik oznacza sam.
- Pół dnia wolnego nie ma pasków: wiersz zostaje zwykły, a pod datą stoi dopisek „pół dnia wolnego”; norma dnia i kreska normy na `HoursBar` są o połowę mniejsze. Stan dnia ustawia `Segmented` o trzech pozycjach: w tabeli dni „nie / ½ / tak”, w „Wybranym dniu” „roboczy / pół dnia wolnego / wolny”. Weekend i święto nie mają przełącznika.
- `current` oznacza wiersz „teraz” (tło `surface-raised` i kreska 2px `accent` z lewej). Oba atrybuty łączą się.

## Fokus i interakcja

- Fokus: obrys 2px `accent`, odsunięty 2px — widoczny na każdej powierzchni.
- Najechanie na link: `accent-hover`. Wciśnięty segment: `surface-active` + `ink-strong` + `aria-pressed`.
- Odhaczona pozycja: tytuł `ink-done` z przekreśleniem, zostaje w miejscu.
- Bez animacji poza zmianą koloru.

## Ikony

Kreskowe SVG 24×24, obrys 2px, zaokrąglone końce, `currentColor`, rozmiar 14px w przyciskach — komponent `Icon`: `plus`, `close`, `refresh`, `edit`, `eye`, `eye-off`, `external`, `chevron-left`, `chevron-right`, `wifi-off`, `alert-triangle`, `check-circle`, `repo`, `clock`, `pause`, `folder`, `settings`. Aliasy: `hide` = `eye-off`, `show` = `eye`, `alert` = `alert-triangle`.

Ikona aplikacji: igła kompasu skierowana na północny wschód w pierścieniu dnia — pierścień i czubek igły `accent`, ogon `ink-faint`, tło przezroczyste. Plik `app-icon.svg` w grupie zasobów „Ikony aplikacji”. Ikona w zasobniku ma cztery stany: `tray-ok.svg` (bursztyn, wszystko OK), `tray-running.svg` (jak OK plus bursztynowa kropka w prawym dolnym rogu: licznik czasu pracy biegnie), `tray-error.svg` (`danger` z kropką-plakietką w prawym górnym rogu) i `tray-idle.svg` (szarości; start lub sprawdzanie nie działa). Ważność: błąd, nieaktywny, licznik biegnie, OK. Napis `DAY/NAV` w `brand`, kolor `accent`, zostaje w nagłówku.

## Komponenty

Przestrzeń nazw `DayNav` (21): `AppHeader`, `Button`, `Chip`, `ChipListField`, `DataTable` (+ `DataTableRow`, `DataTableCell`), `Dialog`, `ErrorState`, `Field`, `Flag`, `HoursBar`, `Icon`, `ItemRow`, `Notice`, `Panel`, `Popover`, `Segmented`, `SourceChip`, `SourceState`, `StatStrip`, `StatusPill`, `Tabs`. Ekrany składaj z nich; układ i treść to zwykły markup na tokenach. `plural`, pomocniki czasu `format*` i `useNow` to pomocniki aplikacji — nie ma ich w paczce.

## Wzorce widoków

- Karta `RemindersPanel`: „Przypomnienia” w widoku „Czas pracy” — `Panel` z listą definicji, pigułką WŁ./WYŁ. i stopką „Ustawienia”.
- Karta `SourceCard`: karty w „Stanie źródeł”, np. „Dane aplikacji” z faktami i przyciskiem „Otwórz folder kopii”.
- Licznik z pytaniem START/STOP pokazuje karta `AppHeader`.
- „Podsumowanie dnia”: `Panel` między nagłówkiem a widokiem, otwierany tylko po STOP w nagłówku. Fakty „Dziś” i „Odchylenie miesiąca” w regionie `role="status"`, potem listy „Zrobione dziś” i „Przechodzi na jutro” z jawnym zdaniem, gdy są puste, i przycisk „Zamknij”. Nic nie wymusza decyzji; panel znika po „Zamknij” albo po kolejnym START.
- „Bieżący tydzień” w „Czas pracy”: `Panel` między „Wybranym dniem” a „Dniami miesiąca”, `StatStrip` z kaflami Tydzień, Odchylenie, Zostało i `DataTable` z siedmioma wierszami (Dzień, Na tle normy, Suma, Norma, ±) od poniedziałku do niedzieli, także przez granicę miesiąca. Dziś jako `current`, dni wolne i święta `hatched` jak w tabeli miesiąca.
- „Kopiuj miesiąc” w „Czas pracy”: `Button` `variant="quiet"` `size="sm"` przy raporcie miesiąca, w trakcie „Kopiuję…”; po kopii kompaktowy `Notice` tonu `info` „Skopiowano.”, przy błędzie kompaktowy `Notice` tonu `error`. Wyłączony, gdy raport się wczytuje albo jest w błędzie.
- „Ustawienia”: przycisk-ikona `settings` w nagłówku otwiera `Dialog` (jedyny wzorzec okna modalnego, tło `scrim`) z `Tabs` siedmiu sekcji; każda sekcja ma własne „Zapisz”, listy edytuje `ChipListField`. Zamknięcie z niezapisanymi zmianami pyta o potwierdzenie.
