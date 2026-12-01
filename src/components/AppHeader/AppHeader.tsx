import type { ReactNode } from "react";
import "./AppHeader.css";

export type AppHeaderProps = {
  /** key: the shortcut shown before the label ("1"…"7"), also set as aria-keyshortcuts. */
  items: { id: string; label: string; active: boolean; key?: string }[];
  onSelect: (id: string) => void;
  /** Right-hand slot: the work-time counter, the break indicator and settings. */
  children?: ReactNode;
};

export function AppHeader({ items, onSelect, children }: AppHeaderProps) {
  return (
    <header className="dn-header">
      <div className="dn-header-bar">
        <span className="brand dn-header-brand">DAY/NAV</span>
        <nav className="dn-nav" aria-label="Widoki">
          {items.map((item) => (
            <button
              key={item.id}
              type="button"
              className={`dn-nav-item${item.active ? " is-active" : ""}`}
              aria-current={item.active ? "page" : undefined}
              aria-keyshortcuts={item.key}
              aria-label={item.label}
              title={item.label}
              data-view={item.id}
              onClick={() => onSelect(item.id)}
            >
              {item.key ? (
                <>
                  <span className="dn-nav-key kbd" aria-hidden="true">
                    {item.key}
                  </span>
                  {/* Takes the label's place on a narrower bar. */}
                  <span className="dn-nav-digit code" aria-hidden="true">
                    {item.key}
                  </span>
                </>
              ) : null}
              <span className="dn-nav-label">{item.label}</span>
            </button>
          ))}
        </nav>
        {children}
      </div>
    </header>
  );
}
