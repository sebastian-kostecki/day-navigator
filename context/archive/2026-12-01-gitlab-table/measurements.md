# Pomiary tabeli „Praca (GitLab)” (`window.measure()`)

Źródło: `kitchen-gitlab.html` pod `npm run dev`, panel przeglądarki (nie WebView2), zmyślone dane. Wartości w px. `titleCell` i `titleText` to minimum po wszystkich wierszach, `minActionWidth` to najwęższy przycisk akcji.

## Przed (Faza 1)

Data: 2026-12-01, układ z commita `41934f7`.

| Szerokość | titleCell | titleText | xSpread | baselineSpread | hScroll | minActionWidth | headers (nagłówki/komórki) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 800 | 310 | 0 | 0 (bez projektu) | 0 | false | 31 | 5/5 |
| 900 | 410 | 29,4 | 0 (bez projektu) | 0 | false | 31 | 5/5 |
| 901 | 67 | 0 | 0 | 40 | false | 31 | 7/7 |
| 1000 | 166 | 0 | 0 | 40 | false | 31 | 7/7 |
| 1280 | 446 | 65,4 | 0 | 40 | false | 31 | 7/7 |

- `titleText` pochodzi z wiersza ze wszystkimi flagami (`!104`): przy 800, 901 i 1000 px flagi wypychają tytuł do zera.
- Do 900 px projekt i etykiety są ukryte (`display: none`), więc `xSpread` obejmuje tylko numer i datę, a `baselineSpread` tylko te dwa teksty.
- `baselineSpread` 40 px bierze się z wiersza z wieloma etykietami: chipy zawijają się w kilka linii, a pozostałe komórki są wyśrodkowane w pionie.

## Po (Faza 2)

Data: 2026-12-01, układ dwuliniowy.

| Szerokość | titleCell | titleText | xSpread | baselineSpread | hScroll | minActionWidth | headers (nagłówki/komórki) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 800 | 474 | 60,6 | 0 | 1 | false | 40 | 7/7 |
| 900 | 574 | 109 | 0 | 1 | false | 40 | 7/7 |
| 901 | 575 | 109 | 0 | 1 | false | 40 | 7/7 |
| 1000 | 674 | 109 | 0 | 1 | false | 40 | 7/7 |
| 1280 | 954 | 109 | 0 | 1 | false | 40 | 7/7 |

- `summary.pass` = true we wszystkich 5 szerokościach.
- Tytuł 3-liniowy (`#102`) ma 2 linie i `title`, krótki (`#101`) ma 1 linię, żaden tytuł nie ma 0 px, flagi mieszczą się w komórce.
- `titleText` 60,6 przy 800 px to wiersz `!104` z pięcioma flagami naraz: flagi zostawiają tytułowi wąską kolumnę („Nowy formularz…”, pełny tekst w podpowiedzi). `titleText` 109 to krótki tytuł, czyli cały tekst.
- `baselineSpread` 1 px jest na granicy progu (różne kroje: mono w numerze i dacie, sans w projekcie i chipach).
