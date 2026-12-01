<!-- IMPL-REVIEW-REPORT -->
# Implementation Review: Mailbox rules ("Poczta")

- **Plan**: context/changes/email-management/plan.md
- **Scope**: Full plan (`git diff develop...HEAD`, HEAD b0bf813)
- **Reviewed phases**: 1, 2, 3, 4
- **Date**: 2026-12-01
- **Verdict**: REJECTED
- **Findings**: 1 critical, 4 warnings, 5 observations

## Verdicts

| Dimension | Verdict |
|-----------|---------|
| Plan Adherence | WARNING |
| Scope Discipline | PASS |
| Safety & Quality | FAIL |
| Architecture | PASS |
| Pattern Consistency | WARNING |
| Success Criteria | PASS |

Success criteria: every Automated command re-run on HEAD, all pass (`cargo test` 1287/1287, `cargo audit`, clippy, fmt, lint, format:check, build). All 12 Manual rows are pending; none is ticked.

A trial merge with `develop` (which now holds gitlab-table) has no conflicts.

## Findings

### F1 — Biblioteka IMAP potrafi zamknąć całą aplikację

- **Severity**: ❌ CRITICAL
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/mail/imap.rs:492 (`select_inbox`), :500 (`fetch_all`)
- **Detail**: `session.select` trafia do `imap::parse::parse_mailbox`, które ma `unreachable!()` na każdej nieotagowanej odpowiedzi `* NO …` / `* BAD …` (imap 3.0.0-alpha.15, `parse.rs`). RFC 3501 dopuszcza takie ostrzeżenie (np. `* NO [ALERT]` o limicie skrzynki). Release ma `panic = "abort"`, więc aplikacja znika przy każdym START i „Uruchom teraz”. Podobnie `imap-proto` panikuje na `INTERNALDATE NIL` (niezgodne ze standardem).
- **Fix**: Wysyłać `SELECT "INBOX"` przez `run_command_and_read_response`, samemu odczytać EXISTS i pominąć nieotagowane NO/BAD; test na skryptowanym strumieniu z `* NO [ALERT] x`.
  - Strength: usuwa realistyczną ścieżkę do panic bez forka biblioteki.
  - Tradeoff: własne kilka linii parsowania odpowiedzi SELECT.
  - Confidence: HIGH — `unreachable!()` potwierdzone w źródle biblioteki.
  - Blind spot: `INTERNALDATE NIL` zostaje nieobsłużone; inne ścieżki panic w parserze niesprawdzone wyczerpująco.
- **Decision**: FIXED

### F2 — Nieosiągalny serwer to czerwony błąd bez ponowienia

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Pattern Consistency
- **Location**: src-tauri/src/health/probe.rs:140
- **Detail**: `Unreachable` daje `SourceState::Error` (czerwona ikona, toast), podczas gdy GitLab i GitHub mają spokojny stan „unavailable”. Przebieg rusza tylko po START lub na żądanie, więc START tuż po wybudzeniu bez sieci oznacza czerwone „Poczta” do następnego START. Plan mówił „kind błędu” i nie rozstrzygał tego.
- **Fix**: Mapować `Unreachable` na `SourceState::Unavailable`. Opóźnione ponowienie przebiegu byłoby rozszerzeniem poza plan („no periodic runs”).
  - Strength: zgodne z zachowaniem pozostałych źródeł.
  - Tradeoff: stale zły host nie zaalarmuje toastem.
  - Confidence: MED — to decyzja produktowa.
  - Blind spot: błędne certyfikaty (`Tls`) powinny zostać błędem; timeouty TLS niesprawdzone.
- **Decision**: FIXED — Unreachable → Unavailable

### F3 — Przerwana operacja: złe liczniki, duplikaty, fałszywe „przeczytane”

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/mail/imap.rs:257, src-tauri/src/mail/engine.rs (`Group::settle`)
- **Detail**: Do 500 UID na komendę przy limicie 30 s. Po timeoucie serwer może dokończyć przeniesienie, a wynik grupy to 0 (także dla wcześniejszych udanych paczek). Bez `MOVE`: przerwanie po `UID COPY` zostawia oryginały, następny przebieg kopiuje je ponownie. `\Seen` jest ustawiane przed przeniesieniem, więc nieudane przeniesienie zostawia w INBOX wiadomości oznaczone jako przeczytane.
- **Fix**: Mniejsze paczki, liczenie udanych paczek, pobieranie `FLAGS` i pomijanie wiadomości już oznaczonych `\Deleted`.
  - Strength: ogranicza wszystkie trzy skutki bez zmiany architektury.
  - Tradeoff: więcej komend; `\Seen` przed przeniesieniem nadal zostaje (zgodnie z planem).
  - Confidence: MED — zachowanie wolnych serwerów niezweryfikowane.
  - Blind spot: brak testu na prawdziwym serwerze.
- **Decision**: FIXED — chunks of 100, partial counts, messages flagged Deleted are skipped; Seen before the move stays as planned

### F4 — Reguła usuwania z samych gwiazdek czyści cały INBOX

- **Severity**: ⚠️ WARNING
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/settings/mail.rs:346
- **Detail**: `*`, `*@*`, `?*` są przyjmowane; przy pustym „starsze niż” każdy START przenosi cały INBOX do Kosza i oznacza jako przeczytany, bez podglądu. Serwery potrafią same czyścić Kosz. Plan dopuszcza `*`/`?` i nie przewidział tego ograniczenia (luka planu).
- **Fix A ⭐ Recommended**: Odrzucać w regułach usuwania wzór bez żadnego znaku poza `*`, `?`, `@`, `.`.
  - Strength: prosta reguła w walidatorze, testowalna.
  - Tradeoff: nie da się celowo skasować „wszystkiego starszego niż N dni”.
  - Confidence: MED — zależy od Twoich reguł w Helper App.
  - Blind spot: `*@*.pl` nadal przejdzie.
- **Fix B**: Odrzucać taki wzór tylko, gdy „starsze niż” jest puste.
  - Strength: zostawia retencję wiekową całej skrzynki.
  - Tradeoff: `*` z 1 dniem nadal czyści prawie wszystko.
  - Confidence: MED.
  - Blind spot: None significant.
- **Decision**: FIXED via Fix A

### F5 — Błąd ustawień kasuje czas ostatniego udanego przebiegu

- **Severity**: ⚠️ WARNING
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: src-tauri/src/mail/engine.rs:165
- **Detail**: `finish(Err)` zastępuje status wartością domyślną, więc widok nie ma czego pokazać jako „ostatnie udane odświeżenie”, czego wymaga AGENTS.md dla stanu błędu.
- **Fix**: Przy błędzie zachować `mailboxes` i `block_fingerprint`, ustawić tylko `running` i `error`; test.
- **Decision**: FIXED

### F6 — Hasło z porzuconego szkicu zostaje w Menedżerze poświadczeń

- **Severity**: 🔭 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/mail/commands.rs:59
- **Detail**: `set_mail_password` zapisuje od razu pod kluczem szkicu; sprzątanie następuje dopiero przy kolejnym zapisie bloku `mail`.
- **Fix**: Przycinać także przy starcie wątku, tylko gdy plik ustawień istnieje i blok jest poprawny (brak pliku wygląda jak „brak skrzynek” i skasowałby wszystko); dopisać to w AGENTS.md.
- **Decision**: FIXED — start-up prune only when the file holds a valid mail block

### F7 — Rodzaj zdarzenia `mail_run` łamie konwencję camelCase

- **Severity**: 🔭 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Pattern Consistency
- **Location**: src-tauri/src/store/schema.rs:379
- **Detail**: Pozostałe rodzaje w tym CHECK to camelCase. Nazwa pochodzi wprost z planu. Migracja v18 nie jest wydana, więc teraz zmiana jest tania.
- **Fix**: Zmienić na `mailRun` w v18 (tylko jeśli żadna baza nie ma jeszcze v18).
- **Decision**: FIXED — renamed to mailRun

### F8 — Cały INBOX naraz i brak limitu czasu na skrzynkę

- **Severity**: 🔭 OBSERVATION
- **Impact**: 🔎 MEDIUM — real tradeoff; pause to reason through it
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/mail/imap.rs:96, :500
- **Detail**: `UID FETCH 1:*` buforuje całość (przy 100 tys.+ wiadomości dziesiątki MB); limit 30 s dotyczy pojedynczego odczytu, a DNS nie ma limitu, więc powolny serwer może zająć jedyny wątek i zablokować „Uruchom teraz”. Plan akceptował jeden FETCH na skrzynkę.
- **Fix**: Zostawić do czasu realnego problemu; ewentualnie okna UID i łączny limit na skrzynkę.
- **Decision**: SKIPPED

### F9 — Host z portem i hasło spoza ASCII dają mylące błędy

- **Severity**: 🔭 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Safety & Quality
- **Location**: src-tauri/src/settings/mail.rs:368, src-tauri/src/mail/imap.rs:445
- **Detail**: `host:993` przechodzi walidację i kończy się `Unreachable`. Hasło z polskimi znakami idzie surowo w LOGIN; serwer może odpowiedzieć `BAD`, co pokaże się jako błąd protokołu zamiast błędu logowania.
- **Fix**: Odrzucać `:` w hoście; `BAD` na LOGIN mapować na `Auth`.
- **Decision**: FIXED

### F10 — Drobne braki w dokumentach i design systemie

- **Severity**: 🔭 OBSERVATION
- **Impact**: 🏃 LOW — quick decision; fix is obvious and narrowly scoped
- **Dimension**: Plan Adherence
- **Location**: context/foundation/prd.md:197, AGENTS.md, design system
- **Detail**: `RowList` nieopublikowany w design systemie (pozycja planu). PRD mówi o hostach „wpisanych w ustawieniach”, a „Pobierz foldery” łączy się z hostem ze szkicu. AGENTS.md wymienia wspólny `FakeSession`, który istnieje tylko wewnątrz testów `imap.rs`.
- **Fix**: Poprawić oba zdania i opublikować `RowList`.
- **Decision**: FIXED — texts corrected; RowList published to the design system (version 26)

## Checked and sound

Parsowanie nadawcy (nazwa wyświetlana nigdy nie staje się adresem), planowanie i granica wieku, obsługa UID, fallback bez `MOVE` (`UID EXPUNGE` tylko skopiowanych), wysyłanie wyłącznie nazw folderów z listy serwera, weryfikacja TLS, FFI Menedżera poświadczeń, brak haseł i danych roboczych w błędach i logach, zapis ustawień bez zmiany znaczenia reguł, hook START, migracja v18.

Not raised as findings: copies of the password made by the `imap` crate and the `CredReadW` blob are not zeroed; the `save → prune` test calls the two steps directly rather than through `apply_saved`.
