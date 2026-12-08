import { useCallback, useEffect, useRef, useState } from "react";
import { reportErrorKind, reportPreview, sendReport } from "./api";
import type { ReportPreview, ReportRow } from "./types";

export type ReportLoad =
  | { state: "loading" }
  | { state: "error"; error: unknown; lastOkAt: number | null }
  | { state: "loaded"; preview: ReportPreview };

export type ReportSend =
  | { state: "idle" }
  | { state: "sending" }
  | { state: "failed"; error: unknown }
  | { state: "sent"; sentAt: string };

/** The preview, the "Dziś" selection (in memory only) and the send. */
export function useReport() {
  const [load, setLoad] = useState<ReportLoad>({ state: "loading" });
  const [send, setSend] = useState<ReportSend>({ state: "idle" });
  // Only the user's own choices, so they survive a reload of the preview.
  const [choices, setChoices] = useState<ReadonlyMap<number, boolean>>(new Map());
  // Bumped to load the preview again.
  const [attempt, setAttempt] = useState(0);
  const lastOkAt = useRef<number | null>(null);
  const inFlight = useRef(false);

  useEffect(() => {
    let cancelled = false;
    reportPreview().then(
      (preview) => {
        if (cancelled) return;
        lastOkAt.current = Date.now();
        setLoad({ state: "loaded", preview });
      },
      (error: unknown) => {
        if (!cancelled) setLoad({ state: "error", error, lastOkAt: lastOkAt.current });
      },
    );
    return () => {
      cancelled = true;
    };
  }, [attempt]);

  const reload = useCallback(() => {
    setLoad({ state: "loading" });
    setAttempt((n) => n + 1);
  }, []);

  /** Whether a row is in "Dziś": finished rows are unless the user says otherwise. */
  const isToday = (row: ReportRow) => choices.get(row.todoId) ?? row.status !== "open";

  const toggle = (row: ReportRow) => {
    const next = !isToday(row);
    setChoices((current) => new Map(current).set(row.todoId, next));
  };

  const rows = load.state === "loaded" ? load.preview.rows : [];
  const todayIds = rows.filter(isToday).map((r) => r.todoId);
  const nextRows = rows.filter((r) => r.status === "open");
  const canSend = load.state === "loaded" && (todayIds.length > 0 || nextRows.length > 0);

  const submit = async () => {
    if (load.state !== "loaded" || !canSend || inFlight.current) return;
    inFlight.current = true;
    setSend({ state: "sending" });
    try {
      const { sentAt } = await sendReport({
        todayIds,
        previewToken: load.preview.previewToken,
      });
      setSend({ state: "sent", sentAt });
    } catch (error) {
      setSend({ state: "failed", error });
      if (reportErrorKind(error) === "StaleSelection") reload();
    } finally {
      inFlight.current = false;
    }
  };

  return { load, send, nextRows, canSend, isToday, toggle, reload, submit };
}
