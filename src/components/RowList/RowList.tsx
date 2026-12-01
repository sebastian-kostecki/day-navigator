import { useEffect, useRef, type ReactNode } from "react";
import { Button } from "../Button/Button";
import { Notice } from "../Notice/Notice";
import "./RowList.css";

export type RowListProps<T> = {
  /** Heading of the list, and its accessible name. */
  label: string;
  rows: T[];
  onChange: (rows: T[]) => void;
  /** Stable identity of a row: it survives edits and moves. */
  rowKey: (row: T) => string | number;
  /** The inputs of one row; `change` replaces that row. */
  renderRow: (row: T, change: (next: T) => void, index: number) => ReactNode;
  /** Names one row in the buttons: "Reguła 2". */
  rowName: string;
  newRow: () => T;
  addLabel: string;
  /** Shown instead of the rows when there are none. */
  empty: string;
  rowError?: (row: T) => string | undefined;
  /** About the list as a whole. */
  error?: string;
};

type Action = "up" | "down" | "remove";

/**
 * An ordered list of structured rows: add, remove and move up or down. The
 * order is the caller's data; nothing here sorts or checks it.
 */
export function RowList<T>({
  label,
  rows,
  onChange,
  rowKey,
  renderRow,
  rowName,
  newRow,
  addLabel,
  empty,
  rowError,
  error,
}: RowListProps<T>) {
  const listRef = useRef<HTMLDivElement>(null);
  // Where the focus goes after the next render: a moved node loses it.
  const focusNext = useRef<string | null>(null);

  useEffect(() => {
    const target = focusNext.current;
    if (target === null) return;
    focusNext.current = null;
    listRef.current?.querySelector<HTMLButtonElement>(`[data-focus="${target}"]`)?.focus();
  });

  function move(index: number, action: Exclude<Action, "remove">) {
    const to = action === "up" ? index - 1 : index + 1;
    if (to < 0 || to >= rows.length) return;
    const next = [...rows];
    [next[index], next[to]] = [next[to], next[index]];
    focusNext.current = `${action}-${rowKey(rows[index])}`;
    onChange(next);
  }

  function remove(index: number) {
    // The button goes away with its row.
    focusNext.current = "add";
    onChange(rows.filter((_, i) => i !== index));
  }

  return (
    <div className="dn-rowlist" ref={listRef}>
      <span className="label-caps">{label}</span>
      {error && (
        <Notice tone="error" compact role={null}>
          {error}
        </Notice>
      )}
      {rows.length === 0 ? (
        <p className="dn-rowlist-empty meta">{empty}</p>
      ) : (
        <ol className="dn-rowlist-rows" aria-label={label}>
          {rows.map((row, i) => {
            const key = rowKey(row);
            const message = rowError?.(row);
            const name = `${rowName} ${i + 1}`;
            return (
              <li
                key={key}
                className={message ? "dn-rowlist-row is-error" : "dn-rowlist-row"}
                aria-label={name}
              >
                <div className="dn-rowlist-line">
                  <div className="dn-rowlist-content">
                    {renderRow(
                      row,
                      (next) => onChange(rows.map((r, j) => (j === i ? next : r))),
                      i,
                    )}
                  </div>
                  <div className="dn-rowlist-tools">
                    <Button
                      variant="quiet"
                      size="sm"
                      data-focus={`up-${key}`}
                      aria-label={`${name}: w górę`}
                      aria-disabled={i === 0 || undefined}
                      onClick={() => move(i, "up")}
                    >
                      W górę
                    </Button>
                    <Button
                      variant="quiet"
                      size="sm"
                      data-focus={`down-${key}`}
                      aria-label={`${name}: w dół`}
                      aria-disabled={i === rows.length - 1 || undefined}
                      onClick={() => move(i, "down")}
                    >
                      W dół
                    </Button>
                    <Button
                      variant="quiet"
                      size="sm"
                      aria-label={`${name}: usuń`}
                      onClick={() => remove(i)}
                    >
                      Usuń
                    </Button>
                  </div>
                </div>
                {message && (
                  <Notice tone="error" compact role={null}>
                    {message}
                  </Notice>
                )}
              </li>
            );
          })}
        </ol>
      )}
      <div>
        <Button
          variant="dashed"
          size="sm"
          icon="plus"
          data-focus="add"
          onClick={() => onChange([...rows, newRow()])}
        >
          {addLabel}
        </Button>
      </div>
    </div>
  );
}
