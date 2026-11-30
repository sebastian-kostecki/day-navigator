import type { SectionErrors } from "../fieldErrors";
import type { IssueNotesForm } from "../types";
import { TextSetting } from "./controls";

type Props = {
  form: IssueNotesForm;
  onChange: (form: IssueNotesForm) => void;
  errors: SectionErrors;
};

export function IssueNotesSection({ form, onChange, errors }: Props) {
  return (
    <>
      <TextSetting
        label="Folder notatek zgłoszeń"
        value={form.folder}
        onChange={(folder) => onChange({ ...form, folder })}
        error={errors.field("issueNotes.folder")}
        placeholder="C:\Notatki\Zgłoszenia"
      />
      <TextSetting
        label="Wzór nazwy pliku"
        value={form.fileName}
        onChange={(fileName) => onChange({ ...form, fileName })}
        error={errors.field("issueNotes.fileName")}
        placeholder="{iid} {title}"
      />
      <p className="meta dn-settings-hint">
        W nazwie możesz użyć {"{iid}"}, {"{project}"} i {"{title}"}; wymagane jest {"{iid}"} albo{" "}
        {"{title}"}. Zalecany jest {"{iid}"}, bo tytuły zgłoszeń się zmieniają. Rozszerzenie .md
        aplikacja dopisuje sama. Oba pola puste oznaczają brak konfiguracji.
      </p>
    </>
  );
}
