import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { settingsErrorMessage, settingsView } from "../settings/api";
import type { FileState, SettingsView } from "../settings/types";
import { useSectionSave, type SaveState } from "../settings/useSectionSave";
import { mailErrorMessage, mailPasswordStatus, mailStatus } from "./api";
import { toDraft, toForm, type DraftMailbox } from "./draft";
import { MAIL_CHANGED, type MailAccount, type MailStatus } from "./types";

export type MailForm = SaveState & {
  state: "data";
  file: FileState;
  /** The block as loaded or last saved. */
  base: DraftMailbox[];
  /** What the inputs show. */
  draft: DraftMailbox[];
  /** The draft a refused save sent: its field errors point into it. */
  sent: DraftMailbox[];
  /** Of the file `base` was read from, so a later change there still conflicts. */
  fingerprints: Record<string, string>;
};

export type MailFormData =
  { state: "loading" } | { state: "error"; message: string; lastOkAt: number | null } | MailForm;

export function isDirty(form: MailForm): boolean {
  return JSON.stringify(toForm(form.draft)) !== JSON.stringify(toForm(form.base));
}

function fresh(view: SettingsView, previous?: DraftMailbox[]): MailForm {
  const section = view.sections.mail;
  const draft = toDraft(section.form, previous);
  return {
    state: "data",
    file: view.file,
    base: draft,
    draft,
    sent: [],
    fingerprints: section.fingerprints,
    invalidBlocks: section.invalidBlocks,
    pending: false,
    fieldErrors: [],
    failure: null,
    saved: false,
    confirmReplace: false,
    status: null,
  };
}

/** The state of the "Poczta" form; held by `MailFormProvider`. */
export function useMailDraft() {
  const [data, setData] = useState<MailFormData>({ state: "loading" });
  // One save or reload at a time, so an older answer never lands on a newer one.
  const busy = useRef(false);
  // Latest load wins.
  const issued = useRef(0);
  const lastLoadedAt = useRef<number | null>(null);
  const submit = useSectionSave(busy);

  /** Reads the file again, unless that would drop unsaved changes. */
  const load = useCallback(async () => {
    const request = ++issued.current;
    let view: SettingsView | null = null;
    let message = "";
    try {
      view = await settingsView();
    } catch (e) {
      message = settingsErrorMessage(e);
    }
    if (request !== issued.current) return;
    if (view) lastLoadedAt.current = Date.now();
    const lastOkAt = lastLoadedAt.current;
    setData((d) => {
      if (d.state === "data" && (d.pending || isDirty(d))) return d;
      if (!view) return { state: "error", message, lastOkAt };
      return fresh(view, d.state === "data" ? d.draft : undefined);
    });
  }, []);

  const retry = useCallback(() => {
    setData({ state: "loading" });
    void load();
  }, [load]);

  const patch = useCallback((change: Partial<MailForm>) => {
    setData((d) => (d.state === "data" ? { ...d, ...change } : d));
  }, []);

  const edit = useCallback((change: (draft: DraftMailbox[]) => DraftMailbox[]) => {
    setData((d) =>
      d.state === "data"
        ? { ...d, draft: change(d.draft), saved: false, confirmReplace: false }
        : d,
    );
  }, []);

  const cancelReplace = useCallback(() => patch({ confirmReplace: false }), [patch]);

  async function save(replaceInvalid: boolean) {
    if (data.state !== "data") return;
    const sent = data.draft;
    // A load still under way read the file from before this save.
    issued.current++;
    await submit({
      section: { section: "mail", form: toForm(sent) },
      fingerprints: data.fingerprints,
      invalidBlocks: data.invalidBlocks,
      replaceInvalid,
      update: (change) => patch(change.fieldErrors?.length ? { ...change, sent } : change),
      onSaved: (result) => setData({ ...fresh(result.view, sent), saved: true }),
    });
  }

  /** Drops the draft and reads the block from the file again. */
  async function reload() {
    if (data.state !== "data" || busy.current) return;
    busy.current = true;
    patch({ pending: true, saved: false, confirmReplace: false });
    try {
      setData(fresh(await settingsView()));
      lastLoadedAt.current = Date.now();
    } catch (e) {
      patch({ pending: false, failure: { message: settingsErrorMessage(e), reload: true } });
    } finally {
      busy.current = false;
    }
  }

  return { data, load, retry, edit, save, reload, cancelReplace };
}

export type MailFormState = ReturnType<typeof useMailDraft>;

export type MailStatusLoad =
  | { state: "loading" }
  | { state: "error"; message: string }
  | { state: "loaded"; status: MailStatus };

/** The status of the runs, kept live by `mail-changed`. */
export function useMailStatus() {
  const [load, setLoad] = useState<MailStatusLoad>({ state: "loading" });
  // Bumped by `retry` to re-run the subscribe-and-load effect.
  const [attempt, setAttempt] = useState(0);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;
    // An event is newer than the answer of a load already under way.
    let heard = false;

    // Subscribe first, so no change between the two is lost.
    listen<MailStatus>(MAIL_CHANGED, (e) => {
      if (cancelled) return;
      heard = true;
      setLoad({ state: "loaded", status: e.payload });
    })
      .then((fn) => {
        if (cancelled) {
          fn();
          return;
        }
        unlisten = fn;
        return mailStatus().then((status) => {
          if (!cancelled && !heard) setLoad({ state: "loaded", status });
        });
      })
      .catch((e: unknown) => {
        if (!cancelled) setLoad({ state: "error", message: mailErrorMessage(e) });
      });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [attempt]);

  const retry = useCallback(() => {
    setLoad({ state: "loading" });
    setAttempt((n) => n + 1);
  }, []);

  return { load, retry };
}

export type PasswordStatuses = {
  /** By `mailboxKey`; a missing key is not answered yet. */
  saved: ReadonlyMap<string, boolean>;
  error: string | null;
};

/**
 * Whether each mailbox of the draft has a stored password. Asks again when the
 * accounts change, after `refresh` and when `version` changes (a save may have
 * removed passwords).
 */
export function usePasswordStatus(accounts: MailAccount[], version: string) {
  const [statuses, setStatuses] = useState<PasswordStatuses>({ saved: new Map(), error: null });
  const [attempt, setAttempt] = useState(0);
  // Compared by value: the draft makes a new array on every edit.
  const asked = JSON.stringify(accounts.map(({ host, username }) => ({ host, username })));

  useEffect(() => {
    let cancelled = false;
    mailPasswordStatus(JSON.parse(asked) as MailAccount[]).then(
      (answers) => {
        if (cancelled) return;
        setStatuses({ saved: new Map(answers.map((a) => [a.key, a.saved])), error: null });
      },
      (e: unknown) => {
        if (!cancelled) setStatuses({ saved: new Map(), error: mailErrorMessage(e) });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [asked, version, attempt]);

  const refresh = useCallback(() => setAttempt((n) => n + 1), []);

  return { ...statuses, refresh };
}
