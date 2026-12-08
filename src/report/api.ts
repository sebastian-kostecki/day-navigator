import { invoke } from "@tauri-apps/api/core";
import type { ReportPreview } from "./types";

/** Rejects with a `ReportError`. */
export function reportPreview(): Promise<ReportPreview> {
  return invoke<ReportPreview>("report_preview");
}
