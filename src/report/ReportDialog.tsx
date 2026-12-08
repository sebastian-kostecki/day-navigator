import { useEffect, type ReactNode } from "react";
import {
  Button,
  Dialog,
  ErrorState,
  ItemRow,
  Notice,
  formatClock,
  plural,
  type FlagProps,
  type NoticeTone,
  type SourceKind,
} from "../components";
import { useSettingsDialog } from "../settings/useSettingsDialog";
import { shortRef } from "../todo/shortRef";
import { reportErrorKind, reportErrorMessage } from "./api";
import "./ReportDialog.css";
import type { ReportError, ReportRow, ReportRowStatus } from "./types";
import { useReport } from "./useReport";

const SOURCE: Record<ReportRow["source"], SourceKind> = { own: "my", gitlab: "gl", github: "gh" };

const STATUS: Record<ReportRowStatus, { text: string; tone: FlagProps["tone"] }> = {
  done: { text: "Zrobione", tone: "info" },
  closedInSource: { text: "Zamknięte w źródle", tone: "info" },
  open: { text: "W toku", tone: "change" },
};

/** Calm = nothing is wrong with the app: set something up, wait or try later. */
const SEND_TONE: Partial<Record<ReportError["kind"], NoticeTone>> = {
  NotConfigured: "calm",
  MailboxMissing: "calm",
  NoPassword: "calm",
  Connect: "calm",
  TryLater: "calm",
  Busy: "calm",
  Empty: "warn",
  StaleSelection: "warn",
};

type Props = {
  onClose: () => void;
  /** Shows the "Poczta" view. */
  onOpenMail: () => void;
};

function RowNote({ note }: { note: string | null }) {
  return note === null ? null : <p className="meta dn-report-note">{note}</p>;
}

function rowProps(row: ReportRow) {
  return {
    source: SOURCE[row.source],
    refId: row.reference === null ? undefined : shortRef(row.reference),
    title: <span title={row.reference ?? undefined}>{row.title}</span>,
  };
}

/** The preview of today's report and its send. Mounted per opening. */
export function ReportDialog({ onClose, onOpenMail }: Props) {
  const { load, send, nextRows, canSend, isToday, toggle, reload, submit } = useReport();
  const { openAt } = useSettingsDialog();
  const sending = send.state === "sending";
  const sent = send.state === "sent";

  // The view-switching digits would unmount the dialog with the view behind it.
  useEffect(() => {
    const swallowDigits = (event: KeyboardEvent) => {
      if (/^[1-9]$/.test(event.key)) event.preventDefault();
    };
    window.addEventListener("keydown", swallowDigits, true);
    return () => window.removeEventListener("keydown", swallowDigits, true);
  }, []);

  // A send in flight: closing now could not stop it, and would hide its outcome.
  const requestClose = () => {
    if (!sending) onClose();
  };

  const openReportSettings = () => {
    onClose();
    openAt("report");
  };

  const openMail = () => {
    onClose();
    onOpenMail();
  };

  /** Where the user can fix a failure, for the kinds that have such a place. */
  const fix = (error: unknown): { label: string; run: () => void } | null => {
    switch (reportErrorKind(error)) {
      case "NotConfigured":
      case "SettingsInvalid":
      case "MailboxMissing":
        return { label: "Otwórz ustawienia raportu", run: openReportSettings };
      case "NoPassword":
      case "MailInvalid":
        return { label: "Otwórz „Pocztę”", run: openMail };
      default:
        return null;
    }
  };

  let body: ReactNode;
  if (load.state === "loading") {
    body = <p className="dn-loading">Ładowanie…</p>;
  } else if (load.state === "error") {
    const action = fix(load.error);
    body =
      reportErrorKind(load.error) === "NotConfigured" ? (
        <Notice tone="calm" action={action?.label} onAction={action?.run}>
          {reportErrorMessage(load.error)}
        </Notice>
      ) : (
        <div className="dn-report">
          <ErrorState
            title="Podgląd raportu niedostępny"
            message={reportErrorMessage(load.error)}
            onRetry={reload}
            lastSuccess={`Ostatnie udane odświeżenie: ${
              load.lastOkAt === null ? "brak" : formatClock(load.lastOkAt)
            }`}
          />
          {action && <Button onClick={action.run}>{action.label}</Button>}
        </div>
      );
  } else {
    const { preview } = load;
    const count = preview.recipientsCount;
    body = (
      <div className="dn-report">
        <div>
          <p className="dn-report-subject">{preview.subject}</p>
          <p className="meta dn-report-meta">
            {count} {plural(count, "odbiorca", "odbiorców", "odbiorców")}
            {preview.lastSentAt !== null && !sent && ` · Wysłano dziś o ${preview.lastSentAt}`}
          </p>
        </div>

        <section>
          <h3 className="panel-title">Dziś</h3>
          {preview.rows.length === 0 ? (
            <p className="dn-empty">Na dzisiejszej liście nie ma pozycji do raportu.</p>
          ) : (
            preview.rows.map((row) => {
              const checked = isToday(row);
              const status = row.status !== "open" || checked ? STATUS[row.status] : null;
              return (
                <div key={row.todoId} className="dn-report-item">
                  <ItemRow
                    {...rowProps(row)}
                    id={`report-row-${row.todoId}`}
                    checked={checked}
                    onToggle={() => toggle(row)}
                    checkboxDisabled={sending || sent}
                    checkboxLabel={`W sekcji „Dziś”: ${row.title}`}
                    flag={status?.text}
                    flagTone={status?.tone}
                  />
                  <RowNote note={row.note} />
                </div>
              );
            })
          )}
        </section>

        <section>
          <h3 className="panel-title">Dalej</h3>
          {nextRows.length === 0 ? (
            <p className="dn-empty">Brak pozycji.</p>
          ) : (
            nextRows.map((row) => (
              <div key={row.todoId} className="dn-report-item">
                <ItemRow {...rowProps(row)} />
                <RowNote note={row.note} />
              </div>
            ))
          )}
        </section>

        {preview.footer !== "" && (
          <section>
            <h3 className="panel-title">Stopka</h3>
            <p className="dn-report-footer">{preview.footer}</p>
          </section>
        )}
      </div>
    );
  }

  let status: ReactNode = null;
  if (send.state === "sending") {
    status = (
      <p className="dn-loading dn-report-status" role="status">
        Wysyłam…
      </p>
    );
  } else if (send.state === "sent") {
    status = (
      <Notice tone="info" compact className="dn-report-status">
        Raport wysłany o {send.sentAt}.
      </Notice>
    );
  } else if (send.state === "failed") {
    const kind = reportErrorKind(send.error);
    const action = fix(send.error);
    status = (
      <Notice
        tone={(kind && SEND_TONE[kind]) ?? "error"}
        compact
        className="dn-report-status"
        action={action?.label}
        onAction={action?.run}
      >
        {reportErrorMessage(send.error)}
      </Notice>
    );
  }

  return (
    <Dialog
      open
      onClose={requestClose}
      title="Raport dnia"
      footer={
        <>
          {status}
          <Button disabled={sending} onClick={requestClose}>
            Zamknij
          </Button>
          {!sent && (
            <Button variant="primary" disabled={sending || !canSend} onClick={() => void submit()}>
              Wyślij
            </Button>
          )}
        </>
      }
    >
      {body}
    </Dialog>
  );
}
