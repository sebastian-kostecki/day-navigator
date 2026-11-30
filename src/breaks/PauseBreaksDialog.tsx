import { useState } from "react";
import { Button, Dialog, Notice } from "../components";
import { breaksErrorMessage, pauseBreaks, resumeBreaks } from "./api";
import type { PauseMinutes } from "./types";
import "./PauseBreaksDialog.css";

const LENGTHS: { minutes: PauseMinutes; label: string }[] = [
  { minutes: 30, label: "Wstrzymaj na 30 min" },
  { minutes: 60, label: "Wstrzymaj na 1 h" },
  { minutes: 120, label: "Wstrzymaj na 2 h" },
];

type Props = {
  open: boolean;
  onClose: () => void;
  paused: boolean;
  onOpenSettings: () => void;
};

/** Pause or resume the breaks; the status itself arrives through `breaks-changed`. */
export function PauseBreaksDialog({ open, onClose, paused, onOpenSettings }: Props) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const run = async (action: () => Promise<unknown>) => {
    setBusy(true);
    setError(null);
    try {
      await action();
      onClose();
    } catch (e) {
      setError(breaksErrorMessage(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Przerwy"
      footer={
        <>
          <Button onClick={onOpenSettings}>Ustawienia przerw</Button>
          <Button variant="quiet" onClick={onClose}>
            Zamknij
          </Button>
        </>
      }
    >
      <div className="dn-pause-actions">
        {LENGTHS.map(({ minutes, label }) => (
          <Button
            key={minutes}
            disabled={busy}
            onClick={() => void run(() => pauseBreaks(minutes))}
          >
            {label}
          </Button>
        ))}
        {paused && (
          <Button variant="primary" disabled={busy} onClick={() => void run(resumeBreaks)}>
            Wznów
          </Button>
        )}
      </div>
      {error && (
        <Notice tone="error" compact>
          {error}
        </Notice>
      )}
    </Dialog>
  );
}
