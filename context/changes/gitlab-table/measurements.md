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
