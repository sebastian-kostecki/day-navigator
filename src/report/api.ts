import { invoke } from "@tauri-apps/api/core";
import type { ReportPreview, SendReportInput, SentReport } from "./types";

/** Rejects with a `ReportError`. */
export function reportPreview(): Promise<ReportPreview> {
  return invoke<ReportPreview>("report_preview");
}

/** Rejects with a `ReportError`. */
export function sendReport(input: SendReportInput): Promise<SentReport> {
  return invoke<SentReport>("send_report", { input });
}
