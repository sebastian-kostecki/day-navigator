import { useState } from "react";
import { Button, useNow } from "../components";
import { postponeBreak, skipBreak } from "../breaks/api";
import { pickIdea } from "../breaks/ideas";
import { useBreakStatus } from "../breaks/useBreakStatus";
import "./BreakWindow.css";

function mmss(ms: number): string {
  const total = Math.max(0, Math.ceil(ms / 1000));
  const m = Math.floor(total / 60);
  const s = total % 60;
  return `${m}:${String(s).padStart(2, "0")}`;
}

/** The page of the `break` window: title, countdown, one idea, two buttons. */
export function BreakWindow() {
  const status = useBreakStatus();
  const onBreak = status.state === "loaded" && status.status.phase === "onBreak";
  // Ticks only while a break is open; the last value is kept otherwise.
  const now = useNow(onBreak ? 1000 : null);
  // An action failure: the break stays open, the buttons stay usable.
  const [actionError, setActionError] = useState(false);

  if (status.state === "loading") {
    return <main className="dn-break" aria-busy="true" />;
  }
  if (status.state === "error") {
    return (
      <main className="dn-break">
        <p className="dn-break-note" role="alert">
          {status.message}
        </p>
      </main>
    );
  }

  const s = status.status;
  if (s.phase !== "onBreak" || s.kind === undefined || s.endsAtMs === undefined) {
    // Rust hides the window when no break is open; this shows only for a moment.
    return <main className="dn-break" />;
  }

  // `now` may be stale from before this break opened; a break never starts in the future.
  const nowMs = Math.max(now, s.startedAtMs ?? 0);
  const idea = pickIdea(s.kind, s.startedAtMs ?? 0);
  const act = (run: () => Promise<unknown>) => {
    setActionError(false);
    run().catch(() => setActionError(true));
  };

  return (
    <main className="dn-break">
      <h1 className="dn-break-title">{s.kind === "long" ? "Długa przerwa" : "Mikroprzerwa"}</h1>
      <div className="dn-break-clock" role="timer">
        {mmss(s.endsAtMs - nowMs)}
      </div>
      <p className="dn-break-idea">{idea}</p>
      {actionError ? (
        <p className="dn-break-note" role="alert">
          Nie udało się wykonać akcji — spróbuj ponownie.
        </p>
      ) : null}
      <div className="dn-break-actions">
        {s.canPostpone ? (
          <Button tabIndex={-1} onClick={() => act(postponeBreak)}>
            Odłóż o {s.postponeMinutes} min
          </Button>
        ) : null}
        <Button tabIndex={-1} onClick={() => act(skipBreak)}>
          Pomiń
        </Button>
      </div>
    </main>
  );
}
