// The editable copy of the `mail` block: the form of `settings.json` plus a
// client-only identity per row, so errors and open inputs follow a row when it
// moves. Pure functions; every rule about the values lives in Rust.

import type {
  DeleteRuleForm,
  FieldError,
  MailForm,
  MailboxForm,
  MoveRuleForm,
} from "../settings/types";

export type Keyed<T> = T & { uid: number };

export type DraftMailbox = Keyed<
  Omit<MailboxForm, "deleteRules" | "moveRules"> & {
    deleteRules: Keyed<DeleteRuleForm>[];
    moveRules: Keyed<MoveRuleForm>[];
  }
>;

export type RuleList = "deleteRules" | "moveRules";

let lastUid = 0;
const nextUid = () => ++lastUid;

export function newMailbox(): DraftMailbox {
  return {
    uid: nextUid(),
    label: "",
    host: "",
    port: "993",
    username: "",
    enabled: true,
    trashFolder: "",
    deleteRules: [],
    moveRules: [],
  };
}

export function newDeleteRule(): Keyed<DeleteRuleForm> {
  return { uid: nextUid(), from: "", olderThanDays: "" };
}

export function newMoveRule(): Keyed<MoveRuleForm> {
  return { uid: nextUid(), from: "", folder: "" };
}

/** Rows keep the identity of the row at the same position in `previous`. */
export function toDraft(form: MailForm, previous: DraftMailbox[] = []): DraftMailbox[] {
  return form.mailboxes.map((mailbox, i) => {
    const old = previous[i];
    return {
      ...mailbox,
      uid: old?.uid ?? nextUid(),
      deleteRules: mailbox.deleteRules.map((rule, j) => ({
        ...rule,
        uid: old?.deleteRules[j]?.uid ?? nextUid(),
      })),
      moveRules: mailbox.moveRules.map((rule, j) => ({
        ...rule,
        uid: old?.moveRules[j]?.uid ?? nextUid(),
      })),
    };
  });
}

/** What is saved: the draft without the client-only identities. */
export function toForm(draft: DraftMailbox[]): MailForm {
  return {
    mailboxes: draft.map((m) => ({
      label: m.label,
      host: m.host,
      port: m.port,
      username: m.username,
      enabled: m.enabled,
      trashFolder: m.trashFolder,
      deleteRules: m.deleteRules.map(({ from, olderThanDays }) => ({ from, olderThanDays })),
      moveRules: m.moveRules.map(({ from, folder }) => ({ from, folder })),
    })),
  };
}

/** Mirrors `credential_key` in src-tauri: names a mailbox in password and run status. */
export function mailboxKey(mailbox: { host: string; username: string }): string {
  return `${mailbox.username.trim().toLowerCase()}@${mailbox.host.trim().toLowerCase()}`;
}

export type DraftErrors = {
  /** The message for `field` of the mailbox or rule `uid`. */
  at: (uid: number, field: string) => string | undefined;
  /** Errors no row can show. */
  general: string[];
};

function same(a: unknown, b: unknown): boolean {
  return JSON.stringify(a) === JSON.stringify(b);
}

/** The values the user typed in one row field, without identities. */
function typed(row: object, key: string | undefined): unknown {
  if (key === undefined) return null;
  const value = (row as Record<string, unknown>)[key];
  if (!Array.isArray(value)) return value;
  return (value as object[]).map((entry) => ({ ...entry, uid: 0 }));
}

/**
 * Places the field errors of a refused save on the rows of the current draft.
 * `(field, path)` names a position in `sent`, the draft that was saved; the
 * message then follows that row, and goes once the field is edited.
 */
export function draftErrors(
  errors: FieldError[],
  sent: DraftMailbox[],
  current: DraftMailbox[],
): DraftErrors {
  const rowsOf = (draft: DraftMailbox[]) =>
    new Map<number, object>(
      draft.flatMap((m) =>
        [m, ...m.deleteRules, ...m.moveRules].map((row) => [row.uid, row] as const),
      ),
    );
  const now = rowsOf(current);
  const found = new Map<string, string>();
  const general: string[] = [];
  for (const error of errors) {
    const [, , second, third] = error.field.split(".");
    const [mailboxAt, ruleAt] = error.path ?? [];
    const mailbox = mailboxAt === undefined ? undefined : sent[mailboxAt];
    const row = ruleAt === undefined ? mailbox : mailbox?.[second as RuleList]?.[ruleAt];
    if (!row) {
      general.push(error.message);
      continue;
    }
    // The input of the row: a mailbox field, or a rule's own field.
    const input = ruleAt === undefined ? second : third;
    const after = now.get(row.uid);
    if (!after || !same(typed(row, input), typed(after, input))) continue;
    const key = `${row.uid}:${error.field}`;
    const before = found.get(key);
    found.set(key, before ? `${before} ${error.message}` : error.message);
  }
  return { at: (uid, field) => found.get(`${uid}:${field}`), general };
}
