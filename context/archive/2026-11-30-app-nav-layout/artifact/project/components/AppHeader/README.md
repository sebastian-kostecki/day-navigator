# AppHeader

Stały nagłówek każdego ekranu — jeden pasek, który nigdy nie zawija się do drugiego wiersza: znak `DAY/NAV`, sześć numerowanych zakładek widoków i po prawej licznik czasu pracy, wskaźnik przerwy oraz przycisk ustawień.

- Props: `items` (zawsze sześć, w kolejności: Do zrobienia, GitLab, GitHub, Moje zadania, Czas pracy, Źródła), `onSelect(id)` i `children` — prawa strona paska. Komponent sam nie rysuje zegara, wskaźnika przerwy ani ustawień.
- Element `items`: `{ id, label, active, key }`. `key` („1”…„6”) pokazuje numer i ustawia `aria-keyshortcuts`; `id` trafia do `data-view`. Każda zakładka ma `aria-label` i `title` równe etykiecie. Dokładnie jedna zakładka `active` — podkreślenie `accent` i `aria-current="page"`.
- Skróty: cyfry 1–6 przełączają widok. Obsługuje je aplikacja (`App.tsx`), nie komponent: bez modyfikatora, bez powtórzeń przy przytrzymaniu, nie podczas pisania w polu, a fokus przechodzi na wybraną zakładkę (`[data-view]`).

## Jeden wiersz i kroki ściskania

`header.dn-header` jest kontenerem zapytań (`dn-header`), a w nim `.dn-header-bar` to jeden wiersz `nowrap` o wysokości `size-header`. Progi to szerokości nagłówka; okno ma co najmniej 800 px.

| Szerokość | Co widać |
|---|---|
| od 1200 px | znak, numer i etykieta każdej zakładki |
| 900–1199 px | aktywna zakładka z numerem i etykietą, pozostałe samą cyfrą (`code`), odstęp `space-4` |
| poniżej 900 px | jak wyżej, bez znaku, odstęp `space-3`, z `● REC` / `○ STOP` zostaje kropka (słowo dla czytników ekranu) |

W pasku musi się zmieścić każdy stan. Wszystko szersze trafia do `Popover`, a progi są jedynymi wartościami w px w CSS nagłówka (zapytania kontenera nie czytają zmiennych).

## Prawa strona paska

- Licznik zawsze widoczny; nie chowaj go na żadnym widoku. `● REC` w `danger` tylko gdy biegnie; zatrzymany: `○ STOP` i START w wariancie `primary`, biegnący: STOP `secondary`. Przyciski `size="lg"` z `dn-btn-mono`.
- Wskaźnik przerwy: `Button variant="quiet" size="sm"` z ikoną `clock` albo `pause` i krótkim tekstem w `code`: „45 min”, „<1 min”, sama ikona bez terminu, „do 14:30”, „pauza”, „przerwa”. Pełne zdanie („Przerwa za 45 min”, „Przerwy wstrzymane do 14:30”) jest nazwą przycisku (`aria-label`) i `title`. Otwiera okno wstrzymania przerw (`aria-haspopup="dialog"`); przy wyłączonym rytmie przerw znika.
- Ustawienia: przycisk-ikona `settings` z `aria-label="Ustawienia"`.
- Najechanie: przyciski `secondary` i `quiet` w pasku (także w dymkach) dostają obrys `ink-faint`, tło `surface-active` i tekst `ink-strong`; `primary` ma własny stan, wyłączone nie reagują.

## START/STOP i błędy

- START/STOP najpierw pyta („Rozpocząć pracę?” / „Zakończyć pracę?”) w `Popover` tonu `neutral` z `[TAK, START|STOP]` (START `primary`, STOP `secondary`) i `[Anuluj]`. START/STOP zostaje w pasku z `aria-expanded`; „Anuluj” dostaje fokus, a po zamknięciu fokus wraca na START/STOP.
- Pytanie zamyka: klik w START/STOP (dwuklik anuluje), Escape, klik obok albo 6 s. „TAK” ignoruje kliknięcia w pierwszych 400 ms. Pytanie, które przestało pasować do licznika (zmienił się gdzie indziej), znika na dobre i nie wraca.
- Nieudany START/STOP: `Popover` tonu `error` z `role="alert"` pod przyciskiem. Escape, klik obok albo otwarcie pytania chowa go do następnej zmiany błędu; pod otwartym pytaniem się nie pokazuje.
- Wczytywanie: „Czas pracy: wczytywanie…”.
- Błąd licznika: przycisk `quiet` „Czas pracy niedostępny” z ikoną `alert-triangle` w kolorach `danger` i przycisk-ikona `refresh` „Spróbuj ponownie”. Kliknięcie pierwszego otwiera `Popover` tonu `error` z pełną treścią, dopiskiem „(ostatnio OK 08:52)” i przyciskiem „Spróbuj ponownie”. Licznik nie znika.
