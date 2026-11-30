import type { StoreError } from "../components/storeError";

/** Emitted (no payload) when the visible break state changed. */
export const BREAKS_CHANGED = "breaks-changed";

/** Mirrors `breaks::view::PhaseName`. */
export type BreakPhase = "off" | "waiting" | "onBreak" | "paused";

/** Mirrors `breaks::view::OffReasonName`. */
export type BreakOffReason = "disabled" | "invalidSettings" | "timerStopped" | "notWorkday";

/** Mirrors `breaks::view::KindName`. */
export type BreakKindName = "micro" | "long";

/** The only accepted pause lengths, in minutes. */
export type PauseMinutes = 30 | 60 | 120;

/** Mirrors `events::BreakCounts`: today's done and skipped breaks. */
export interface BreakCounts {
  done: number;
  skipped: number;
}

/** Mirrors `breaks::view::BreakStatus` (camelCase; absent fields are omitted). Instants are UTC epoch ms. */
export interface BreakStatus {
  phase: BreakPhase;
  /** While `off`. */
  offReason?: BreakOffReason;
  /** While `waiting`: the next break. */
  nextKind?: BreakKindName;
  nextAtMs?: number;
  /** While `onBreak`: the open break. */
  kind?: BreakKindName;
  startedAtMs?: number;
  endsAtMs?: number;
  canPostpone: boolean;
  /** While `paused`. */
  pausedUntilMs?: number;
  postponeMinutes: number;
  /** `null` when the app data store could not be read. */
  today: BreakCounts | null;
}

/** Mirrors `breaks::commands::BreaksError` (tag "kind", content "detail"). */
export type BreaksError =
  { kind: "Store"; detail: StoreError } | { kind: "InvalidPauseLength" } | { kind: "Background" };
