import { useState } from "react";
import { Button, Field, Notice, Panel, Segmented, formatHm, type Stat } from "../components";
import { BreaksToday } from "../breaks/BreaksToday";
import { ErrorState } from "../components/ErrorState";
import { workTimeErrorMessage } from "./api";
import { DaysTable } from "./DaysTable";
import { formatClock, formatMonth } from "./format";
import { MonthCopyButton } from "./MonthCopyButton";
import { MonthReport } from "./MonthReport";
import { RemindersPanel } from "./RemindersPanel";
import type { DayMark } from "./types";
import { todayTotalMs } from "./total";
import { EntriesPanel } from "./WorkTimeEntries";
import { WeekSummary } from "./WeekSummary";
import { useDayOffToggle } from "./useDayOffToggle";
import { useMonthReport } from "./useMonthReport";
import { useWorkEntries } from "./useWorkEntries";
import { useWorkTimer, type TimerState } from "./useWorkTimer";
import "./WorkTime.css";

const DAY_MARK_OPTIONS = [
  { value: "workday", label: "roboczy" },
  { value: "halfDayOff", label: "pół dnia wolnego" },
  { value: "dayOff", label: "wolny" },
];

function pad(n: number): string {
  return String(n).padStart(2, "0");
}

function dateKey(d: Date): string {
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** The local calendar date (never UTC). */
function localToday(): string {
  return dateKey(new Date());
}

function shiftDay(day: string, delta: number): string {
  const [y, m, d] = day.split("-").map(Number);
  return dateKey(new Date(y, m - 1, d + delta));
}

/** Today when the target month is the current one, else the target's 1st. */
function shiftMonth(day: string, delta: number): string {
  const [y, m] = day.split("-").map(Number);
  const first = dateKey(new Date(y, m - 1 + delta, 1));
  const today = localToday();
  return first.slice(0, 7) === today.slice(0, 7) ? today : first;
}

/** Today's total from the timer status, live while the counter runs (see `total.ts`). */
function todayStat(timer: TimerState, nowMs: number): Stat {
  if (timer.state === "loading") return { label: "Dziś", value: "…", sub: "wczytywanie" };
  if (timer.state === "error") {
    return { label: "Dziś", value: "—", sub: "licznik niedostępny", tone: "muted" };
  }
  const { status } = timer;
  return {
    label: "Dziś",
    value: formatHm(todayTotalMs(status, nowMs)),
    sub:
      status.running === null
        ? "licznik zatrzymany"
        : `start ${formatClock(status.running.startMs)} · trwa`,
  };
}

function HowCounted({ dailyNormMs }: { dailyNormMs: number | null }) {
  // The UI does not know the default: until the report loads it names the setting only.
  const norm =
    dailyNormMs === null ? "norma dzienna z settings.json („workTime”)" : formatHm(dailyNormMs);
  return (
    <Panel title="Jak liczę">
      <div className="wt-how body">
        <p>
          Norma = {norm} × dni robocze: poniedziałek–piątek minus święta państwowe i dni oznaczone
          ręcznie jako wolne (urlop); dzień oznaczony jako pół dnia wolnego ma połowę normy dziennej
          i liczy się jako dzień roboczy. Normę dzienną ustawia „dailyNormHours” w settings.json
          („workTime”); jedna wartość działa wstecz, więc zmiana przelicza wszystkie miesiące, także
          zamknięte. Kalendarz świąt można wyłączyć w tym samym bloku. Za święto w sobotę pracodawca
          wyznacza inny dzień wolny — oznacz go ręcznie.
        </p>
        <p>
          Odchylenie w bieżącym miesiącu to przepracowany czas minus norma za dni robocze do dziś
          włącznie: gdy dziś jest dniem roboczym, jego norma ({norm}) liczy się od rana. W
          zamkniętym miesiącu to przepracowany czas minus cała norma.
        </p>
        <p>
          W tabeli dni odchylenie dnia to przepracowany czas minus norma dnia ({norm} w dzień
          roboczy, połowa w pół dnia wolnego, 0 h w dzień wolny, w święto i w weekend), a odchylenia
          dni do dziś sumują się do odchylenia miesiąca.
        </p>
        <p>
          Średnio / dzień: czas brakujący do normy miesiąca podzielony na dni robocze po dziś,
          zaokrąglony w górę do minuty; to czas na pełny dzień roboczy, a pół dnia wolnego liczy się
          jako połowa dnia. Wpis przez północ liczy się w każdym dniu po kawałku.
        </p>
      </div>
    </Panel>
  );
}

export default function WorkTimeView() {
  const [day, setDay] = useState(localToday);
  const { entries, add, update, remove, setDayMark, dayMark, dayMarkBusy, busyIds, retry } =
    useWorkEntries(day);
  const { report, retry: retryReport } = useMonthReport(day);
  const dayOffToggle = useDayOffToggle(report);
  // One tick for the whole app: the entries list also follows the shared timer.
  // While the timer is unavailable (e.g. its status read fails on the month
  // report) a running entry here stops too, until the header's retry or focus.
  const { timer, nowMs } = useWorkTimer();
  // A refusal belongs to the day it happened on.
  const [dayOffError, setDayOffError] = useState<{ day: string; message: string } | null>(null);

  async function changeDayMark(mark: DayMark) {
    setDayOffError(null);
    const err = await setDayMark(mark);
    if (err) setDayOffError({ day, message: workTimeErrorMessage(err) });
  }

  function changeDay(value: string) {
    if (value) setDay(value);
  }

  const month = day.slice(0, 7);

  let daysBody: React.ReactNode;
  if (report.state === "loading") {
    daysBody = <p className="dn-loading wt-panel-body">Ładowanie…</p>;
  } else if (report.state === "error") {
    daysBody = (
      <div className="wt-panel-body">
        <ErrorState
          title="Nie udało się wczytać dni miesiąca"
          message={report.message}
          lastSuccess={
            report.lastOkAt === null ? undefined : `ostatnio OK ${formatClock(report.lastOkAt)}`
          }
          onRetry={retryReport}
        />
      </div>
    );
  } else {
    daysBody = (
      <>
        <DaysTable
          report={report.report}
          today={localToday()}
          liveTodayMs={timer.state === "loaded" ? todayTotalMs(timer.status, nowMs) : null}
          onPickDay={setDay}
          dayOff={dayOffToggle}
        />
        {dayOffToggle.error && (
          <div className="wt-panel-body">
            <Notice tone="error" compact>
              {`${dayOffToggle.error.day.slice(8, 10)}.${dayOffToggle.error.day.slice(5, 7)}: ${dayOffToggle.error.message}`}
            </Notice>
          </div>
        )}
      </>
    );
  }

  const dayOffControl =
    entries.state === "loaded" &&
    (entries.data.dayKind === "workday" ||
      entries.data.dayKind === "halfDayOff" ||
      entries.data.dayKind === "dayOff") ? (
      <div className="wt-day-off">
        <Segmented
          label="Dzień"
          options={DAY_MARK_OPTIONS}
          value={dayMark}
          disabled={dayMarkBusy}
          onChange={(v) => void changeDayMark(v as DayMark)}
        />
        {dayOffError?.day === day && (
          <Notice tone="error" compact>
            {dayOffError.message}
          </Notice>
        )}
      </div>
    ) : null;

  return (
    <main className="container">
      <div className="dn-view-head">
        <h1>Czas pracy</h1>
        <div className="wt-month-switch">
          <Button
            variant="quiet"
            size="sm"
            iconOnly
            icon="chevron-left"
            aria-label="Poprzedni miesiąc"
            onClick={() => setDay(shiftMonth(day, -1))}
          />
          <span className="code wt-month-name" aria-live="polite">
            {formatMonth(month)}
          </span>
          <Button
            variant="quiet"
            size="sm"
            iconOnly
            icon="chevron-right"
            aria-label="Następny miesiąc"
            onClick={() => setDay(shiftMonth(day, 1))}
          />
        </div>
        <span className="dn-spacer" />
        <MonthCopyButton month={month} enabled={report.state === "loaded"} />
      </div>
      <MonthReport state={report} today={todayStat(timer, nowMs)} onRetry={retryReport} />
      <BreaksToday />
      <div className="dn-columns">
        <div className="dn-col-main wt-stack">
          <Panel title="Wybrany dzień">
            <div className="wt-controls">
              <div className="wt-picker">
                <Button
                  variant="quiet"
                  iconOnly
                  icon="chevron-left"
                  aria-label="Poprzedni dzień"
                  onClick={() => setDay(shiftDay(day, -1))}
                />
                <Field
                  label="Dzień"
                  type="date"
                  value={day}
                  onChange={(e) => changeDay(e.currentTarget.value)}
                />
                <Button
                  variant="quiet"
                  iconOnly
                  icon="chevron-right"
                  aria-label="Następny dzień"
                  onClick={() => setDay(shiftDay(day, 1))}
                />
              </div>
              {dayOffControl}
            </div>
          </Panel>
          <WeekSummary onPickDay={setDay} />
          <Panel title="Dni miesiąca" meta={formatMonth(month)}>
            {daysBody}
          </Panel>
          <HowCounted dailyNormMs={report.state === "loaded" ? report.report.dailyNormMs : null} />
        </div>
        <div className="dn-col-side wt-stack">
          <EntriesPanel
            day={day}
            isToday={day === localToday()}
            entries={entries}
            nowMs={nowMs}
            busyIds={busyIds}
            add={add}
            update={update}
            remove={remove}
            retry={retry}
          />
          <RemindersPanel />
        </div>
      </div>
    </main>
  );
}
