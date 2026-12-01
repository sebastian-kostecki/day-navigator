import { useId, useState, type FormEvent } from "react";
import { Button, Field, Notice, Panel, RowList, formatAgo, type FieldProps } from "../components";
import {
  clearMailPassword,
  listMailFolders,
  mailErrorMessage,
  mailKindMessage,
  setMailPassword,
} from "./api";
import {
  mailboxKey,
  newDeleteRule,
  newMoveRule,
  type DraftErrors,
  type DraftMailbox,
  type RuleList,
} from "./draft";
import type { MailFolder, MailRuleError, MailboxStatus } from "./types";
import type { PasswordStatuses } from "./useMail";

/** What the runs say about this mailbox. */
export type MailboxRun =
  /** No result can be shown; the view says why. */
  | { kind: "unknown" }
  | { kind: "unsaved" }
  | { kind: "disabled" }
  | { kind: "notRun" }
  | {
      kind: "ran";
      status: MailboxStatus;
      /** The saved mailbox the pass ran on; `null` when the rules changed since. */
      ranOn: DraftMailbox | null;
    };

type Props = {
  mailbox: DraftMailbox;
  position: number;
  onChange: (mailbox: DraftMailbox) => void;
  onRemove: () => void;
  errors: DraftErrors;
  disabled: boolean;
  passwords: PasswordStatuses;
  onPasswordChanged: () => void;
  run: MailboxRun;
  now: number;
};

const LIST_NAME: Record<RuleList, string> = {
  deleteRules: "reguła usuwania",
  moveRules: "reguła przenoszenia",
};

/** The empty port is the default; `null` is not a port. */
function portNumber(port: string): number | null {
  const text = port.trim();
  if (text === "") return 993;
  const value = Number(text);
  return /^\d+$/.test(text) && value >= 1 && value <= 65535 ? value : null;
}

/** A `Field` with its message under it. */
function CheckedField({ error, ...props }: FieldProps & { error?: string }) {
  const errorId = useId();
  const field = {
    ...props,
    "aria-invalid": error ? true : undefined,
    "aria-describedby": error ? errorId : undefined,
    autoComplete: "off",
    spellCheck: false,
  } as FieldProps;
  return (
    <div className="dn-mail-field">
      <Field {...field} />
      {error && (
        <div id={errorId}>
          <Notice tone="error" compact role={null}>
            {error}
          </Notice>
        </div>
      )}
    </div>
  );
}

type FolderSelectProps = {
  label: string;
  value: string;
  onChange: (value: string) => void;
  /** `null` until fetched from the server. */
  folders: MailFolder[] | null;
  /** The label of the empty value. */
  emptyLabel: string;
  error: string | undefined;
};

/** A folder of the server. A saved one the server did not list stays chosen, marked. */
function FolderSelect({ label, value, onChange, folders, emptyLabel, error }: FolderSelectProps) {
  const names = (folders ?? []).map((f) => f.name).filter((name) => name.toUpperCase() !== "INBOX");
  const options = [
    { value: "", label: emptyLabel },
    ...names.map((name) => ({ value: name, label: name })),
  ];
  if (value !== "" && !names.includes(value)) {
    options.push({
      value,
      label: folders === null ? value : `${value} (brak na liście z serwera)`,
    });
  }
  return (
    <CheckedField
      label={label}
      options={options}
      value={value}
      onChange={(e) => onChange(e.currentTarget.value)}
      error={error}
    />
  );
}

type PasswordProps = {
  mailbox: DraftMailbox;
  passwords: PasswordStatuses;
  onChanged: () => void;
};

/**
 * The password goes to Credential Manager once and is dropped from the input at
 * once; it is never part of the draft.
 */
function PasswordSetting({ mailbox, passwords, onChanged }: PasswordProps) {
  const [password, setPassword] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const saved = passwords.saved.get(mailboxKey(mailbox));
  const account = { host: mailbox.host, username: mailbox.username };

  async function apply(call: () => Promise<void>) {
    setBusy(true);
    setError(null);
    try {
      await call();
    } catch (e) {
      setError(mailErrorMessage(e));
    } finally {
      setBusy(false);
      onChanged();
    }
  }

  const submit = (e: FormEvent) => {
    e.preventDefault();
    if (busy || password === "") return;
    const secret = password;
    setPassword("");
    void apply(() => setMailPassword(account, secret));
  };

  let state = "sprawdzam hasło…";
  if (passwords.error !== null) state = "nie wiadomo, czy hasło jest zapisane";
  else if (saved !== undefined) state = saved ? "hasło zapisane" : "brak hasła";

  return (
    <form className="dn-mail-block" onSubmit={submit}>
      <div className="dn-mail-line">
        <Field
          label="Hasło"
          type="password"
          grow
          value={password}
          onChange={(e) => setPassword(e.currentTarget.value)}
          autoComplete="new-password"
        />
        <Button type="submit" disabled={busy || password === ""}>
          Ustaw hasło
        </Button>
        {saved && (
          <Button
            variant="quiet"
            disabled={busy}
            onClick={() => void apply(() => clearMailPassword(account))}
          >
            Usuń hasło
          </Button>
        )}
        <span className="meta dn-mail-state" role="status">
          {state}
        </span>
      </div>
      {(error ?? passwords.error) && (
        <Notice tone="error" compact>
          {error ?? passwords.error}
        </Notice>
      )}
    </form>
  );
}

/** The rule errors that cannot be pinned to a row, worded with their positions. */
function ruleErrorText(e: MailRuleError): string {
  return `${LIST_NAME[e.list]} ${e.index + 1}: ${mailKindMessage(e.kind)}`;
}

function RunResult({ run, now }: { run: MailboxRun; now: number }) {
  if (run.kind === "unknown") return null;
  if (run.kind !== "ran") {
    const text = {
      unsaved: "Niezapisana — przebieg obejmie ją po zapisie.",
      disabled: "Wyłączona — przebiegi ją pomijają.",
      notRun: "Brak wyniku od uruchomienia aplikacji.",
    }[run.kind];
    return <p className="meta dn-mail-state">{text}</p>;
  }
  const { status, ranOn } = run;
  const unpinned = status.ruleErrors.filter((e) => !ranOn?.[e.list][e.index]);
  const pinned = status.ruleErrors.length - unpinned.length;
  return (
    <div className="dn-mail-block">
      <p className="meta dn-mail-state">
        Ostatni przebieg {formatAgo(status.lastRunAt, now)}: do kosza {status.trashed}, przeniesione{" "}
        {status.moved}.
      </p>
      {status.error && (
        <Notice tone="error" compact role={null}>
          {mailKindMessage(status.error)}
        </Notice>
      )}
      {pinned > 0 && (
        <Notice tone="warn" compact role={null}>
          Błędy reguł: {pinned} — zaznaczone przy regułach.
        </Notice>
      )}
      {unpinned.length > 0 && (
        <Notice
          tone="warn"
          compact
          role={null}
          title={ranOn ? undefined : "Błędy z poprzedniej wersji reguł"}
        >
          {unpinned.map((e) => (
            <div key={`${e.list}-${e.index}`}>{ruleErrorText(e)}</div>
          ))}
        </Notice>
      )}
    </div>
  );
}

type Fetched = {
  /** The account the folders belong to. */
  account: string;
  folders: MailFolder[] | null;
  error: string | null;
};

export function MailboxPanel({
  mailbox,
  position,
  onChange,
  onRemove,
  errors,
  disabled,
  passwords,
  onPasswordChanged,
  run,
  now,
}: Props) {
  const [fetched, setFetched] = useState<Fetched | null>(null);
  const [fetching, setFetching] = useState(false);

  const account = JSON.stringify([mailboxKey(mailbox), mailbox.port.trim()]);
  // Folders of another account would be misleading.
  const current = fetched?.account === account ? fetched : null;
  const folders = current?.folders ?? null;
  const serverTrash = folders?.find((f) => f.isTrash)?.name;

  async function fetchFolders() {
    const port = portNumber(mailbox.port);
    if (port === null) {
      setFetched({ account, folders: null, error: "Podaj port od 1 do 65535." });
      return;
    }
    setFetching(true);
    setFetched(null);
    try {
      const list = await listMailFolders(mailbox, port);
      setFetched({ account, folders: list, error: null });
    } catch (e) {
      setFetched({ account, folders: null, error: mailErrorMessage(e) });
    } finally {
      setFetching(false);
    }
  }

  const at = (field: string, uid = mailbox.uid) => errors.at(uid, `mail.mailboxes.${field}`);
  const own = errors.at(mailbox.uid, "mail.mailboxes");
  const set = (change: Partial<DraftMailbox>) => onChange({ ...mailbox, ...change });

  /** Field errors of the last save, then what the last run said about the rule. */
  const rowError = (list: RuleList) => (rule: { uid: number }) => {
    const messages: string[] = [];
    const entry = at(list, rule.uid);
    if (entry) messages.push(entry);
    if (run.kind === "ran" && run.ranOn) {
      const ranOn = run.ranOn;
      for (const e of run.status.ruleErrors) {
        if (e.list === list && ranOn[list][e.index]?.uid === rule.uid) {
          messages.push(`Ostatni przebieg: ${mailKindMessage(e.kind)}`);
        }
      }
    }
    return messages.length === 0 ? undefined : messages.join(" ");
  };

  const title = mailbox.label.trim() || mailbox.username.trim() || `Skrzynka ${position + 1}`;

  return (
    <Panel title={title} meta={mailbox.enabled ? "włączona" : "wyłączona"}>
      <div className="dn-mail-body">
        <RunResult run={run} now={now} />
        <fieldset className="dn-mail-fields" disabled={disabled}>
          {own && (
            <Notice tone="error" compact role={null}>
              {own}
            </Notice>
          )}
          <div className="dn-mail-grid">
            <CheckedField
              label="Nazwa"
              value={mailbox.label}
              onChange={(e) => set({ label: e.currentTarget.value })}
              error={at("label")}
            />
            <CheckedField
              label="Serwer IMAP"
              value={mailbox.host}
              placeholder="mail.example.test"
              onChange={(e) => set({ host: e.currentTarget.value })}
              error={at("host")}
            />
            <CheckedField
              label="Port"
              value={mailbox.port}
              placeholder="993"
              inputMode="numeric"
              onChange={(e) => set({ port: e.currentTarget.value })}
              error={at("port")}
            />
            <CheckedField
              label="Użytkownik"
              value={mailbox.username}
              placeholder="anna@example.test"
              onChange={(e) => set({ username: e.currentTarget.value })}
              error={at("username")}
            />
          </div>
          <div className="dn-mail-line">
            <span className="body" aria-hidden="true">
              Skrzynka włączona
            </span>
            <Button
              size="sm"
              variant="quiet"
              pressed={mailbox.enabled}
              aria-label="Skrzynka włączona"
              onClick={() => set({ enabled: !mailbox.enabled })}
            >
              {mailbox.enabled ? "WŁ." : "WYŁ."}
            </Button>
          </div>
          {at("enabled") && (
            <Notice tone="error" compact role={null}>
              {at("enabled")}
            </Notice>
          )}
        </fieldset>

        <PasswordSetting mailbox={mailbox} passwords={passwords} onChanged={onPasswordChanged} />

        <fieldset className="dn-mail-fields" disabled={disabled}>
          <div className="dn-mail-line">
            <Button
              icon="folder"
              disabled={fetching || !mailbox.host.trim() || !mailbox.username.trim()}
              onClick={() => void fetchFolders()}
            >
              {fetching ? "Pobieranie…" : "Pobierz foldery"}
            </Button>
            <span className="meta dn-mail-state" role="status">
              {folders === null
                ? "Foldery do wyboru pojawią się po pobraniu z serwera."
                : `Folderów na serwerze: ${folders.length}.`}
            </span>
          </div>
          {current?.error && (
            <Notice tone="error" compact>
              {current.error}
            </Notice>
          )}
          <FolderSelect
            label="Folder Kosz"
            value={mailbox.trashFolder}
            onChange={(trashFolder) => set({ trashFolder })}
            folders={folders}
            emptyLabel={serverTrash ? `Kosz serwera (${serverTrash})` : "Kosz serwera (domyślnie)"}
            error={at("trashFolder")}
          />

          <RowList
            label="Reguły usuwania (do Kosza)"
            rowName="Reguła usuwania"
            addLabel="Dodaj regułę usuwania"
            empty="Brak reguł usuwania."
            rows={mailbox.deleteRules}
            rowKey={(rule) => rule.uid}
            newRow={newDeleteRule}
            onChange={(deleteRules) => set({ deleteRules })}
            error={at("deleteRules")}
            rowError={rowError("deleteRules")}
            renderRow={(rule, change) => (
              <div className="dn-mail-grid">
                <CheckedField
                  label="Nadawca (wzór)"
                  value={rule.from}
                  placeholder="*@shop.example.test"
                  onChange={(e) => change({ ...rule, from: e.currentTarget.value })}
                  error={at("deleteRules.from", rule.uid)}
                />
                <CheckedField
                  label="Starsze niż (dni)"
                  value={rule.olderThanDays}
                  placeholder="bez limitu"
                  inputMode="numeric"
                  onChange={(e) => change({ ...rule, olderThanDays: e.currentTarget.value })}
                  error={at("deleteRules.olderThanDays", rule.uid)}
                />
              </div>
            )}
          />

          <RowList
            label="Reguły przenoszenia"
            rowName="Reguła przenoszenia"
            addLabel="Dodaj regułę przenoszenia"
            empty="Brak reguł przenoszenia."
            rows={mailbox.moveRules}
            rowKey={(rule) => rule.uid}
            newRow={newMoveRule}
            onChange={(moveRules) => set({ moveRules })}
            error={at("moveRules")}
            rowError={rowError("moveRules")}
            renderRow={(rule, change) => (
              <div className="dn-mail-grid">
                <CheckedField
                  label="Nadawca (wzór)"
                  value={rule.from}
                  placeholder="jan@example.test"
                  onChange={(e) => change({ ...rule, from: e.currentTarget.value })}
                  error={at("moveRules.from", rule.uid)}
                />
                <FolderSelect
                  label="Folder docelowy"
                  value={rule.folder}
                  onChange={(folder) => change({ ...rule, folder })}
                  folders={folders}
                  emptyLabel="— wybierz folder —"
                  error={at("moveRules.folder", rule.uid)}
                />
              </div>
            )}
          />

          <div className="dn-mail-line">
            <Button variant="quiet" size="sm" onClick={onRemove}>
              Usuń skrzynkę
            </Button>
            <span className="meta dn-mail-state">
              Po zapisie usunięcie skrzynki albo zmiana serwera lub użytkownika usuwa jej hasło.
            </span>
          </div>
        </fieldset>
      </div>
    </Panel>
  );
}
