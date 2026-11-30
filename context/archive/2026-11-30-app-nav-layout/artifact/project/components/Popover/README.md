# Popover

Niemodalny dymek pod swoim zaczepem — drugi wzorzec nakładki obok modalnego `Dialog`. W aplikacji niesie pytanie START/STOP i błędy licznika w nagłówku.

- Zaczep i dymek stoją w jednym elemencie z `position: relative`; dymek siada `space-2h` pod nim, ma najwyżej 360 px, obrys 1px, `radius-lg` i padding `space-3`. Bez cieni.
- `tone`: `neutral` (domyślny: `surface-raised`, obrys `line-strong`) i `error` (`danger-bg`, obrys `danger-line`, tekst `danger-soft`).
- `role`: `group` (domyślny) albo `alert`, gdy błąd ma zostać ogłoszony. Nazwę daje `aria-labelledby` albo `aria-label`; `id` służy do `aria-controls` na zaczepie.
- `align`: `end` (domyślnie, równa do prawej krawędzi) albo `start`.
- Escape i naciśnięcie poza dymkiem i zaczepem wołają `onClose`; dymek sam się nie zamyka, dopóki `open` nie będzie `false`. Escape już obsłużony (`defaultPrevented`) albo wciśnięty w otwartym `<dialog>`, w którym dymek nie stoi, jest pomijany. Klik w zaczep (`anchorRef`) obsługuje wywołujący.
- Fokusem zarządza wywołujący: dymek go nie przenosi i nie zatrzymuje.
- Zamknięty nie renderuje niczego.
- Gdy trzeba zablokować resztę okna, użyj `Dialog`; stały komunikat w widoku to `Notice`.
