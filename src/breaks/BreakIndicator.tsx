import { useState } from "react";
import { formatClock, useNow } from "../components";
import { useSettingsDialog } from "../settings/useSettingsDialog";
import { useBreakStatusContext } from "./breakStatusContext";
import { PauseBreaksDialog } from "./PauseBreaksDialog";
import type { BreakStatus } from "./types";
import "./BreakIndicator.css";

/** The countdown is minute-level; recompute twice a minute. */
const TICK_MS = 15_000;

/** The header text, or `null` while the rhythm is off. */
export function breakIndicatorText(status: BreakStatus, nowMs: number): string | null {
  switch (status.phase) {
    case "off":
      return null;
    case "onBreak":
      return "Przerwa trwa";
    case "paused":
      return status.pausedUntilMs === undefined
        ? "Przerwy wstrzymane"
        : `Przerwy wstrzymane do ${formatClock(status.pausedUntilMs)}`;
    case "waiting": {
      const label = status.nextKind === "long" ? "Długa przerwa" : "Przerwa";
      if (status.nextAtMs === undefined) return label;
      const remainingMs = status.nextAtMs - nowMs;
      if (remainingMs < 60_000) return `${label} za <1 min`;
      return `${label} za ${Math.ceil(remainingMs / 60_000)} min`;
    }
  }
}

/** Next break or pause state in the header; a click opens the pause dialog. */
export function BreakIndicator() {
  const value = useBreakStatusContext();
  const nowMs = useNow(TICK_MS);
  const { openAt } = useSettingsDialog();
  const [open, setOpen] = useState(false);

  if (value.state !== "loaded") return null;
  const { status } = value;
  const text = breakIndicatorText(status, nowMs);
  if (text === null) return null;

  return (
    <>
      <button
        type="button"
        className="dn-break-indicator"
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        {text}
      </button>
      <PauseBreaksDialog
        open={open}
        onClose={() => setOpen(false)}
        paused={status.phase === "paused"}
        onOpenSettings={() => {
          setOpen(false);
          openAt("breaks");
        }}
      />
    </>
  );
}
