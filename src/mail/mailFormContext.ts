import { createContext, useContext } from "react";
import type { MailFormState } from "./useMail";

export const MailFormContext = createContext<MailFormState | null>(null);

export function useMailForm(): MailFormState {
  const value = useContext(MailFormContext);
  if (value === null) throw new Error("useMailForm needs a MailFormProvider");
  return value;
}
