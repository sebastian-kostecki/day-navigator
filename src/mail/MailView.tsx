import { useEffect, useRef, useState } from "react";
import {
  Button,
  Dialog,
  ErrorState,
  Notice,
  Panel,
  RELATIVE_TICK_MS,
  formatClock,
  useNow,
} from "../components";
import { mailErrorMessage, runMailNow } from "./api";
import { draftErrors, mailboxKey, newMailbox, type DraftMailbox } from "./draft";
import { MailboxPanel, type MailboxRun } from "./MailboxPanel";
import { useMailForm } from "./mailFormContext";
import type { MailRunError, MailStatus } from "./types";
import { isDirty, useMailStatus, usePasswordStatus, type MailForm } from "./useMail";
import "./MailView.css";

const RUN_ERRORS: Record<MailRunError, string> = {
  SettingsInvalid:
    "Blok „mail” w settings.json jest nieprawidłowy, więc żadna skrzynka nie została sprawdzona.",
  ThreadDown: "Wątek poczty nie działa. Uruchom aplikację ponownie.",
};

/** What the runs say about the mailbox `uid` of the draft. */
function runOf(form: MailForm, uid: number, status: MailStatus | null): MailboxRun {
  if (status === null) return { kind: "unknown" };
  const saved = form.base.find((m) => m.uid === uid);
  if (!saved) return { kind: "unsaved" };
  if (!saved.enabled) return { kind: "disabled" };
  const result = status.mailboxes.find((m) => m.key === mailboxKey(saved));
  // After a run error there may be no results at all: the view's error says why.
  if (!result) return { kind: status.error ? "unknown" : "notRun" };
  const unchanged = status.blockFingerprint === form.fingerprints["mail"];
  return { kind: "ran", status: result, ranOn: unchanged ? saved : null };
}

function Mailboxes({ form }: { form: MailForm }) {
  const { edit, save, reload, cancelReplace } = useMailForm();
  const runs = useMailStatus();
  const passwords = usePasswordStatus(form.draft, form.fingerprints["mail"] ?? "");
  const now = useNow(RELATIVE_TICK_MS);
  const [starting, setStarting] = useState(false);
  const [startError, setStartError] = useState<string | null>(null);
  const addRef = useRef<HTMLButtonElement>(null);

  const { draft, invalidBlocks, failure, pending, saved, confirmReplace } = form;
  const dirty = isDirty(form);
  const errors = draftErrors(form.fieldErrors, form.sent, draft);
  const status = runs.load.state === "loaded" ? runs.load.status : null;
  const running = status?.running ?? false;
  const lastRunAt = Math.max(0, ...(status?.mailboxes.map((m) => m.lastRunAt) ?? []));

  async function runNow() {
    setStarting(true);
    setStartError(null);
    try {
      await runMailNow();
    } catch (e) {
      setStartError(mailErrorMessage(e));
    } finally {
      setStarting(false);
    }
  }

  const replace = (next: DraftMailbox) =>
    edit((all) => all.map((m) => (m.uid === next.uid ? next : m)));

  const addButton = (
    <Button
      ref={addRef}
      variant="dashed"
      icon="plus"
      disabled={pending}
      onClick={() => edit((all) => [...all, newMailbox()])}
    >
      Dodaj skrzynkę
    </Button>
  );

  return (
    <>
      <div className="dn-view-head">
        <h1>Poczta</h1>
        {dirty && <span className="dn-view-head-summary">niezapisane zmiany</span>}
        <span className="dn-spacer" />
        <span className="dn-view-head-note" role="status">
          {running ? "trwa sprawdzanie…" : ""}
        </span>
        <Button icon="refresh" disabled={running || starting} onClick={() => void runNow()}>
          Uruchom teraz
        </Button>
        <Button variant="primary" disabled={pending} onClick={() => void save(false)}>
          {pending ? "Zapisywanie…" : "Zapisz"}
        </Button>
      </div>

      {dirty && (
        <Notice tone="info" compact role={null}>
          „Uruchom teraz” i przebiegi po STARCIE używają zapisanej konfiguracji, bez niezapisanych
          zmian.
        </Notice>
      )}
      {form.file === "missing" && (
        <Notice tone="info" compact>
          Brak pliku settings.json — zostanie utworzony przy zapisie.
        </Notice>
      )}
      {invalidBlocks.length > 0 && (
        <Notice
          tone="warn"
          compact
          action="Wczytaj ponownie"
          actionDisabled={pending}
          onAction={() => void reload()}
        >
          Nieprawidłowy blok w settings.json: {invalidBlocks.join(", ")}. Widok nie pokazuje jego
          zawartości.
        </Notice>
      )}
      {failure && (
        <Notice
          tone={failure.reload ? "warn" : "error"}
          role="alert"
          compact
          action={failure.reload ? "Wczytaj ponownie" : undefined}
          actionDisabled={pending}
          onAction={() => void reload()}
        >
          {failure.message}
        </Notice>
      )}
      {errors.general.map((message, i) => (
        <Notice key={i} tone="error" compact role={null}>
          {message}
        </Notice>
      ))}
      {/* Always mounted, so the live region announces "Zapisano." when it appears. */}
      <div role="status" className="dn-mail-saved">
        {saved && (
          <Notice tone="info" compact role={null}>
            Zapisano.
          </Notice>
        )}
      </div>
      {startError && (
        <Notice tone="error" compact>
          {startError}
        </Notice>
      )}
      {runs.load.state === "loading" && <p className="dn-loading">Ładowanie wyników…</p>}
      {runs.load.state === "error" && (
        <ErrorState
          title="Nie udało się odczytać wyników przebiegów"
          message={runs.load.message}
          onRetry={runs.retry}
        />
      )}
      {status?.error && (
        <ErrorState
          title="Przebieg poczty się nie odbył"
          message={RUN_ERRORS[status.error]}
          lastSuccess={lastRunAt > 0 ? `ostatni przebieg ${formatClock(lastRunAt)}` : undefined}
        />
      )}

      {draft.length === 0 ? (
        <Panel>
          <p className="dn-empty">
            {invalidBlocks.length > 0
              ? "Nie można pokazać skrzynek z nieprawidłowego bloku."
              : "Nie masz jeszcze żadnej skrzynki."}
          </p>
        </Panel>
      ) : (
        draft.map((mailbox, i) => (
          <MailboxPanel
            key={mailbox.uid}
            mailbox={mailbox}
            position={i}
            onChange={replace}
            onRemove={() => {
              edit((all) => all.filter((m) => m.uid !== mailbox.uid));
              addRef.current?.focus();
            }}
            errors={errors}
            disabled={pending}
            passwords={passwords}
            onPasswordChanged={passwords.refresh}
            run={runOf(form, mailbox.uid, status)}
            now={now}
          />
        ))
      )}
      <div>{addButton}</div>

      {confirmReplace && (
        <Dialog
          open
          onClose={cancelReplace}
          title="Zastąpić nieprawidłowy blok?"
          footer={
            // "Wróć" comes first, so it takes the focus.
            <>
              <Button onClick={cancelReplace}>Wróć</Button>
              <Button onClick={() => void save(true)}>Zastąp</Button>
            </>
          }
        >
          <p className="body">
            Obecna zawartość w pliku przepadnie: {invalidBlocks.join(", ")}. Zapisane zostaną
            skrzynki z tego widoku (liczba: {draft.length}), a hasła skrzynek spoza tej listy
            zostaną usunięte.
          </p>
        </Dialog>
      )}
    </>
  );
}

export default function MailView() {
  const { data, load, retry } = useMailForm();

  // Fresh from the file on every visit; unsaved changes stay.
  useEffect(() => {
    void load();
  }, [load]);

  return (
    <main className="container">
      {data.state === "data" ? (
        <Mailboxes form={data} />
      ) : (
        <>
          <h1>Poczta</h1>
          {data.state === "loading" ? (
            <p className="dn-loading">Ładowanie…</p>
          ) : (
            <ErrorState
              title="Nie udało się wczytać ustawień poczty"
              message={data.message}
              lastSuccess={
                data.lastOkAt === null ? undefined : `ostatnio OK ${formatClock(data.lastOkAt)}`
              }
              onRetry={retry}
            />
          )}
        </>
      )}
    </main>
  );
}
