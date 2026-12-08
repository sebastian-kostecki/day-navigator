import { useEffect, useState, type ReactNode } from "react";
import { Button, Dialog, ErrorState, Notice, Tabs, formatClock } from "../components";
import { openSettingsErrorMessage, openSettingsFile } from "./api";
import { sectionErrors } from "./fieldErrors";
import { AutostartSection } from "./sections/AutostartSection";
import { BreaksSection } from "./sections/BreaksSection";
import { GithubSection } from "./sections/GithubSection";
import { GitlabSection } from "./sections/GitlabSection";
import { IssueNotesSection } from "./sections/IssueNotesSection";
import { NoticesSection } from "./sections/NoticesSection";
import { RemindersSection } from "./sections/RemindersSection";
import { ReportSection } from "./sections/ReportSection";
import { SectionShell } from "./sections/SectionShell";
import { TodoSection } from "./sections/TodoSection";
import { WorkTimeSection } from "./sections/WorkTimeSection";
import type { SectionForms, DialogSectionId } from "./types";
import { SECTION_IDS, isDirty, useSettings } from "./useSettings";
import { useSettingsDialog } from "./useSettingsDialog";
import "./SettingsDialog.css";

const LABELS: Record<DialogSectionId, string> = {
  gitlab: "GitLab",
  github: "GitHub",
  todo: "Do zrobienia",
  workTime: "Czas pracy",
  reminders: "Przypomnienia",
  notices: "Powiadomienia",
  autostart: "Autostart",
  breaks: "Przerwy",
  issueNotes: "Notatki",
  report: "Raport",
};

const PANEL_ID = "settings-panel";
const TAB_PREFIX = "settings-tab";

type Props = {
  /** Shows the "Poczta" view behind the dialog. */
  onOpenMail: () => void;
};

/** Mounted per opening, so drafts and late answers go away with the dialog. */
function SettingsScreen({ active, onOpenMail }: Props & { active: DialogSectionId }) {
  const { openAt, close } = useSettingsDialog();
  const { data, retry, edit, save, reload, cancelReplace } = useSettings();
  const [closeRequested, setCloseRequested] = useState(false);
  const [openError, setOpenError] = useState<string | null>(null);

  const dirty = data.state === "data" ? SECTION_IDS.filter((id) => isDirty(data.sections[id])) : [];
  const confirmingClose = closeRequested && dirty.length > 0;
  // A save or reload in flight: closing now could not discard it, and would hide its outcome.
  const busy = data.state === "data" && SECTION_IDS.some((id) => data.sections[id].pending);

  useEffect(() => {
    if (closeRequested && dirty.length === 0) close();
  }, [closeRequested, dirty.length, close]);

  const requestClose = () => {
    if (busy) return;
    // Text still in a list input is added on blur, so it counts as an edit.
    if (document.activeElement instanceof HTMLInputElement) document.activeElement.blur();
    setCloseRequested(true);
  };

  // The dialog still asks first when there are unsaved changes.
  const openMail = () => {
    onOpenMail();
    requestClose();
  };

  const openFile = () => {
    setOpenError(null);
    openSettingsFile().catch((e: unknown) => setOpenError(openSettingsErrorMessage(e)));
  };

  let body: ReactNode;
  if (data.state === "loading") {
    body = <p className="dn-loading">Ładowanie…</p>;
  } else if (data.state === "error") {
    body = (
      <ErrorState
        title="Nie udało się wczytać ustawień"
        message={data.message}
        lastSuccess={
          data.lastOkAt === null ? undefined : `ostatnio OK ${formatClock(data.lastOkAt)}`
        }
        onRetry={retry}
      />
    );
  } else {
    const { sections } = data;
    // Going on with the form withdraws a pending "close?", so it cannot close under the user.
    const change = <K extends DialogSectionId>(id: K, form: SectionForms[K]) => {
      setCloseRequested(false);
      edit(id, form);
    };
    const shell = <K extends DialogSectionId>(id: K) => ({
      id,
      section: sections[id],
      hidden: id !== active,
      busy,
      onSave: (replaceInvalid: boolean) => {
        setCloseRequested(false);
        void save(id, replaceInvalid);
      },
      onReload: () => {
        setCloseRequested(false);
        void reload(id);
      },
      onCancelReplace: () => cancelReplace(id),
    });
    const errors = (id: DialogSectionId) => sectionErrors(sections[id].fieldErrors);

    body = (
      <div className="dn-settings">
        {data.file === "missing" && (
          <Notice tone="info" compact>
            Brak pliku — zostanie utworzony przy zapisie.
          </Notice>
        )}
        <Tabs
          label="Sekcje ustawień"
          tabs={SECTION_IDS.map((id) => ({
            value: id,
            label: dirty.includes(id) ? `${LABELS[id]} •` : LABELS[id],
          }))}
          value={active}
          onChange={openAt}
          panelId={PANEL_ID}
          idPrefix={TAB_PREFIX}
        />
        <div
          id={PANEL_ID}
          className="dn-settings-panel"
          role="tabpanel"
          aria-labelledby={`${TAB_PREFIX}-${active}`}
        >
          {/* All stay mounted: text not yet added to a list survives a tab switch. */}
          <SectionShell {...shell("gitlab")}>
            <GitlabSection
              form={sections.gitlab.form}
              onChange={(form) => change("gitlab", form)}
              errors={errors("gitlab")}
            />
          </SectionShell>
          <SectionShell {...shell("github")}>
            <GithubSection
              form={sections.github.form}
              onChange={(form) => change("github", form)}
              errors={errors("github")}
            />
          </SectionShell>
          <SectionShell {...shell("todo")}>
            <TodoSection
              form={sections.todo.form}
              onChange={(form) => change("todo", form)}
              errors={errors("todo")}
            />
          </SectionShell>
          <SectionShell {...shell("workTime")}>
            <WorkTimeSection
              form={sections.workTime.form}
              onChange={(form) => change("workTime", form)}
              errors={errors("workTime")}
            />
          </SectionShell>
          <SectionShell {...shell("reminders")}>
            <RemindersSection
              form={sections.reminders.form}
              onChange={(form) => change("reminders", form)}
              errors={errors("reminders")}
            />
          </SectionShell>
          <SectionShell {...shell("notices")}>
            <NoticesSection
              form={sections.notices.form}
              onChange={(form) => change("notices", form)}
              errors={errors("notices")}
            />
          </SectionShell>
          <SectionShell {...shell("autostart")}>
            <AutostartSection
              form={sections.autostart.form}
              onChange={(form) => change("autostart", form)}
              errors={errors("autostart")}
              status={sections.autostart.status}
            />
          </SectionShell>
          <SectionShell {...shell("breaks")}>
            <BreaksSection
              form={sections.breaks.form}
              onChange={(form) => change("breaks", form)}
              errors={errors("breaks")}
            />
          </SectionShell>
          <SectionShell {...shell("issueNotes")}>
            <IssueNotesSection
              form={sections.issueNotes.form}
              onChange={(form) => change("issueNotes", form)}
              errors={errors("issueNotes")}
            />
          </SectionShell>
          <SectionShell {...shell("report")}>
            <ReportSection
              form={sections.report.form}
              onChange={(form) => change("report", form)}
              errors={errors("report")}
              mailboxes={data.mailboxOptions}
              onOpenMail={openMail}
            />
          </SectionShell>
        </div>
      </div>
    );
  }

  const footer = confirmingClose ? (
    <>
      <Notice tone="warn" compact role="alert">
        Niezapisane zmiany w: {dirty.map((id) => LABELS[id]).join(", ")}
      </Notice>
      {/* Keyed, so "Wróć" mounts anew and takes the focus. */}
      <Button key="discard" onClick={close}>
        Zamknij bez zapisu
      </Button>
      <Button key="back" autoFocus onClick={() => setCloseRequested(false)}>
        Wróć
      </Button>
    </>
  ) : (
    <>
      {openError && (
        <Notice tone="error" compact>
          {openError}
        </Notice>
      )}
      <Button
        key="open"
        variant="quiet"
        icon="external"
        title="Otwórz settings.json w domyślnym edytorze"
        onClick={openFile}
      >
        Otwórz settings.json
      </Button>
      <Button key="close" disabled={busy} onClick={requestClose}>
        Zamknij
      </Button>
    </>
  );

  return (
    <Dialog open onClose={requestClose} title="Ustawienia" footer={footer}>
      {body}
    </Dialog>
  );
}

export function SettingsDialog({ onOpenMail }: Props) {
  const { open } = useSettingsDialog();
  return open === null ? null : <SettingsScreen active={open} onOpenMail={onOpenMail} />;
}
