import { invoke } from "@tauri-apps/api/core";
import type { MailAccount, MailError, MailFolder, MailStatus, PasswordStatus } from "./types";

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

const MAIL_ERRORS: Record<MailError["kind"], string> = {
  InvalidAccount: "Sprawdź serwer, port i nazwę użytkownika.",
  InvalidPassword: "Hasło jest puste, za długie albo ma znak nowej linii.",
  NoPassword: "Brak zapisanego hasła.",
  CredentialStore: "Błąd Menedżera poświadczeń Windows.",
  Unreachable: "Nie można połączyć się z serwerem.",
  Tls: "Nie udało się zestawić bezpiecznego połączenia (sprawdź certyfikat serwera).",
  Auth: "Serwer odrzucił logowanie.",
  FolderMissing: "Brak folderu docelowego na serwerze.",
  NoTrash: "Serwer nie wskazuje folderu Kosz, a nie wybrano własnego.",
  NoMoveSupport: "Serwer nie pozwala bezpiecznie przenosić wiadomości.",
  Protocol: "Nieoczekiwana odpowiedź serwera.",
  Internal: "Błąd wewnętrzny aplikacji.",
};

/** Polish message for a `MailError` kind, thrown or reported by a run. */
export function mailKindMessage(kind: MailError["kind"]): string {
  return MAIL_ERRORS[kind] ?? `Nieoczekiwany błąd (${kind})`;
}

/** Polish message for anything thrown by the commands above. */
export function mailErrorMessage(e: unknown): string {
  if (typeof e === "object" && e !== null && "kind" in e) {
    return mailKindMessage((e as MailError).kind);
  }
  return `Nieoczekiwany błąd: ${String(e)}`;
}
