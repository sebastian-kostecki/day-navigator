import type { SectionErrors } from "../fieldErrors";
import type { BreaksForm } from "../types";
import { SwitchSetting, TextSetting } from "./controls";

/** Mirrors the defaults and ranges of `settings/breaks.rs`. */
const MICRO_EVERY = { min: 1, max: 120, fallback: 20 };
const LONG_EVERY = { min: 2, max: 10, fallback: 3 };

/** The number typed, or the default while the field is empty or not valid. */
function numberOr(input: string, { min, max, fallback }: typeof MICRO_EVERY): number {
  const text = input.trim();
  if (!/^\d+$/.test(text)) return fallback;
  const n = Number(text);
  return n >= min && n <= max ? n : fallback;
}

const NUMBERS = [
  { key: "microEveryMinutes", label: "Mikroprzerwa co (min)", placeholder: "20" },
  { key: "microSeconds", label: "Długość mikroprzerwy (s)", placeholder: "20" },
  { key: "longEvery", label: "Co która przerwa jest długa", placeholder: "3" },
  { key: "longMinutes", label: "Długość długiej przerwy (min)", placeholder: "5" },
  { key: "postponeMinutes", label: "Odłożenie o (min)", placeholder: "5" },
] as const;

type Props = {
  form: BreaksForm;
  onChange: (form: BreaksForm) => void;
  errors: SectionErrors;
};

export function BreaksSection({ form, onChange, errors }: Props) {
  const rhythm =
    numberOr(form.microEveryMinutes, MICRO_EVERY) * numberOr(form.longEvery, LONG_EVERY);
  return (
    <>
      <SwitchSetting
        label="Przerwy włączone"
        hint="Okno przerwy pojawia się, gdy licznik pracy biegnie."
        checked={form.enabled}
        onChange={(enabled) => onChange({ ...form, enabled })}
        error={errors.field("breaks.enabled")}
      />
      {NUMBERS.map(({ key, label, placeholder }) => (
        <TextSetting
          key={key}
          label={label}
          value={form[key]}
          onChange={(value) => onChange({ ...form, [key]: value })}
          error={errors.field(`breaks.${key}`)}
          placeholder={placeholder}
          inputMode="numeric"
          disabled={!form.enabled}
        />
      ))}
      <SwitchSetting
        label="Powiadomienie 10 s przed przerwą"
        checked={form.headsUp}
        onChange={(headsUp) => onChange({ ...form, headsUp })}
        error={errors.field("breaks.headsUp")}
      />
      <p className="meta dn-settings-hint">Długa przerwa co {rhythm} min</p>
    </>
  );
}
