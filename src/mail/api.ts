import { invoke } from "@tauri-apps/api/core";
import type { MailAccount, MailFolder, MailStatus, PasswordStatus } from "./types";

/** Sent once and never read back. A failure rejects with `MailError`. */
export function setMailPassword(account: MailAccount, password: string): Promise<void> {
  return invoke<void>("set_mail_password", {
    host: account.host,
    username: account.username,
    password,
  });
}

/** A failure rejects with `MailError`. */
export function clearMailPassword(account: MailAccount): Promise<void> {
  return invoke<void>("clear_mail_password", {
    host: account.host,
    username: account.username,
  });
}

/** One answer per mailbox, in order. A failure rejects with `MailError`. */
export function mailPasswordStatus(mailboxes: MailAccount[]): Promise<PasswordStatus[]> {
  return invoke<PasswordStatus[]>("mail_password_status", {
    mailboxes: mailboxes.map(({ host, username }) => ({ host, username })),
  });
}

/** Uses the stored password. A failure rejects with `MailError`. */
export function listMailFolders(account: MailAccount, port: number): Promise<MailFolder[]> {
  return invoke<MailFolder[]>("list_mail_folders", {
    host: account.host,
    port,
    username: account.username,
  });
}

/** Asks for a pass over the saved mailboxes. A failure rejects with `MailError`. */
export function runMailNow(): Promise<void> {
  return invoke<void>("run_mail_now");
}

export function mailStatus(): Promise<MailStatus> {
  return invoke<MailStatus>("mail_status");
}
