import type { ReactNode } from "react";
import { BreakStatusContext } from "./breakStatusContext";
import { useBreakStatus } from "./useBreakStatus";

/** Runs the break status subscription once and shares it with the header and the views. */
export function BreakStatusProvider({ children }: { children: ReactNode }) {
  const value = useBreakStatus();
  return <BreakStatusContext value={value}>{children}</BreakStatusContext>;
}
