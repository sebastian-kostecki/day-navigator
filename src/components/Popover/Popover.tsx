import { useEffect, useRef, type ReactNode, type RefObject } from "react";
import "./Popover.css";

export type PopoverProps = {
  open: boolean;
  /** Asked to close (Escape, pointer down outside). It stays open until `open` turns false. */
  onClose: () => void;
  tone?: "neutral" | "error";
  /** "alert" announces an error as it appears. */
  role?: "group" | "alert";
  /** For the anchor's aria-controls. */
  id?: string;
  "aria-labelledby"?: string;
  "aria-label"?: string;
  /** Which edge of the positioned ancestor the bubble lines up with. */
  align?: "end" | "start";
  /** Clicks on the anchor do not count as "outside": the anchor decides itself. */
  anchorRef?: RefObject<HTMLElement | null>;
  children?: ReactNode;
};

/**
 * The one non-modal bubble, under its anchor: wrap anchor and popover in one
 * `position: relative` element. Focus is left to the caller.
 */
export function Popover({
  open,
  onClose,
  tone = "neutral",
  role = "group",
  align = "end",
  anchorRef,
  children,
  ...rest
}: PopoverProps) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.defaultPrevented) return;
      // Escape inside a dialog belongs to it, unless the bubble is in there too.
      const dialog = event.target instanceof Element ? event.target.closest("dialog[open]") : null;
      if (dialog && !dialog.contains(ref.current)) return;
      onClose();
    };
    const onPointerDown = (event: PointerEvent) => {
      const target = event.target as Node;
      if (ref.current?.contains(target) || anchorRef?.current?.contains(target)) return;
      onClose();
    };
    window.addEventListener("keydown", onKeyDown);
    // Capture: a handler that stops propagation must not keep the bubble open.
    document.addEventListener("pointerdown", onPointerDown, true);
    return () => {
      window.removeEventListener("keydown", onKeyDown);
      document.removeEventListener("pointerdown", onPointerDown, true);
    };
  }, [open, onClose, anchorRef]);

  if (!open) return null;

  return (
    <div ref={ref} className={`dn-popover dn-popover-${tone} is-${align}`} role={role} {...rest}>
      {children}
    </div>
  );
}
