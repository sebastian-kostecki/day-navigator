import type { ReactNode } from "react";
import { MailFormContext } from "./mailFormContext";
import { useMailDraft } from "./useMail";

/** Holds the "Poczta" draft above the views, so switching views does not drop it. */
export function MailFormProvider({ children }: { children: ReactNode }) {
  const value = useMailDraft();
  return <MailFormContext value={value}>{children}</MailFormContext>;
}
