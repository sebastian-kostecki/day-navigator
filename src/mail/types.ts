// Mirrors the serde output of src-tauri/src/mail/mod.rs,
// src-tauri/src/mail/commands.rs and src-tauri/src/mail/imap.rs.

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
