// Mirrors the serde output of src-tauri/src/mail/mod.rs,
// src-tauri/src/mail/commands.rs, src-tauri/src/mail/engine.rs and
// src-tauri/src/mail/imap.rs.

/** A mailbox as the view's draft names it. */
export type MailAccount = { host: string; username: string };

export type PasswordStatus = {
  /** `username@host`, lowercase. */
  key: string;
  saved: boolean;
};

export type MailFolder = {
  name: string;
  /** The server's own Trash. */
  isTrash: boolean;
};

export type MailError =
  | { kind: "InvalidAccount" }
  | { kind: "InvalidPassword" }
  | { kind: "NoPassword" }
  | { kind: "CredentialStore" }
  | { kind: "Unreachable" }
  | { kind: "Tls" }
  | { kind: "Auth" }
  | { kind: "FolderMissing" }
  | { kind: "NoTrash" }
  | { kind: "NoMoveSupport" }
  | { kind: "Protocol" }
  | { kind: "Internal" };

/** A rule that could not act; `index` is its position when the pass ran. */
export type MailRuleError = {
  list: "deleteRules" | "moveRules";
  index: number;
  kind: MailError["kind"];
};

/** What the last pass did with one enabled mailbox. */
export type MailboxStatus = {
  /** `username@host`, lowercase. */
  key: string;
  /** Milliseconds since the Unix epoch. */
  lastRunAt: number;
  trashed: number;
  moved: number;
  ruleErrors: MailRuleError[];
  /** What stopped the mailbox. */
  error: MailError["kind"] | null;
};

/** Why no pass could run at all. */
export type MailRunError = "SettingsInvalid" | "ThreadDown";

/** While `running`, the other fields still describe the pass before. */
export type MailStatus = {
  running: boolean;
  /** Fingerprint of the `mail` block of the last pass; `null` before one. */
  blockFingerprint: string | null;
  mailboxes: MailboxStatus[];
  error: MailRunError | null;
};

/** Emitted with the `MailStatus` when a pass starts and when it ends. */
export const MAIL_CHANGED = "mail-changed";
