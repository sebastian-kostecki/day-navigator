// Mirrors the serde output of src-tauri/src/settings/commands.rs and
// src-tauri/src/settings/sections.rs.

import type { SourceStatus } from "../health/types";

export type SectionId =
  | "gitlab"
  | "github"
  | "todo"
  | "workTime"
  | "reminders"
  | "notices"
  | "autostart"
  | "breaks"
  | "issueNotes"
  | "mail"
  | "report";

/** A section of the settings dialog; `mail` is edited only from "Poczta". */
export type DialogSectionId = Exclude<SectionId, "mail">;

export type DimensionForm = {
  include: string[];
  exclude: string[];
};

export type FilterForm = {
  projects: DimensionForm;
  labels: DimensionForm;
  milestones: DimensionForm;
  /** Empty is off. */
  closedDays: string;
};

export type GitlabForm = {
  /** Empty is "not configured". */
  host: string;
  user: string;
  refreshMinutes: string;
  filter: FilterForm;
};

export type GithubForm = {
  /** Empty is "not configured". */
  repos: string[];
  refreshMinutes: string;
};

export type TodoForm = { limit: string };

export type WorkTimeForm = {
  holidays: boolean;
  /** Hours; `,` or `.` as the decimal mark. */
  dailyNormHours: string;
};

export type RemindersForm = {
  longRunningOn: boolean;
  longRunningHours: string;
  notRunningAfterOn: boolean;
  /** `HH:MM`. */
  notRunningAfter: string;
};

export type NoticesForm = {
  newAssignments: boolean;
  sourceProblems: boolean;
  daySummary: boolean;
};

export type AutostartForm = { enabled: boolean };

/** Both empty is "not configured". */
export type IssueNotesForm = { folder: string; fileName: string };

/** Numbers as typed; empty is the default. */
export type BreaksForm = {
  enabled: boolean;
  microEveryMinutes: string;
  microSeconds: string;
  longEvery: string;
  longMinutes: string;
  postponeMinutes: string;
  headsUp: boolean;
};

export type DeleteRuleForm = {
  from: string;
  /** Empty is "whatever the age". */
  olderThanDays: string;
};

export type MoveRuleForm = { from: string; folder: string };

export type MailboxForm = {
  label: string;
  host: string;
  /** Empty is the default (993). */
  port: string;
  username: string;
  enabled: boolean;
  /** Empty is the server's own Trash folder. */
  trashFolder: string;
  /** In the order they are tried. */
  deleteRules: DeleteRuleForm[];
  moveRules: MoveRuleForm[];
};

/** No mailboxes is "not configured". */
export type MailForm = { mailboxes: MailboxForm[] };

export type SmtpSecurity = "tls" | "starttls";

/** Everything empty (the subject may keep its default) is "not configured". */
export type ReportForm = {
  mailboxHost: string;
  mailboxUsername: string;
  smtpHost: string;
  smtpPort: string;
  security: SmtpSecurity;
  /** Empty is the mailbox username. */
  from: string;
  recipients: string[];
  /** May hold `{date}`. */
  subject: string;
  /** Plain text. */
  footer: string;
};

/** A saved "Poczta" mailbox the report can be sent from. */
export type MailboxOption = { host: string; username: string; label: string };

/** Payload of the `settings-changed` event. */
export type SettingsChanged = { section: SectionId };

/** The form of each section. */
export type SectionForms = {
  gitlab: GitlabForm;
  github: GithubForm;
  todo: TodoForm;
  workTime: WorkTimeForm;
  reminders: RemindersForm;
  notices: NoticesForm;
  autostart: AutostartForm;
  breaks: BreaksForm;
  issueNotes: IssueNotesForm;
  mail: MailForm;
  report: ReportForm;
};

export type SectionView<F> = {
  /** Current values; the defaults where a block is absent or invalid. */
  form: F;
  /** Keys of the blocks that are invalid on disk. */
  invalidBlocks: string[];
  /** Opaque, per block key; sent back with a save. */
  fingerprints: Record<string, string>;
};

export type ReportSectionView = SectionView<ReportForm> & {
  /** Of the saved `mail` block. */
  mailboxOptions: MailboxOption[];
};

export type FileState = "present" | "missing";

export type SettingsView = {
  file: FileState;
  sections: { [K in SectionId]: SectionView<SectionForms[K]> } & { report: ReportSectionView };
};

/** `section` is the tag, `form` the content. */
export type SectionInput = {
  [K in SectionId]: { section: K; form: SectionForms[K] };
}[SectionId];

export type SaveRequest = {
  section: SectionInput;
  fingerprints: Record<string, string>;
  replaceInvalid: boolean;
};

export type SaveResult = {
  view: SettingsView;
  /** Set for an `autostart` save only. */
  autostart: SourceStatus | null;
};

/**
 * One bad field: `field` is a JSON key path, `index` the list position. `path`
 * places a field of nested lists, outer to inner (`mail`: mailbox, rule).
 */
export type FieldError = {
  field: string;
  index: number | null;
  path?: number[];
  message: string;
};

export type SettingsViewError =
  { kind: "ConfigDirUnresolved" } | { kind: "FileInvalid" } | { kind: "Io" };

export type SaveSettingsError =
  | { kind: "ConfigDirUnresolved" }
  | { kind: "ConfigDirMissing" }
  | { kind: "FileInvalid" }
  | { kind: "Conflict"; detail: { blocks: string[] } }
  | { kind: "InvalidOnDisk"; detail: { blocks: string[] } }
  | { kind: "Invalid"; detail: { fields: FieldError[] } }
  | { kind: "Io" };

/** Mirrors `settings_file::OpenSettingsError`. */
export type OpenSettingsError =
  { kind: "ConfigDirUnresolved" } | { kind: "Missing" } | { kind: "OpenFailed" };
