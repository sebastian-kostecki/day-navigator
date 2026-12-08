import { useId } from "react";
import { Field, Notice } from "../../components";
import type { SectionErrors } from "../fieldErrors";
import type { MailboxOption, ReportForm, SmtpSecurity } from "../types";
import { ListSetting, TextSetting } from "./controls";

const RECIPIENTS_MAX = 20;

type Props = {
  form: ReportForm;
  onChange: (form: ReportForm) => void;
  errors: SectionErrors;
  /** The saved "Poczta" mailboxes. */
  mailboxes: MailboxOption[];
  onOpenMail: () => void;
};

const SECURITY: { value: SmtpSecurity; label: string }[] = [
  { value: "starttls", label: "STARTTLS (zwykle port 587)" },
  { value: "tls", label: "TLS od początku (zwykle port 465)" },
];

/** A mailbox is the pair of host and username, compared ignoring case. */
function mailboxKey(host: string, username: string): string {
  return host || username ? JSON.stringify([host.toLowerCase(), username.toLowerCase()]) : "";
}

function ErrorNote({ id, error }: { id: string; error: string | undefined }) {
  return error ? (
    <div id={id}>
      <Notice tone="error" compact role={null}>
        {error}
      </Notice>
    </div>
  ) : null;
}

export function ReportSection({ form, onChange, errors, mailboxes, onOpenMail }: Props) {
  const mailboxErrorId = useId();
  const securityErrorId = useId();
  const footerErrorId = useId();
  const mailboxError = errors.field("report.mailbox");
  const securityError = errors.field("report.security");
  const footerError = errors.field("report.footer");

  const selected = mailboxKey(form.mailboxHost, form.mailboxUsername);
  const options = mailboxes.map((m) => ({
    value: mailboxKey(m.host, m.username),
    label: m.label ? `${m.label} (${m.username})` : `${m.username} (${m.host})`,
  }));
  // A saved choice that is no longer in "Poczta" stays visible until changed.
  if (selected && !options.some((o) => o.value === selected)) {
    options.push({
      value: selected,
      label: `${form.mailboxUsername} (${form.mailboxHost}) — brak w „Poczcie”`,
    });
  }

  const choices = [{ value: "", label: "— wybierz —" }, ...options];

  const chooseMailbox = (value: string) => {
    if (value === selected) return;
    const found = mailboxes.find((m) => mailboxKey(m.host, m.username) === value);
    onChange({ ...form, mailboxHost: found?.host ?? "", mailboxUsername: found?.username ?? "" });
  };

  return (
    <>
      {mailboxes.length === 0 && (
        <Notice tone="info" compact action="Otwórz „Pocztę”" onAction={onOpenMail}>
          Raport wysyłany jest ze skrzynki z „Poczty”, a nie ma tam żadnej zapisanej. Dodaj ją i
          zapisz.
        </Notice>
      )}
      {options.length > 0 && (
        <div className="dn-settings-field">
          <Field
            label="Skrzynka nadawcy"
            options={choices}
            value={selected}
            onChange={(e) => chooseMailbox(e.currentTarget.value)}
            aria-invalid={mailboxError ? true : undefined}
            aria-describedby={mailboxError ? mailboxErrorId : undefined}
          />
          <ErrorNote id={mailboxErrorId} error={mailboxError} />
        </div>
      )}
      {options.length === 0 && <ErrorNote id={mailboxErrorId} error={mailboxError} />}
      <TextSetting
        label="Serwer SMTP"
        value={form.smtpHost}
        onChange={(smtpHost) => onChange({ ...form, smtpHost })}
        error={errors.field("report.smtpHost")}
        placeholder="smtp.example.com"
      />
      <TextSetting
        label="Port SMTP"
        value={form.smtpPort}
        onChange={(smtpPort) => onChange({ ...form, smtpPort })}
        error={errors.field("report.smtpPort")}
        placeholder="587"
        inputMode="numeric"
      />
      <div className="dn-settings-field">
        <Field
          label="Zabezpieczenie"
          options={SECURITY}
          value={form.security}
          onChange={(e) => onChange({ ...form, security: e.currentTarget.value as SmtpSecurity })}
          aria-invalid={securityError ? true : undefined}
          aria-describedby={securityError ? securityErrorId : undefined}
        />
        <ErrorNote id={securityErrorId} error={securityError} />
      </div>
      <TextSetting
        label="Adres nadawcy (opcjonalnie)"
        value={form.from}
        onChange={(from) => onChange({ ...form, from })}
        error={errors.field("report.from")}
        placeholder={form.mailboxUsername || "nazwa użytkownika skrzynki"}
      />
      <ListSetting
        label="Odbiorcy"
        values={form.recipients}
        onChange={(recipients) => onChange({ ...form, recipients })}
        errors={errors.list("report.recipients", form.recipients.length)}
        max={RECIPIENTS_MAX}
        placeholder="adres@example.com"
      />
      <TextSetting
        label="Temat"
        value={form.subject}
        onChange={(subject) => onChange({ ...form, subject })}
        error={errors.field("report.subject")}
        placeholder="Raport: {date}"
      />
      <div className="dn-settings-field">
        <Field
          label="Stopka (zwykły tekst)"
          multiline
          rows={4}
          value={form.footer}
          onChange={(e) => onChange({ ...form, footer: e.currentTarget.value })}
          aria-invalid={footerError ? true : undefined}
          aria-describedby={footerError ? footerErrorId : undefined}
          spellCheck={false}
        />
        <ErrorNote id={footerErrorId} error={footerError} />
      </div>
      <p className="meta dn-settings-hint">
        {"{date}"} w temacie to data raportu. Hasło to to samo, które skrzynka ma w „Poczcie”.
        Wyczyszczone pola (bez skrzynki, serwera, portu i odbiorców) oznaczają brak konfiguracji.
      </p>
    </>
  );
}
