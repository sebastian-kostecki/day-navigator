import { createContext, use } from "react";
import type { BreakStatusState } from "./useBreakStatus";

export const BreakStatusContext = createContext<BreakStatusState | null>(null);

/** The main window's one break status subscription; needs a `BreakStatusProvider` above it. */
export function useBreakStatusContext(): BreakStatusState {
  const value = use(BreakStatusContext);
  if (value === null) {
    throw new Error("useBreakStatusContext must be used inside a BreakStatusProvider");
  }
  return value;
}
