import { invoke } from "@tauri-apps/api/core";
import { storeErrorMessage } from "../components/storeError";
import type { BreaksError, BreakStatus, PauseMinutes } from "./types";

export function breakStatus(): Promise<BreakStatus> {
  return invoke<BreakStatus>("break_status");
}

export function postponeBreak(): Promise<BreakStatus> {
  return invoke<BreakStatus>("postpone_break");
}

export function skipBreak(): Promise<BreakStatus> {
  return invoke<BreakStatus>("skip_break");
}

export function pauseBreaks(minutes: PauseMinutes): Promise<BreakStatus> {
  return invoke<BreakStatus>("pause_breaks", { minutes });
}

export function resumeBreaks(): Promise<BreakStatus> {
  return invoke<BreakStatus>("resume_breaks");
}

function asBreaksError(e: unknown): BreaksError | null {
  if (typeof e === "object" && e !== null && "kind" in e) {
    return e as BreaksError;
  }
  return null;
}

/** Polish message for anything thrown by a break invoke call. */
export function breaksErrorMessage(e: unknown): string {
  const err = asBreaksError(e);
  if (!err) return `Nieoczekiwany błąd: ${String(e)}`;
  switch (err.kind) {
    case "Store":
      return storeErrorMessage(err.detail);
    case "InvalidPauseLength":
      return "Można wstrzymać przerwy na 30 minut, 1 godzinę albo 2 godziny.";
    case "Background":
      return "Zadanie w tle nie powiodło się — spróbuj ponownie.";
    default:
      return `Nieoczekiwany błąd (${(err as { kind: string }).kind})`;
  }
}
