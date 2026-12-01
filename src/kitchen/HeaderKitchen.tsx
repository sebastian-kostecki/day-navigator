// The header's visual gate: the real components in every timer × break state at
// four window widths. No Tauri: the contexts get invented values.
import { useEffect, useRef, useState } from "react";
import { BreakIndicator } from "../breaks/BreakIndicator";
import { BreakStatusContext } from "../breaks/breakStatusContext";
import type { BreakStatus } from "../breaks/types";
import type { BreakStatusState } from "../breaks/useBreakStatus";
import { AppHeader, Button, Popover, type PopoverProps } from "../components";
import { SettingsDialogContext, type SettingsDialogState } from "../settings/useSettingsDialog";
import type { WorkTimerStatus } from "../worktime/types";
import { WorkTimerContext, type TimerState, type WorkTimer } from "../worktime/useWorkTimer";
import { WorkTimerHeader } from "../worktime/WorkTimerHeader";
import "./HeaderKitchen.css";

const WIDTHS = [800, 1024, 1280, 1600];

/** Mirrors `VIEWS` in App.tsx; the longest label is active (the widest case). */
const ITEMS = [
  "Do zrobienia",
  "GitLab",
  "GitHub",
  "Moje zadania",
  "Czas pracy",
  "Źródła",
  "Poczta",
].map((label, i) => ({ id: label, label, key: String(i + 1), active: label === "Moje zadania" }));

const noop = () => {};

// Invented clock: 05:12:34 worked today.
const NOW_MS = Date.now();
const WORKED_MS = ((5 * 60 + 12) * 60 + 34) * 1000;
const DAY_MS = 24 * 60 * 60 * 1000;

function status(running: boolean): WorkTimerStatus {
  return {
    running: running ? { id: 1, startMs: NOW_MS - WORKED_MS } : null,
    todayClosedMs: running ? 0 : WORKED_MS,
    runningFromMs: running ? NOW_MS - WORKED_MS : null,
    dayStartMs: NOW_MS - DAY_MS,
    dayEndMs: NOW_MS + DAY_MS,
    monthDeviationMs: 0,
    asOfMs: NOW_MS,
  };
}

function workTimer(timer: TimerState, actionError: string | null = null): WorkTimer {
  const done = () => Promise.resolve(true);
  return { timer, nowMs: NOW_MS, busy: false, actionError, start: done, stop: done, retry: noop };
}

const stopped: TimerState = { state: "loaded", status: status(false) };
const running: TimerState = { state: "loaded", status: status(true) };

const TIMERS = {
  loading: workTimer({ state: "loading" }),
  error: workTimer({
    state: "error",
    message: "Dane aplikacji są chwilowo zajęte — spróbuj ponownie.",
    lastOkAt: NOW_MS - 5 * 60_000,
  }),
  stopped: workTimer(stopped),
  running: workTimer(running),
  // The question itself is local to WorkTimerHeader: "Otwórz pytania" clicks it open.
  questionStart: workTimer(stopped),
  questionStop: workTimer(running),
  // The longest message a failed action shows.
  actionError: workTimer(
    running,
    "Zegar systemowy wskazuje czas sprzed początku wpisu — STOP zadziała, gdy zegar go dogoni",
  ),
} satisfies Record<string, WorkTimer>;

function breakState(fields: Partial<BreakStatus> & Pick<BreakStatus, "phase">): BreakStatusState {
  return {
    state: "loaded",
    status: { canPostpone: false, postponeMinutes: 5, today: null, ...fields },
  };
}

const PAUSED_UNTIL_MS = new Date(NOW_MS).setHours(14, 30, 0, 0);

const BREAKS = {
  off: breakState({ phase: "off", offReason: "disabled" }),
  waiting: breakState({ phase: "waiting", nextKind: "micro", nextAtMs: NOW_MS + 45 * 60_000 }),
  waitingLong: breakState({ phase: "waiting", nextKind: "long", nextAtMs: NOW_MS + 120 * 60_000 }),
  paused: breakState({ phase: "paused", pausedUntilMs: PAUSED_UNTIL_MS }),
  pausedIndef: breakState({ phase: "paused" }),
  onBreak: breakState({ phase: "onBreak", kind: "micro" }),
} satisfies Record<string, BreakStatusState>;

const SETTINGS: SettingsDialogState = { open: null, openAt: noop, close: noop };

type TimerKey = keyof typeof TIMERS;
type BreakKey = keyof typeof BREAKS;

function Frame({ w, t, b }: { w: number; t: TimerKey; b: BreakKey }) {
  return (
    <figure className="dn-kitchen-figure">
      <figcaption className="meta dn-kitchen-caption">
        {w} · {t} · {b}
      </figcaption>
      <div className="dn-kitchen-frame" style={{ width: w }} data-w={w} data-t={t} data-b={b}>
        <WorkTimerContext value={TIMERS[t]}>
          <BreakStatusContext value={BREAKS[b]}>
            <SettingsDialogContext value={SETTINGS}>
              <AppHeader items={ITEMS} onSelect={noop}>
                <WorkTimerHeader />
                <BreakIndicator />
                <Button iconOnly icon="settings" aria-label="Ustawienia" />
              </AppHeader>
            </SettingsDialogContext>
          </BreakStatusContext>
        </WorkTimerContext>
      </div>
    </figure>
  );
}

/** One tone of `Popover`, standalone: its anchor toggles it. */
function PopoverSample({ tone, role }: Pick<PopoverProps, "tone" | "role">) {
  const [open, setOpen] = useState(true);
  const anchorRef = useRef<HTMLButtonElement>(null);
  return (
    <div className="dn-kitchen-anchor">
      <Button ref={anchorRef} aria-expanded={open} onClick={() => setOpen((v) => !v)}>
        Popover: {tone}
      </Button>
      <Popover
        open={open}
        onClose={() => setOpen(false)}
        tone={tone}
        role={role}
        align="start"
        anchorRef={anchorRef}
        aria-label={`Przykład: ${tone}`}
      >
        Przykładowa treść. Escape lub klik obok zamyka.
      </Popover>
    </div>
  );
}

/*
 * Open states for screenshots: action errors are open from the start; the two
 * toolbar buttons add the chip popovers and the questions through `click()`,
 * which closes nothing, and a real pointer on the toolbar is not "outside"
 * (see `HeaderKitchen`). So they work in any order; a question closes itself
 * after 6 s. Escape or a click elsewhere closes the bubbles (reload to get the
 * action errors back).
 */

function clickClosed(selector: string, wanted: (button: HTMLButtonElement) => boolean) {
  document.querySelectorAll<HTMLButtonElement>(selector).forEach((button) => {
    if (wanted(button) && button.getAttribute("aria-expanded") !== "true") button.click();
  });
}

/** Clicks START/STOP in every question frame. */
function openQuestions() {
  clickClosed(
    '.dn-kitchen-frame:is([data-t="questionStart"], [data-t="questionStop"]) .dn-timer button',
    (button) => button.textContent === "START" || button.textContent === "STOP",
  );
}

/** Clicks the chip in every counter error frame. */
function openErrors() {
  clickClosed('.dn-kitchen-frame[data-t="error"] .dn-timer-fault', () => true);
}

type FrameMeasure = {
  w: number;
  t: string;
  b: string;
  /** Rendered header height in px. */
  height: number;
  /** The bar row is wider than its box. */
  overflow: boolean;
};

type KitchenMeasure = {
  frames: FrameMeasure[];
  /** "n/total": frames whose header is one row high. */
  oneRow: string;
  overflowing: FrameMeasure[];
};

declare global {
  interface Window {
    measure: () => KitchenMeasure;
  }
}

function measure(): KitchenMeasure {
  const rowHeight = parseFloat(
    getComputedStyle(document.documentElement).getPropertyValue("--size-header"),
  );
  const frames = Array.from(
    document.querySelectorAll<HTMLElement>(".dn-kitchen-frame"),
    (frame) => {
      const header = frame.querySelector<HTMLElement>(".dn-header")!;
      const bar = frame.querySelector<HTMLElement>(".dn-header-bar") ?? header;
      return {
        w: Number(frame.dataset.w),
        t: frame.dataset.t!,
        b: frame.dataset.b!,
        height: header.getBoundingClientRect().height,
        overflow: bar.scrollWidth > bar.clientWidth,
      };
    },
  );
  // The bottom border and zoom rounding come on top of the row; a wrap adds far more.
  const oneRow = frames.filter((f) => f.height <= rowHeight + 2).length;
  return {
    frames,
    oneRow: `${oneRow}/${frames.length}`,
    overflowing: frames.filter((f) => f.overflow),
  };
}

window.measure = measure;

export function HeaderKitchen() {
  // Window capture runs before the popovers' document listener: using the
  // toolbar must not close what is already open.
  useEffect(() => {
    const keepOpen = (event: PointerEvent) => {
      if ((event.target as Element).closest(".dn-kitchen-toolbar")) event.stopPropagation();
    };
    window.addEventListener("pointerdown", keepOpen, true);
    return () => window.removeEventListener("pointerdown", keepOpen, true);
  }, []);

  return (
    <main className="dn-kitchen">
      <div className="dn-kitchen-toolbar">
        <Button onClick={openQuestions}>Otwórz pytania</Button>
        <Button onClick={openErrors}>Rozwiń błędy</Button>
        <span className="meta">Pomiar: window.measure() w konsoli.</span>
      </div>

      <section>
        <h2 className="panel-title">Popover</h2>
        <div className="dn-kitchen-popovers">
          <PopoverSample tone="neutral" />
          <PopoverSample tone="error" role="alert" />
        </div>
      </section>

      {WIDTHS.map((w) => (
        <section key={w}>
          <h2 className="panel-title">{w} px</h2>
          {(Object.keys(TIMERS) as TimerKey[]).map((t) =>
            (Object.keys(BREAKS) as BreakKey[]).map((b) => (
              <Frame key={`${t}-${b}`} w={w} t={t} b={b} />
            )),
          )}
        </section>
      ))}
    </main>
  );
}
