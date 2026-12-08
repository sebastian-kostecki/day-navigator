import type { StoreError } from "../components/storeError";

/** Mirrors `report::RowStatus`. */
export type ReportRowStatus = "done" | "closedInSource" | "open";

/** Mirrors `report::ReportRow`. */
export interface ReportRow {
  todoId: number;
  source: "own" | "gitlab" | "github";
  reference: string | null;
  title: string;
  webUrl: string | null;
  /** An own task's note, never blank. */
  note: string | null;
  status: ReportRowStatus;
}

/** Mirrors `report::ReportPreview`. */
export interface ReportPreview {
  /** The list's local `YYYY-MM-DD`. */
  day: string;
  rows: ReportRow[];
  /** Rendered for today. */
  subject: string;
  recipientsCount: number;
  footer: string;
  /** Local `HH:MM` of today's last sent report. */
  lastSentAt: string | null;
}

/** Mirrors `report::SendReportInput`: the rows of "Dziś". */
export interface SendReportInput {
  todayIds: number[];
}

/** Mirrors `report::SentReport`. */
export interface SentReport {
  /** Local `HH:MM`. */
  sentAt: string;
}

/** Mirrors `report::ReportError`. */
export type ReportError =
  | { kind: "NotConfigured" }
  | { kind: "SettingsInvalid" }
  | { kind: "MailboxMissing" }
  | { kind: "Empty" }
  | { kind: "StaleSelection" }
  | { kind: "NoPassword" }
  | { kind: "Connect" }
  | { kind: "Tls" }
  | { kind: "Auth" }
  | { kind: "Rejected" }
  | { kind: "Busy" }
  | { kind: "Store"; detail: StoreError };
