import { useState } from "react";
import { Button, formatClock, useNow, type IconName } from "../components";
import { useSettingsDialog } from "../settings/useSettingsDialog";
import { useBreakStatusContext } from "./breakStatusContext";
import { PauseBreaksDialog } from "./PauseBreaksDialog";
import type { BreakStatus } from "./types";

/** The countdown is minute-level; recompute twice a minute. */
const TICK_MS = 15_000;

/** The full sentence (the indicator's name), or `null` while the rhythm is off. */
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

/** The header's narrow label for the same state, or `null` while the rhythm is off. */
export function breakIndicatorShort(
  status: BreakStatus,
  nowMs: number,
): { icon: Extract<IconName, "clock" | "pause">; text: string } | null {
  switch (status.phase) {
    case "off":
      return null;
    case "onBreak":
      return { icon: "pause", text: "przerwa" };
    case "paused": {
      const until = status.pausedUntilMs;
      return { icon: "pause", text: until === undefined ? "pauza" : `do ${formatClock(until)}` };
    }
    case "waiting": {
      if (status.nextAtMs === undefined) return { icon: "clock", text: "" };
      const remainingMs = status.nextAtMs - nowMs;
      if (remainingMs < 60_000) return { icon: "clock", text: "<1 min" };
      return { icon: "clock", text: `${Math.ceil(remainingMs / 60_000)} min` };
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
  const short = breakIndicatorShort(status, nowMs);
  if (text === null || short === null) return null;

  return (
    <>
      <Button
        variant="quiet"
        size="sm"
        icon={short.icon}
        aria-label={text}
        title={text}
        aria-haspopup="dialog"
        onClick={() => setOpen(true)}
      >
        {short.text && <span className="code">{short.text}</span>}
      </Button>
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
