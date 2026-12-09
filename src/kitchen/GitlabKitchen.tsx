// The GitLab table's visual gate: the real `GitlabTable` on invented rows, in
// iframes of fixed window widths. No Tauri: the context and the row actions are
// stubs.
import { useEffect } from "react";
import { Panel } from "../components";
import { GitlabTable, type RowActions, type TableRow } from "../gitlab/GitlabView";
import type { GitlabItem, GitlabLabel } from "../gitlab/types";
import { busyKey } from "../gitlab/useGitlab";
import { GitlabListViewContext, type GitlabListView } from "../gitlab/useGitlabListView";
import { EMPTY_SELECTION } from "../gitlab/viewFilter";
import { gitlabKey } from "../todo/keys";
import type { TodoItem } from "../todo/types";
import type { TodoPicks } from "../todo/useTodoPicks";
import "./GitlabKitchen.css";

const WIDTHS = [800, 900, 901, 1000, 1280];

const noop = () => {};
const done = () => Promise.resolve();

// Invented clock: today 15:00, so the relative times do not depend on when the page is opened.
const NOW_MS = new Date().setHours(15, 0, 0, 0);
const MINUTE = 60_000;
const HOUR = 60 * MINUTE;
const DAY = 24 * HOUR;

function ago(ms: number): string {
  return new Date(NOW_MS - ms).toISOString();
}

const BUG: GitlabLabel = { name: "bug", color: "#d9534f", textColor: "#ffffff" };
const BACKEND: GitlabLabel = { name: "backend", color: "#428bca", textColor: "#ffffff" };
const DOCS: GitlabLabel = { name: "dokumentacja", color: null, textColor: null };
const DOING: GitlabLabel = { name: "status::w toku", color: "#5cb85c", textColor: "#ffffff" };
const PRIORITY: GitlabLabel = { name: "priorytet::wysoki", color: "#f0ad4e", textColor: "#1f1f1f" };
const TEAM: GitlabLabel = { name: "zespół::platforma", color: "#6699cc", textColor: "#ffffff" };
const FRONTEND: GitlabLabel = { name: "frontend", color: "#8e44ad", textColor: "#ffffff" };
const DEBT: GitlabLabel = { name: "dług techniczny", color: "#7f8c8d", textColor: "#ffffff" };

/** `reference` is the part after `acme/`: `billing#101` or `portal!12`. */
function item(id: number, reference: string, title: string, more: Partial<GitlabItem> = {}) {
  const kind = reference.includes("!") ? "mergeRequest" : "issue";
  const [path, nr] = reference.split(/[#!]/);
  const section = kind === "mergeRequest" ? "merge_requests" : "issues";
  const full: GitlabItem = {
    kind,
    id,
    reference: `acme/${reference}`,
    title,
    webUrl: `https://gitlab.example.invalid/acme/${path}/-/${section}/${nr}`,
    updatedAt: ago(12 * MINUTE),
    labels: [BACKEND],
    draft: false,
    changed: null,
    milestone: null,
    isNew: false,
    hiddenAtMs: null,
    reviewRequested: false,
    ...more,
  };
  return full;
}

// The two title rows `measure()` checks by their number.
const SHORT_NR = "#101";
const LONG_NR = "#102";

const ALL_FLAGS = item(104, "portal!104", "Nowy formularz kontaktowy z walidacją pól", {
  isNew: true,
  changed: "comment",
  draft: true,
  reviewRequested: true,
  updatedAt: ago(2 * HOUR),
  labels: [FRONTEND, DOING],
});

const LONG_WORD = item(
  103,
  "billing#103",
  "Wyjątek InvoiceReconciliationSchedulerConfigurationRegistryBootstrapperFactoryProviderResolver przy starcie",
  { updatedAt: ago(3 * DAY), labels: [BUG] },
);

const CHANGED = item(105, "portal#105", "Uporządkuj stare przekierowania po zmianie adresów", {
  changed: "status",
  updatedAt: ago(8 * DAY),
  labels: [DOING],
});

const ASSIGNED: TableRow[] = [
  { item: item(101, "billing#101", "Popraw literówkę", { labels: [BUG] }) },
  {
    item: item(
      102,
      "billing#102",
      "Eksport faktur do arkusza gubi polskie znaki w nazwach kontrahentów, gdy raport obejmuje więcej niż jeden miesiąc, a użytkownik wybierze sortowanie malejące według kwoty brutto i waluty",
      { updatedAt: ago(2 * HOUR), labels: [BUG, BACKEND] },
    ),
  },
  { item: LONG_WORD },
  { item: ALL_FLAGS, reviewTag: true },
  { item: CHANGED },
  {
    item: item(106, "portal!106", "Zmiana bez odnośnika do GitLaba", {
      webUrl: null,
      updatedAt: ago(3 * DAY),
    }),
  },
  {
    item: item(107, "billing#107", "Przegląd zgłoszeń z wieloma etykietami", {
      labels: [BUG, BACKEND, FRONTEND, DOCS, DEBT, DOING, PRIORITY, TEAM],
    }),
  },
  {
    item: item(108, "billing#108", "Zadanie bez etykiet", { labels: [], updatedAt: ago(8 * DAY) }),
  },
  {
    item: item(
      109,
      "platform/shared-services/billing-integrations-and-reporting-gateway#109",
      "Zgłoszenie z projektu o długiej ścieżce",
      { updatedAt: ago(2 * HOUR) },
    ),
  },
  {
    item: item(110, "portal#110", "Ukryte zgłoszenie czeka na zmianę statusu", {
      hiddenAtMs: NOW_MS - 3 * DAY,
      updatedAt: ago(3 * DAY),
      labels: [DOCS],
    }),
    hidden: true,
  },
];

const REVIEW: TableRow[] = [
  {
    item: item(201, "portal!201", "Przenieś konfigurację logowania do jednego modułu", {
      reviewRequested: true,
      isNew: true,
      labels: [BACKEND, PRIORITY],
    }),
  },
  {
    item: item(202, "billing!202", "Dodaj testy zaokrągleń kwot", {
      reviewRequested: true,
      updatedAt: ago(2 * HOUR),
      labels: [],
    }),
  },
];

const CLOSED: TableRow[] = [
  {
    item: item(301, "billing#301", "Zamknięte zgłoszenie o terminach płatności", {
      labels: [DOING, BUG],
    }),
    at: ago(2 * HOUR),
  },
  {
    item: item(302, "portal!302", "Scalona poprawka układu strony pomocy", { labels: [FRONTEND] }),
    at: ago(3 * DAY),
  },
];

const SELECTION: GitlabListView = {
  kind: "all",
  setKind: noop,
  showHidden: true,
  setShowHidden: noop,
  selection: EMPTY_SELECTION,
  toggle: noop,
  clear: noop,
};

/** The one item already on the "Do zrobienia" list: the row with all the flags. */
const ON_LIST: TodoItem = {
  id: 1,
  pickedOn: "2026-01-02",
  carriedOver: false,
  ticked: false,
  pickedAt: "2026-01-02T09:00:00",
  entry: {
    kind: "gitlab",
    itemKind: ALL_FLAGS.kind,
    reference: ALL_FLAGS.reference,
    title: ALL_FLAGS.title,
    webUrl: ALL_FLAGS.webUrl,
    closedInSource: false,
    linked: false,
  },
};

const TODO: TodoPicks = {
  load: { state: "loading" },
  reloadError: null,
  retry: noop,
  refresh: done,
  lastSuccessAt: null,
  ready: true,
  find: (key) => (key === gitlabKey(ALL_FLAGS.kind, ALL_FLAGS.reference) ? ON_LIST : undefined),
  buttonDisabled: false,
  buttonHint: undefined,
  atLimit: false,
  limit: 5,
  limitError: null,
  busy: false,
  notice: null,
  addGitlab: done,
  addGithub: done,
  remove: done,
};

const ACTIONS: RowActions = {
  todo: TODO,
  // The changed row shows "OK" and "ukryj" disabled.
  busy: new Set([busyKey(LONG_WORD.kind, LONG_WORD.id), busyKey(CHANGED.kind, CHANGED.id)]),
  hide: noop,
  unhide: noop,
  dismiss: noop,
  openNote: noop,
};

/** The disabled "Do zrobienia" button: the list is not loaded. A table of its own, as the stub covers every row. */
const TODO_OFF: RowActions = {
  ...ACTIONS,
  todo: {
    ...TODO,
    ready: false,
    buttonDisabled: true,
    buttonHint: "Lista Do zrobienia niewczytana",
  },
};

const DISABLED: TableRow[] = [
  { item: item(401, "billing#401", "Przycisk „Do zrobienia” czeka na wczytanie listy") },
];

/** The content of one iframe: the tables as the view lays them out, then the empty panel. */
export function GitlabKitchenFrame() {
  // Same origin: the frame sizes its own iframe to its content.
  useEffect(() => {
    const frame = window.frameElement as HTMLElement | null;
    if (!frame) return;
    const root = document.documentElement;
    const observer = new ResizeObserver(() => {
      const scrollbar = window.innerWidth < root.scrollWidth ? 20 : 0;
      frame.style.height = `${Math.ceil(root.getBoundingClientRect().height) + scrollbar}px`;
    });
    observer.observe(document.body);
    return () => observer.disconnect();
  }, []);

  return (
    <GitlabListViewContext value={SELECTION}>
      <main className="container">
        <div className="gitlab-lists">
          <Panel>
            <GitlabTable
              label="Przypisane z GitLaba"
              rows={ASSIGNED}
              now={NOW_MS}
              actions={ACTIONS}
              openNote={noop}
            />
          </Panel>
          <Panel title="Do review" meta={REVIEW.length}>
            <GitlabTable
              label="Do review z GitLaba"
              rows={REVIEW}
              now={NOW_MS}
              actions={ACTIONS}
              openNote={noop}
            />
          </Panel>
          <Panel title="Zamknięte (ostatnie 7 dni)" meta={CLOSED.length}>
            <GitlabTable
              label="Zamknięte w GitLabie"
              rows={CLOSED}
              now={NOW_MS}
              whenHeader="Zamknięte"
              openNote={noop}
            />
          </Panel>
          <Panel title="Przycisk „Do zrobienia” wyłączony" meta={DISABLED.length}>
            <GitlabTable
              label="Wyłączone Do zrobienia"
              rows={DISABLED}
              now={NOW_MS}
              actions={TODO_OFF}
              openNote={noop}
            />
          </Panel>
          <Panel>
            <p className="dn-empty">Brak przypisanych zgłoszeń i merge requestów.</p>
          </Panel>
        </div>
      </main>
    </GitlabListViewContext>
  );
}

type RowMeasure = {
  /** Table label and item number. */
  row: string;
  nr: string;
  /** Title text height in 20 px lines. */
  lines: number;
  /** Visible width of the title text, clipped by its box. */
  textWidth: number;
  truncated: boolean;
  /** The title text or an ancestor in its cell carries `title`. */
  hasTitle: boolean;
  /** Every flag and the hidden date are inside the title cell. */
  flagsFit: boolean;
  /** The first label chip takes space; true for a row without labels. */
  labelsShown: boolean;
};

type WidthMeasure = {
  titleCell: number | null;
  titleText: number | null;
  rows: RowMeasure[];
  /** Largest spread of the left edge among the number, project and date cells that are shown. */
  xSpread: number | null;
  /** The same per column; null for a column that is not shown. */
  xSpreadByColumn: { nr: number | null; project: number | null; when: number | null };
  baselineSpread: number | null;
  hScroll: boolean;
  minActionWidth: number | null;
  headers: { columnheader: number | null; cell: number | null };
  summary: { pass: boolean; failed: string[] };
};

const round = (n: number) => Math.round(n * 10) / 10;
const min = (values: number[]) => (values.length > 0 ? round(Math.min(...values)) : null);
const spread = (values: number[]) =>
  values.length > 0 ? round(Math.max(...values) - Math.min(...values)) : null;

/** Rendered at all (`display: none` has no boxes). */
function isShown(el: Element): boolean {
  return el.getClientRects().length > 0;
}

function textRects(node: Node): DOMRect[] {
  const range = node.ownerDocument!.createRange();
  range.selectNodeContents(node);
  return Array.from(range.getClientRects()).filter((r) => r.width > 0 && r.height > 0);
}

/** The widest part of the element's text that its own box lets through. */
function visibleTextWidth(el: Element): number {
  const box = el.getBoundingClientRect();
  const widths = textRects(el)
    .filter((r) => r.bottom > box.top + 1 && r.top < box.bottom - 1)
    .map((r) => Math.max(0, Math.min(r.right, box.right) - Math.max(r.left, box.left)));
  return round(Math.max(0, ...widths));
}

/** Bottom edge of the first line of text in the element; null when nothing is shown. */
function textBottom(el: Element | null): number | null {
  if (!el || !isShown(el)) return null;
  const walker = el.ownerDocument.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    if (!node.textContent?.trim()) continue;
    const rect = textRects(node)[0];
    if (rect) return rect.bottom;
  }
  return null;
}

function measureRow(row: Element): RowMeasure {
  const nr = row.querySelector(".gitlab-col-nr")?.textContent ?? "";
  const label = row.closest('[role="table"]')?.getAttribute("aria-label") ?? "";
  const cell = row.querySelector(".gitlab-col-title")!;
  const text =
    cell.querySelector(".gitlab-title-text") ??
    cell.querySelector(":scope > button, :scope > span:first-child")!;
  const cellBox = cell.getBoundingClientRect();
  const titled = text.closest("[title]");
  const chip = row.querySelector(".gitlab-col-labels .dn-label-chip");
  return {
    row: `${label} ${nr}`,
    nr,
    lines: Math.round(text.getBoundingClientRect().height / 20),
    textWidth: visibleTextWidth(text),
    truncated: text.scrollWidth > text.clientWidth || text.scrollHeight > text.clientHeight + 1,
    hasTitle: titled !== null && cell.contains(titled),
    flagsFit: Array.from(cell.querySelectorAll(".dn-flag, .gitlab-hidden-at")).every((flag) => {
      const box = flag.getBoundingClientRect();
      return (
        box.left >= cellBox.left - 0.5 &&
        box.right <= cellBox.right + 0.5 &&
        box.top >= cellBox.top - 0.5 &&
        box.bottom <= cellBox.bottom + 0.5
      );
    }),
    labelsShown: chip === null || chip.getBoundingClientRect().width > 0,
  };
}

function measureFrame(doc: Document): Omit<WidthMeasure, "summary"> {
  const all = (parent: ParentNode, selector: string) =>
    Array.from(parent.querySelectorAll(selector));
  const rows = all(doc, ".gitlab-table .dn-table-body");
  const titleRows = rows.map(measureRow);

  const columnSpread = (name: string) =>
    spread(
      rows
        .map((row) => row.querySelector(`.gitlab-col-${name}`))
        .filter((cell) => cell !== null && isShown(cell))
        .map((cell) => cell!.getBoundingClientRect().left),
    );
  const xSpreadByColumn = {
    nr: columnSpread("nr"),
    project: columnSpread("project"),
    when: columnSpread("when"),
  };
  const xSpreads = Object.values(xSpreadByColumn).filter((n) => n !== null);

  const baselineSpreads = rows.flatMap((row) => {
    const bottoms = [
      row.querySelector(".gitlab-col-nr"),
      row.querySelector(".gitlab-col-project"),
      row.querySelector(".gitlab-col-when"),
      row.querySelector(".gitlab-col-labels .dn-label-chip"),
    ]
      .map(textBottom)
      .filter((n) => n !== null);
    return bottoms.length > 1 ? [Math.max(...bottoms) - Math.min(...bottoms)] : [];
  });

  // `display: none` also leaves the accessibility tree; a visually hidden header does not.
  const exposed = (parent: Element, role: string) =>
    all(parent, `:scope > [role="${role}"]`).filter(
      (el) => doc.defaultView!.getComputedStyle(el).display !== "none",
    ).length;

  const root = doc.documentElement;
  return {
    titleCell: min(
      all(doc, ".dn-table-body .gitlab-col-title").map((c) => c.getBoundingClientRect().width),
    ),
    titleText: min(titleRows.map((r) => r.textWidth)),
    rows: titleRows,
    xSpread: xSpreads.length > 0 ? Math.max(...xSpreads) : null,
    xSpreadByColumn,
    baselineSpread: baselineSpreads.length > 0 ? round(Math.max(...baselineSpreads)) : null,
    hScroll: root.scrollWidth > root.clientWidth,
    minActionWidth: min(
      all(doc, ".dn-table-body .gitlab-col-actions button")
        .filter(isShown)
        .map((b) => b.getBoundingClientRect().width),
    ),
    headers: {
      columnheader: min(
        all(doc, ".gitlab-table .dn-table-head").map((r) => exposed(r, "columnheader")),
      ),
      cell: min(rows.map((r) => exposed(r, "cell"))),
    },
  };
}

/** The gate's thresholds (AGENTS.md, Frontend Conventions): `summary.pass` in every frame. */
function judge(
  m: Omit<WidthMeasure, "summary">,
  previousTitleCell: number | null,
): WidthMeasure["summary"] {
  const long = m.rows.find((r) => r.nr === LONG_NR);
  const short = m.rows.find((r) => r.nr === SHORT_NR);
  const columns = Object.values(m.xSpreadByColumn);
  const checks: [string, boolean][] = [
    ["titleCell >= 450", m.titleCell !== null && m.titleCell >= 450],
    [
      "titleCell grows with width",
      previousTitleCell === null || (m.titleCell !== null && m.titleCell > previousTitleCell),
    ],
    ["no title with 0 px of text", m.rows.every((r) => r.textWidth > 0)],
    ["long title: 2 lines and title", long !== undefined && long.lines === 2 && long.hasTitle],
    ["short title: 1 line", short !== undefined && short.lines === 1],
    ["every title in 1 or 2 lines", m.rows.every((r) => r.lines >= 1 && r.lines <= 2)],
    ["every cut title has title", m.rows.every((r) => !r.truncated || r.hasTitle)],
    ["label chips shown", m.rows.every((r) => r.labelsShown)],
    ["flags fit", m.rows.every((r) => r.flagsFit)],
    ["xSpread <= 0.5", columns.every((n) => n !== null && n <= 0.5)],
    ["baselineSpread <= 1", m.baselineSpread !== null && m.baselineSpread <= 1],
    ["no horizontal scroll", !m.hScroll],
    ["minActionWidth = 40", m.minActionWidth !== null && Math.abs(m.minActionWidth - 40) <= 0.5],
    ["headers 7/7", m.headers.columnheader === 7 && m.headers.cell === 7],
  ];
  const failed = checks.filter(([, ok]) => !ok).map(([name]) => name);
  return { pass: failed.length === 0, failed };
}

/** Reads the iframes' documents (same origin); call it once they have loaded. */
function measure(): Record<string, WidthMeasure> {
  const result: Record<string, WidthMeasure> = {};
  let previousTitleCell: number | null = null;
  for (const w of WIDTHS) {
    const frame = document.querySelector<HTMLIFrameElement>(`iframe[data-w="${w}"]`);
    const doc = frame?.contentDocument;
    if (!frame || !doc?.querySelector(".gitlab-table .dn-table-body")) {
      throw new Error(`The ${w} px frame has not loaded yet`);
    }
    // A frame not yet sized to its content has a vertical scrollbar that eats width.
    frame.style.height = `${Math.ceil(doc.documentElement.getBoundingClientRect().height) + 20}px`;
    const m = measureFrame(doc);
    result[w] = { ...m, summary: judge(m, previousTitleCell) };
    previousTitleCell = m.titleCell;
  }
  return result;
}

/** The outer page: one iframe per window width. */
export function GitlabKitchen() {
  // `Object.assign`: the header kitchen already types `window.measure` its own way.
  useEffect(() => {
    Object.assign(window, { measure });
  }, []);

  return (
    <main className="dn-kitchen-gitlab">
      <span className="meta">Pomiar: window.measure() w konsoli, po załadowaniu ramek.</span>
      <span className="meta">
        Stany w każdej ramce: default, disabled (wiersz w trakcie akcji i wyłączony przycisk „Do
        zrobienia”) oraz empty. Hover i focus-visible sprawdź ręcznie (mysz; Tab po tytule,
        projekcie, etykiecie i akcjach). Error i loading: N/A, bo to stany widoku (ErrorState,
        dn-loading), a nie wiersza.
      </span>
      {WIDTHS.map((w) => (
        <figure key={w} className="dn-kitchen-gitlab-figure">
          <figcaption className="meta dn-kitchen-gitlab-caption">{w} px</figcaption>
          <iframe
            className="dn-kitchen-gitlab-frame"
            title={`Tabele GitLaba przy ${w} px`}
            src="kitchen-gitlab.html?frame"
            width={w}
            data-w={w}
          />
        </figure>
      ))}
    </main>
  );
}
