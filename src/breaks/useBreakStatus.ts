import { useCallback, useEffect, useRef, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { breakStatus, breaksErrorMessage } from "./api";
import { BREAKS_CHANGED, type BreakStatus } from "./types";

export type BreakStatusState =
  | { state: "loading" }
  | { state: "loaded"; status: BreakStatus }
  | { state: "error"; message: string; lastOkAt: number | null; retry: () => void };

/**
 * The break status, refetched on `breaks-changed`. Same pattern as
 * `useWorkTimer`: subscribe first, then load, and refetch when the webview
 * becomes visible or focused (it may sit hidden for hours).
 */
export function useBreakStatus(): BreakStatusState {
  const [value, setValue] = useState<BreakStatusState>({ state: "loading" });
  const issued = useRef(0);
  const applied = useRef(0);
  const lastOkAt = useRef<number | null>(null);
  // Bumped by retry to redo the subscribe and the load together.
  const [attempt, setAttempt] = useState(0);
  const retry = useCallback(() => setAttempt((a) => a + 1), []);

  const apply = useCallback((id: number, next: BreakStatusState) => {
    if (id < applied.current) return;
    applied.current = id;
    if (next.state === "loaded") lastOkAt.current = Date.now();
    setValue(next);
  }, []);

  const refresh = useCallback(async () => {
    const id = ++issued.current;
    try {
      apply(id, { state: "loaded", status: await breakStatus() });
    } catch (e) {
      apply(id, {
        state: "error",
        message: breaksErrorMessage(e),
        lastOkAt: lastOkAt.current,
        retry,
      });
    }
  }, [apply, retry]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    const onVisible = () => {
      if (document.visibilityState === "visible") void refresh();
    };
    const onFocus = () => void refresh();
    document.addEventListener("visibilitychange", onVisible);
    window.addEventListener("focus", onFocus);

    listen(BREAKS_CHANGED, () => {
      if (!cancelled) void refresh();
    })
      .then((fn) => {
        if (cancelled) {
          fn();
          return;
        }
        unlisten = fn;
        void refresh();
      })
      .catch((e) => {
        if (cancelled) return;
        apply(++issued.current, {
          state: "error",
          message: breaksErrorMessage(e),
          lastOkAt: lastOkAt.current,
          retry,
        });
      });

    return () => {
      cancelled = true;
      unlisten?.();
      document.removeEventListener("visibilitychange", onVisible);
      window.removeEventListener("focus", onFocus);
    };
  }, [refresh, apply, retry, attempt]);

  return value;
}
