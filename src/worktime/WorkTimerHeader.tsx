import { useCallback, useEffect, useId, useRef, useState } from "react";
import { Button, Popover, formatHms } from "../components";
import { formatClock } from "./format";
import { todayTotalMs } from "./total";
import { useWorkTimer } from "./useWorkTimer";
import "./WorkTimerHeader.css";

/** The question gives up on its own after this long. */
const CONFIRM_TIMEOUT_MS = 6000;
/** Clicks on "Tak" this soon after the question appears are the tail of a double click. */
const CONFIRM_GUARD_MS = 400;

type Pending = { action: "start" | "stop"; at: number };

export function WorkTimerHeader({ onStopped }: { onStopped?: () => void }) {
  const { timer, nowMs, busy, actionError, start, stop, retry } = useWorkTimer();
  // START/STOP asks first, so a stray click doesn't open or close a work entry.
  const [asked, setPending] = useState<Pending | null>(null);
  // Dismissing hides the action error until `actionError` changes (also through null).
  const [shownError, setShownError] = useState({ error: actionError, dismissed: false });
  if (shownError.error !== actionError) setShownError({ error: actionError, dismissed: false });
  // The full message of an unavailable counter; closed again once it is back.
  const [detailsOpen, setDetailsOpen] = useState(false);
  if (detailsOpen && timer.state !== "error") setDetailsOpen(false);
  const toggleRef = useRef<HTMLButtonElement>(null);
  const cancelRef = useRef<HTMLButtonElement>(null);
  const chipRef = useRef<HTMLButtonElement>(null);
  const id = useId();
  const questionId = `${id}-question`;
  const questionTextId = `${id}-question-text`;
  const errorId = `${id}-error`;
  const detailsId = `${id}-details`;
  const running = timer.state === "loaded" && timer.status.running !== null;
  // A question that no longer fits (the counter changed elsewhere, e.g. at the
  // day end) is forgotten, so it cannot come back: "start" fits only while
  // stopped, "stop" only while running.
  const pending =
    asked && timer.state === "loaded" && (asked.action === "stop") === running ? asked : null;
  if (asked && !pending) setPending(null);

  // Focus "Anuluj" and give up after a while. However the question closes, focus
  // goes back to START/STOP unless the user has already put it somewhere else.
  useEffect(() => {
    if (!pending) return;
    const toggle = toggleRef.current;
    cancelRef.current?.focus({ preventScroll: true });
    const timeout = setTimeout(() => setPending(null), CONFIRM_TIMEOUT_MS);
    return () => {
      clearTimeout(timeout);
      // Later, not now: after a click outside the browser still moves focus.
      setTimeout(() => {
        if (document.activeElement === document.body) toggle?.focus({ preventScroll: true });
      });
    };
  }, [pending]);

  // Set by "Spróbuj ponownie" and spent on the next counter state, its answer.
  const retried = useRef(false);
  useEffect(() => {
    if (!retried.current) return;
    retried.current = false;
    // The retry buttons are gone with the error: don't leave focus on the body.
    if (timer.state === "loaded" && document.activeElement === document.body) {
      toggleRef.current?.focus({ preventScroll: true });
    }
  }, [timer]);
  const retryByUser = () => {
    retried.current = true;
    retry();
  };

  const closeQuestion = useCallback(() => setPending(null), []);
  const dismissError = useCallback(
    () => setShownError((shown) => ({ ...shown, dismissed: true })),
    [],
  );
  const closeDetails = useCallback(() => {
    // Focus inside the bubble would be lost with it: hand it back to the chip.
    if (chipRef.current?.parentElement?.contains(document.activeElement)) {
      chipRef.current.focus({ preventScroll: true });
    }
    setDetailsOpen(false);
  }, []);

  // START/STOP itself closes the open question, so a double click cancels.
  const toggleQuestion = () => {
    if (busy) return;
    // Asking puts an earlier action error away for good; only a new one shows.
    if (!pending) dismissError();
    setPending(pending ? null : { action: running ? "stop" : "start", at: Date.now() });
  };

  const confirm = () => {
    if (busy || !pending || Date.now() - pending.at < CONFIRM_GUARD_MS) return;
    const action = pending.action;
    setPending(null);
    if (action === "start") void start();
    else
      void stop().then((ok) => {
        if (ok) onStopped?.();
      });
  };

  if (timer.state === "loading") {
    return <div className="dn-timer dn-timer-note">Czas pracy: wczytywanie…</div>;
  }

  if (timer.state === "error") {
    return (
      <div className="dn-timer">
        <span className="dn-sr-only" role="alert">
          Czas pracy niedostępny
        </span>
        <div className="dn-timer-anchor">
          <Button
            ref={chipRef}
            variant="quiet"
            size="sm"
            icon="alert-triangle"
            className="dn-timer-fault"
            aria-expanded={detailsOpen}
            aria-controls={detailsOpen ? detailsId : undefined}
            onClick={() => setDetailsOpen((open) => !open)}
          >
            Czas pracy niedostępny
          </Button>
          <Popover
            id={detailsId}
            open={detailsOpen}
            onClose={closeDetails}
            tone="error"
            anchorRef={chipRef}
            aria-label="Błąd licznika czasu pracy"
          >
            <div className="dn-timer-bubble">
              <span>
                Czas pracy niedostępny: {timer.message}
                {timer.lastOkAt !== null && ` (ostatnio OK ${formatClock(timer.lastOkAt)})`}
              </span>
              <div className="dn-timer-bubble-actions">
                <Button size="sm" onClick={retryByUser}>
                  Spróbuj ponownie
                </Button>
              </div>
            </div>
          </Popover>
        </div>
        <Button
          variant="quiet"
          size="sm"
          icon="refresh"
          iconOnly
          aria-label="Spróbuj ponownie"
          title="Spróbuj ponownie"
          onClick={retryByUser}
        />
      </div>
    );
  }

  const { status } = timer;
  const total = todayTotalMs(status, nowMs);
  // HH:MM:SS, as in the mock: a fixed width while the day grows.
  const clock = formatHms(total).padStart(8, "0");
  const asksStop = pending?.action === "stop";

  return (
    <div className="dn-timer">
      <span className={running ? "dn-rec kbd" : "dn-rec kbd is-stopped"}>
        <span aria-hidden="true">{running ? "●" : "○"}</span>{" "}
        <span className="dn-rec-word">{running ? "REC" : "STOP"}</span>
      </span>
      <span className="clock dn-clock">
        <span className="dn-sr-only">Dziś: </span>
        {clock}
      </span>
      <div className="dn-timer-anchor">
        {/* aria-disabled, not disabled: focus comes back here while the action runs. */}
        <Button
          ref={toggleRef}
          variant={running ? "secondary" : "primary"}
          size="lg"
          className="dn-btn-mono"
          aria-disabled={busy || undefined}
          aria-expanded={pending !== null}
          aria-controls={pending ? questionId : undefined}
          onClick={toggleQuestion}
        >
          {running ? "STOP" : "START"}
        </Button>
        <Popover
          id={questionId}
          open={pending !== null}
          onClose={closeQuestion}
          anchorRef={toggleRef}
          aria-labelledby={questionTextId}
        >
          <div className="dn-timer-bubble">
            <span id={questionTextId} className="dn-timer-ask code">
              {asksStop ? "Zakończyć pracę?" : "Rozpocząć pracę?"}
            </span>
            <div className="dn-timer-bubble-actions">
              <Button
                variant={asksStop ? "secondary" : "primary"}
                size="lg"
                className="dn-btn-mono"
                aria-disabled={busy || undefined}
                onClick={confirm}
              >
                {asksStop ? "TAK, STOP" : "TAK, START"}
              </Button>
              <Button ref={cancelRef} size="lg" onClick={closeQuestion}>
                Anuluj
              </Button>
            </div>
          </div>
        </Popover>
        {/* Not under an open question: the two would cover each other. */}
        <Popover
          id={errorId}
          open={actionError !== null && !shownError.dismissed && !pending}
          onClose={dismissError}
          tone="error"
          role="alert"
          anchorRef={toggleRef}
        >
          {actionError}
        </Popover>
      </div>
    </div>
  );
}
