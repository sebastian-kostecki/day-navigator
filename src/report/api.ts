import { invoke } from "@tauri-apps/api/core";
import { storeErrorMessage } from "../components/storeError";
import type { ReportError, ReportPreview, SendReportInput, SentReport } from "./types";

/** Rejects with a `ReportError`. */
export function reportPreview(): Promise<ReportPreview> {
  return invoke<ReportPreview>("report_preview");
}

/** Rejects with a `ReportError`. */
export function sendReport(input: SendReportInput): Promise<SentReport> {
  return invoke<SentReport>("send_report", { input });
}

function asReportError(e: unknown): ReportError | null {
  if (typeof e === "object" && e !== null && "kind" in e) {
    return e as ReportError;
  }
  return null;
}

export function reportErrorKind(e: unknown): ReportError["kind"] | null {
  return asReportError(e)?.kind ?? null;
}

/** Polish message for anything thrown by the report invoke calls. */
export function reportErrorMessage(e: unknown): string {
  const err = asReportError(e);
  if (!err) return `Nieoczekiwany błąd: ${String(e)}`;
  switch (err.kind) {
    case "NotConfigured":
      return "Raport nie jest jeszcze skonfigurowany.";
    case "SettingsInvalid":
      return "Ustawienia raportu są niepoprawne albo nadawca lub odbiorca nie jest adresem e-mail. Sprawdź sekcję „Raport”.";
    case "MailInvalid":
      return "Ustawienia „Poczty” są niepoprawne. Popraw je w widoku „Poczta”.";
    case "MailboxMissing":
      return "Skrzynki nadawcy nie ma w „Poczcie”. Wybierz ją w sekcji „Raport”.";
    case "Empty":
      return "Raport nie ma żadnych pozycji — nic nie wysłano.";
    case "StaleSelection":
      return "Raport zmienił się od otwarcia podglądu — nic nie wysłano. Sprawdź podgląd i wyślij jeszcze raz.";
    case "NoPassword":
      return "Nie ma zapisanego hasła skrzynki nadawcy albo nie dało się go odczytać. Zapisz je w „Poczcie”.";
    case "Connect":
      return "Brak połączenia z serwerem SMTP lub odpowiedzi na czas. Sprawdź serwer, port i sieć, a przed ponowną próbą — czy raport jednak nie dotarł.";
    case "Tls":
      return "Nie udało się zestawić bezpiecznego połączenia. Sprawdź port i zabezpieczenie w sekcji „Raport”.";
    case "Auth":
      return "Serwer odrzucił logowanie. Sprawdź hasło skrzynki w „Poczcie”.";
    case "Rejected":
      return "Serwer odrzucił wiadomość lub odbiorcę. Sprawdź adresy w sekcji „Raport”.";
    case "TryLater":
      return "Serwer chwilowo nie przyjął wiadomości. Spróbuj ponownie za chwilę.";
    case "Busy":
      return "Poprzednia wysyłka jeszcze trwa — poczekaj chwilę.";
    case "Store":
      return storeErrorMessage(err.detail);
    default:
      return `Nieoczekiwany błąd (${(err as { kind: string }).kind})`;
  }
}
