import { useMemo } from "react";
import {
  Button,
  Chip,
  DataTable,
  DataTableCell,
  DataTableRow,
  Flag,
  LabelChip,
  MultiSelect,
  Notice,
  Panel,
  RELATIVE_TICK_MS,
  Segmented,
  SourceChip,
  SourceState,
  formatAge,
  formatAgo,
  formatDay,
  plural,
  retryText,
  useNow,
} from "../components";
import { ErrorState } from "../components/ErrorState";
import { gitlabKey } from "../todo/keys";
import { TodoAddButton } from "../todo/TodoAddButton";
import { TodoPicksNotices } from "../todo/TodoPicksNotices";
import { useSettingsDialog } from "../settings/useSettingsDialog";
import { useTodoPicks, type TodoPicks } from "../todo/useTodoPicks";
import { openGitlabItem } from "./api";
import { GitlabFilterBar } from "./GitlabFilterBar";
import type { ChangeReason, ClosedSection, GitlabItem, GitlabSnapshot, ItemKind } from "./types";
import { busyKey, useGitlab } from "./useGitlab";
import { useGitlabListView, type KindFilter } from "./useGitlabListView";
import {
  isSelectionActive,
  matchesView,
  splitReference,
  viewOptions,
  type ViewDimension,
  type ViewSelection,
} from "./viewFilter";
import "./GitlabView.css";

function formatUpdated(iso: string): string {
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString("pl-PL");
}

/** Today: "12 min temu" / "2 godz. temu"; older: "1 dzień", "3 dni", "tydz.". */
function formatChange(iso: string, now: number): string {
  const ms = Date.parse(iso);
  if (Number.isNaN(ms)) return "—";
  return formatAge(ms, now) === "dziś" ? formatAgo(ms, now) : formatAge(ms, now);
}

/** Newest first, ties by reference: the order the backend uses inside each list. */
function byUpdated(a: GitlabItem, b: GitlabItem): number {
  const diff = (Date.parse(b.updatedAt) || 0) - (Date.parse(a.updatedAt) || 0);
  return diff !== 0 ? diff : a.reference.localeCompare(b.reference);
}

const CHANGE_LABEL: Record<ChangeReason, string> = {
  status: "zmiana statusu",
  comment: "nowy komentarz",
  returned: "wróciło na listę",
};

const KIND_OPTIONS = [
  { value: "all", label: "Wszystko" },
  { value: "issue", label: "Zgłoszenia" },
  { value: "mergeRequest", label: "MR-y" },
];

function matchesKind(item: GitlabItem, kind: KindFilter): boolean {
  return kind === "all" || item.kind === kind;
}

export type RowActions = {
  /** The "Do zrobienia" list, for the per-row "+" button. */
  todo: TodoPicks;
  /** Keys from `busyKey(kind, id)`. */
  busy: ReadonlySet<string>;
  hide: (kind: ItemKind, id: number) => void;
  unhide: (kind: ItemKind, id: number) => void;
  dismiss: (kind: ItemKind, id: number) => void;
  /** Opens an issue's note in Obsidian; errors land in the view's action notice. */
  openNote: (reference: string) => void;
};

export type TableRow = {
  item: GitlabItem;
  hidden?: boolean;
  /** The time the row shows; the last update when not given. */
  at?: string;
  /** An assigned MR that also awaits the user's review. */
  reviewTag?: boolean;
};

function RowButtons({
  item,
  hidden,
  actions,
}: {
  item: GitlabItem;
  hidden: boolean;
  actions: RowActions;
}) {
  const working = actions.busy.has(busyKey(item.kind, item.id));
  return (
    <>
      {item.changed && (
        <Button
          variant="quiet"
          size="sm"
          iconOnly
          icon="check-circle"
          disabled={working}
          aria-label={`OK, zauważone: ${item.title}`}
          title="OK, zauważone"
          onClick={() => actions.dismiss(item.kind, item.id)}
        />
      )}
      {hidden ? (
        <Button
          variant="quiet"
          size="sm"
          iconOnly
          icon="eye"
          disabled={working}
          aria-label={`Pokaż: ${item.title}`}
          title="Pokaż na liście"
          onClick={() => actions.unhide(item.kind, item.id)}
        />
      ) : (
        <Button
          variant="quiet"
          size="sm"
          iconOnly
          icon="eye-off"
          disabled={working}
          aria-label={`Ukryj: ${item.title}`}
          title="Ukryj do zmiany"
          onClick={() => actions.hide(item.kind, item.id)}
        />
      )}
    </>
  );
}

function GitlabRow({
  row,
  now,
  actions,
  openNote,
}: {
  row: TableRow;
  now: number;
  /** Hide, unhide and dismiss buttons when given; the "Do zrobienia" button is on every row. */
  actions?: RowActions;
  /** An issue title opens its note; given to every table, the closed one included. */
  openNote: (reference: string) => void;
}) {
  const { item, hidden = false } = row;
  const { selection, toggle } = useGitlabListView();
  const todoFound = actions?.todo.find(gitlabKey(item.kind, item.reference));
  const at = row.at ?? item.updatedAt;
  const { nr, project, path } = splitReference(item.reference);
  const url = item.webUrl;
  const labels = item.labels.map((l) => l.name).join(", ");
  return (
    <DataTableRow className={hidden ? "gitlab-row is-hidden" : "gitlab-row"}>
      <DataTableCell className="gitlab-col-type">
        <SourceChip source={item.kind === "mergeRequest" ? "mr" : "iss"} />
      </DataTableCell>
      <DataTableCell tone="faint" className="gitlab-col-nr code">
        {nr}
      </DataTableCell>
      <DataTableCell className="gitlab-col-title item">
        {item.kind === "issue" ? (
          <button
            type="button"
            className="link-button gitlab-title"
            title={item.title}
            onClick={() => openNote(item.reference)}
          >
            <span className="gitlab-title-text">{item.title}</span>
          </button>
        ) : url ? (
          <button
            type="button"
            className="link-button gitlab-title"
            title={item.title}
            onClick={() => void openGitlabItem(url)}
          >
            <span className="gitlab-title-text">{item.title}</span>
          </button>
        ) : (
          <span className="gitlab-title gitlab-title-text" title={item.title}>
            {item.title}
          </span>
        )}
        {hidden && (
          <span className="gitlab-hidden-at code">
            {item.hiddenAtMs != null ? `ukryte ${formatDay(item.hiddenAtMs, now)}` : "ukryte"}
          </span>
        )}
        {item.isNew && <Flag tone="new">Nowe</Flag>}
        {item.changed && (
          <span className="gitlab-flag" title={CHANGE_LABEL[item.changed]}>
            <Flag tone="change">
              Zmienione<span className="dn-sr-only">: {CHANGE_LABEL[item.changed]}</span>
            </Flag>
          </span>
        )}
        {item.draft && <Flag tone="change">Draft</Flag>}
        {row.reviewTag && <Flag tone="info">Do review</Flag>}
        {todoFound && <Flag tone="change">W Do zrobienia</Flag>}
      </DataTableCell>
      {/* `meta` on the cell too: `.link-button`'s `font: inherit` overrides it on the button.
          No `truncate`: it would clip the button's focus ring; the button cuts its own text. */}
      <DataTableCell tone="muted" className="gitlab-col-project meta">
        {path ? (
          <button
            type="button"
            className="link-button gitlab-project-btn meta"
            aria-pressed={selection.projects.includes(path)}
            title={path}
            aria-label={`Filtruj po projekcie: ${path}`}
            onClick={() => toggle("projects", path)}
          >
            {project}
          </button>
        ) : (
          project
        )}
      </DataTableCell>
      <DataTableCell tone="faint" className="gitlab-col-labels" title={labels || undefined}>
        {item.labels.map((l) => (
          <LabelChip
            key={l.name}
            name={l.name}
            color={l.color}
            textColor={l.textColor}
            pressed={selection.labels.includes(l.name)}
            onToggle={() => toggle("labels", l.name)}
            toggleLabel={`Filtruj po etykiecie: ${l.name}`}
          />
        ))}
      </DataTableCell>
      <DataTableCell tone="faint" className="gitlab-col-when code" title={formatUpdated(at)}>
        {formatChange(at, now)}
      </DataTableCell>
      <DataTableCell className="gitlab-col-actions">
        {item.kind === "issue" && url && (
          <Button
            variant="quiet"
            size="sm"
            iconOnly
            icon="external"
            aria-label={`Otwórz w GitLabie: ${item.title}`}
            title="Otwórz w GitLabie"
            onClick={() => void openGitlabItem(url)}
          />
        )}
        {actions && <RowButtons item={item} hidden={hidden} actions={actions} />}
        {actions && (todoFound || !hidden) && (
          <TodoAddButton
            label={item.title}
            onList={todoFound !== undefined}
            atLimit={actions.todo.atLimit}
            limit={actions.todo.limit}
            disabled={actions.todo.buttonDisabled}
            disabledHint={actions.todo.buttonHint}
            onAdd={() => void actions.todo.addGitlab(item.kind, item.reference)}
            onRemove={todoFound ? () => void actions.todo.remove(todoFound.id) : undefined}
          />
        )}
      </DataTableCell>
    </DataTableRow>
  );
}

export function GitlabTable({
  label,
  rows,
  now,
  whenHeader = "Zmiana",
  actions,
  openNote,
}: {
  label: string;
  rows: TableRow[];
  now: number;
  whenHeader?: string;
  actions?: RowActions;
  openNote: (reference: string) => void;
}) {
  return (
    <DataTable label={label} className="gitlab-table">
      <DataTableRow head>
        <DataTableCell header className="gitlab-col-type">
          Typ
        </DataTableCell>
        {/* Line 2 has no visible headings; screen readers still get them. */}
        <DataTableCell header tone="faint" className="gitlab-col-nr dn-sr-only">
          Nr
        </DataTableCell>
        <DataTableCell header className="gitlab-col-title">
          Tytuł
        </DataTableCell>
        <DataTableCell header tone="muted" truncate className="gitlab-col-project dn-sr-only">
          Projekt
        </DataTableCell>
        <DataTableCell header tone="faint" truncate className="gitlab-col-labels dn-sr-only">
          Etykiety
        </DataTableCell>
        <DataTableCell header tone="faint" className="gitlab-col-when dn-sr-only">
          {whenHeader}
        </DataTableCell>
        <DataTableCell header className="gitlab-col-actions">
          {actions ? "Akcje" : ""}
        </DataTableCell>
      </DataTableRow>
      {rows.map((row) => (
        <GitlabRow
          key={`${row.item.kind}:${row.item.reference}`}
          row={row}
          now={now}
          actions={actions}
          openNote={openNote}
        />
      ))}
    </DataTable>
  );
}

/** "Ukryte filtrem" (settings) and "Poza filtrem widoku" (toolbar); zero parts are left out. */
function footerNote(filteredOut: number, outByView: number): string | undefined {
  const parts = [
    filteredOut > 0 ? `Ukryte filtrem: ${filteredOut}` : null,
    outByView > 0 ? `Poza filtrem widoku: ${outByView}` : null,
  ].filter((p) => p !== null);
  return parts.length > 0 ? parts.join(" · ") : undefined;
}

function ViewEmpty({ onClear }: { onClear: () => void }) {
  return (
    <div className="gitlab-view-empty">
      <p className="dn-empty">Brak pozycji pasujących do filtra widoku.</p>
      <Button size="sm" variant="quiet" onClick={onClear}>
        Wyczyść filtr widoku
      </Button>
    </div>
  );
}

function emptyText(kind: KindFilter, filterActive: boolean): string {
  if (kind === "issue") {
    return filterActive ? "Brak zgłoszeń pasujących do filtra." : "Brak przypisanych zgłoszeń.";
  }
  if (kind === "mergeRequest") {
    return filterActive
      ? "Brak merge requestów pasujących do filtra."
      : "Brak przypisanych merge requestów.";
  }
  return filterActive
    ? "Brak zgłoszeń i merge requestów pasujących do filtra."
    : "Brak przypisanych zgłoszeń i merge requestów.";
}

function ClosedBlock({
  closed,
  kind,
  selection,
  clear,
  now,
  openNote,
}: {
  closed: ClosedSection;
  kind: KindFilter;
  selection: ViewSelection;
  clear: () => void;
  now: number;
  openNote: (reference: string) => void;
}) {
  const oneDay = closed.days === 1;
  const ofKind = closed.items.filter((i) => matchesKind(i, kind));
  const items = ofKind.filter((i) => matchesView(i, selection));
  const viewEmpty = items.length === 0 && ofKind.length > 0 && isSelectionActive(selection);
  return (
    <Panel
      title={oneDay ? "Zamknięte (ostatni dzień)" : `Zamknięte (ostatnie ${closed.days} dni)`}
      meta={closed.error ? undefined : items.length}
      footer={footerNote(closed.filteredOut, ofKind.length - items.length)}
    >
      {closed.error ? (
        <Notice tone="warn" inset>
          {closed.error}
        </Notice>
      ) : viewEmpty ? (
        <ViewEmpty onClear={clear} />
      ) : items.length === 0 ? (
        <p className="dn-empty">
          {oneDay
            ? "Brak zamkniętych w ostatnim dniu."
            : `Brak zamkniętych w ostatnich ${closed.days} dniach.`}
        </p>
      ) : (
        <GitlabTable
          label="Zamknięte w GitLabie"
          rows={items.map((item) => ({ item, at: item.closedAt }))}
          now={now}
          whenHeader="Zamknięte"
          openNote={openNote}
        />
      )}
    </Panel>
  );
}

function ReviewBlock({
  items,
  filteredOut,
  filterActive,
  selection,
  clear,
  now,
  actions,
  hiddenReviewCount,
}: {
  items: GitlabItem[];
  filteredOut: number;
  filterActive: boolean;
  selection: ViewSelection;
  clear: () => void;
  now: number;
  actions: RowActions;
  /** Hidden merge requests that await the user's review, assigned or not (shown in the main table after "Pokaż ukryte"); they make an empty panel explicit. */
  hiddenReviewCount: number;
}) {
  const rows = items.filter((i) => matchesView(i, selection)).sort(byUpdated);
  const viewEmpty = rows.length === 0 && items.length > 0 && isSelectionActive(selection);
  return (
    <Panel
      title="Do review"
      meta={rows.length}
      footer={footerNote(filteredOut, items.length - rows.length)}
    >
      {viewEmpty ? (
        <ViewEmpty onClear={clear} />
      ) : rows.length === 0 ? (
        <p className="dn-empty">
          {filterActive && filteredOut > 0
            ? "Brak merge requestów do review pasujących do filtra."
            : "Brak merge requestów do review."}
          {hiddenReviewCount > 0 &&
            ` Ukryte do review: ${hiddenReviewCount} (widoczne po „Pokaż ukryte”).`}
        </p>
      ) : (
        <GitlabTable
          label="Do review z GitLaba"
          rows={rows.map((item) => ({ item }))}
          now={now}
          actions={actions}
          openNote={actions.openNote}
        />
      )}
    </Panel>
  );
}

/** The active view-filter values with a way to drop each one or all of them. */
function ViewFilterRow({
  selection,
  toggle,
  clear,
}: {
  selection: ViewSelection;
  toggle: (dimension: ViewDimension, value: string) => void;
  clear: () => void;
}) {
  const groups: { dimension: ViewDimension; values: string[] }[] = [
    { dimension: "projects", values: selection.projects },
    { dimension: "labels", values: selection.labels },
    { dimension: "milestones", values: selection.milestones },
  ];
  return (
    <div className="gitlab-view-filter" role="region" aria-label="Filtr widoku">
      <span className="meta">Filtr widoku:</span>
      {groups.flatMap(({ dimension, values }) =>
        values.map((value) => (
          <span key={`${dimension}:${value}`} className="gitlab-view-chip" title={value}>
            <Chip>{value}</Chip>
            <Button
              variant="quiet"
              size="sm"
              iconOnly
              icon="close"
              aria-label={`Usuń z filtra widoku: ${value}`}
              onClick={() => toggle(dimension, value)}
            />
          </span>
        )),
      )}
      <Button variant="quiet" size="sm" onClick={clear}>
        Wyczyść
      </Button>
    </div>
  );
}

function Lists({
  snapshot,
  stale,
  actions,
  now,
}: {
  snapshot: GitlabSnapshot & { items: NonNullable<GitlabSnapshot["items"]> };
  stale: boolean;
  actions: RowActions;
  now: number;
}) {
  const { kind, setKind, showHidden, setShowHidden, selection, toggle, clear } =
    useGitlabListView();
  const { items, filterActive, filteredOut, closed } = snapshot;

  const options = useMemo(
    () =>
      viewOptions(
        [
          ...items.mergeRequests,
          ...items.reviewRequests,
          ...items.issues,
          ...items.hiddenIssues,
          ...items.hiddenMergeRequests,
          ...(closed?.items ?? []),
        ],
        selection,
      ),
    [items, closed, selection],
  );

  const viewActive = isSelectionActive(selection);
  const ofKind = [...items.mergeRequests, ...items.issues]
    .filter((i) => matchesKind(i, kind))
    .sort(byUpdated);
  const hiddenOfKind = showHidden
    ? [...items.hiddenIssues, ...items.hiddenMergeRequests].filter((i) => matchesKind(i, kind))
    : [];
  const visible = ofKind.filter((i) => matchesView(i, selection));
  const hidden = hiddenOfKind.filter((i) => matchesView(i, selection));
  const rows: TableRow[] = [
    ...visible.map((item) => ({ item, reviewTag: item.reviewRequested })),
    ...hidden.map((item) => ({ item, hidden: true, reviewTag: item.reviewRequested })),
  ];
  const beforeView = ofKind.length + hiddenOfKind.length;
  const outByView = beforeView - rows.length;
  const outByFilter =
    (kind !== "issue" ? filteredOut.mergeRequests : 0) +
    (kind !== "mergeRequest" ? filteredOut.issues : 0) +
    (showHidden && kind !== "issue" ? filteredOut.hiddenMergeRequests : 0) +
    (showHidden && kind !== "mergeRequest" ? filteredOut.hiddenIssues : 0);
  const hiddenCount = items.hiddenIssues.length + items.hiddenMergeRequests.length;

  const adorned = options.labels.map((o) => ({
    value: o.value,
    count: o.count,
    adornment: <LabelChip name={o.value} color={o.color ?? null} textColor={o.textColor ?? null} />,
  }));

  return (
    <div className={stale ? "gitlab-lists is-stale" : "gitlab-lists"}>
      <GitlabFilterBar filter={snapshot.filter} />
      <div className="gitlab-toolbar">
        <h2 className="dn-sr-only">Przypisane</h2>
        <MultiSelect
          label="Projekty"
          options={options.projects}
          selected={selection.projects}
          onToggle={(v) => toggle("projects", v)}
          emptyText="Brak projektów"
        />
        <MultiSelect
          label="Etykiety"
          options={adorned}
          selected={selection.labels}
          onToggle={(v) => toggle("labels", v)}
          emptyText="Brak etykiet"
        />
        <MultiSelect
          label="Kamienie milowe"
          options={options.milestones}
          selected={selection.milestones}
          onToggle={(v) => toggle("milestones", v)}
          emptyText="Brak kamieni milowych"
        />
        <span className="dn-spacer" />
        <Segmented
          label="Typ"
          options={KIND_OPTIONS}
          value={kind}
          onChange={(v) => setKind(v as KindFilter)}
        />
        <Button
          size="sm"
          variant="quiet"
          pressed={showHidden}
          disabled={hiddenCount === 0 && !showHidden}
          onClick={() => setShowHidden((s) => !s)}
        >
          Pokaż ukryte ({hiddenCount})
        </Button>
      </div>
      {viewActive && <ViewFilterRow selection={selection} toggle={toggle} clear={clear} />}
      <div className="gitlab-main">
        <Panel footer={footerNote(outByFilter, outByView)}>
          {rows.length === 0 ? (
            viewActive && beforeView > 0 ? (
              <ViewEmpty onClear={clear} />
            ) : (
              <p className="dn-empty">{emptyText(kind, filterActive)}</p>
            )
          ) : (
            <GitlabTable
              label="Przypisane z GitLaba"
              rows={rows}
              now={now}
              actions={actions}
              openNote={actions.openNote}
            />
          )}
        </Panel>
        <p className="meta gitlab-footnote">
          {/* Mirrors plan_round in src-tauri/src/hidden_issues/rules.rs. */}
          Ukryte zgłoszenie wraca samo, gdy zmieni się jego status (etykieta z „::”),{" "}
          {snapshot.ownCommentsKnown
            ? "ktoś inny doda komentarz"
            : "pojawi się nowy komentarz"}{" "}
          albo zgłoszenie wróci na listę po zniknięciu z niej.
          {items.hiddenMergeRequests.length + filteredOut.hiddenMergeRequests > 0 &&
            // Mirrors plan_round and the MR fingerprint in src-tauri/src/hidden_issues/rules.rs.
            ` Ukryty merge request wraca, gdy ${
              snapshot.ownCommentsKnown ? "ktoś inny doda komentarz" : "pojawi się nowy komentarz"
            } albo wróci na listę po zniknięciu z niej (np. po zamknięciu i ponownym otwarciu).`}
        </p>
      </div>
      {kind !== "issue" && (
        <ReviewBlock
          items={items.reviewRequests}
          filteredOut={filteredOut.reviewRequests}
          filterActive={filterActive}
          selection={selection}
          clear={clear}
          now={now}
          actions={actions}
          hiddenReviewCount={items.hiddenMergeRequests.filter((i) => i.reviewRequested).length}
        />
      )}
      {closed && (
        <ClosedBlock
          closed={closed}
          kind={kind}
          selection={selection}
          clear={clear}
          now={now}
          openNote={actions.openNote}
        />
      )}
    </div>
  );
}

export function GitlabView() {
  const {
    snapshot,
    loadError,
    refresh,
    refreshError,
    retry,
    actionError,
    noteNotConfigured,
    openNote,
    busy,
    hide,
    unhide,
    dismiss,
  } = useGitlab();
  const { openAt } = useSettingsDialog();
  const todo = useTodoPicks();
  const now = useNow(RELATIVE_TICK_MS);

  if (loadError) {
    return (
      <main className="container">
        <h1>Praca (GitLab)</h1>
        <ErrorState
          title="Nie można odczytać listy z GitLaba"
          message={loadError}
          onRetry={retry}
        />
      </main>
    );
  }

  if (!snapshot || (snapshot.state.state === "starting" && !snapshot.items)) {
    return (
      <main className="container">
        <h1>Praca (GitLab)</h1>
        <p className="dn-loading">Pobieram przypisane z GitLaba…</p>
      </main>
    );
  }

  const { state, items, lastSuccessMs, refreshing, hiddenCheckFailed, ownCommentsKnown } = snapshot;
  // The tick can lag a fresh snapshot; never show a refresh "in the future".
  const nowMs = Math.max(now, lastSuccessMs ?? 0);
  const actions: RowActions = { todo, busy, hide, unhide, dismiss, openNote };
  // Filtered-out hidden issues are still checked for comments, so they count.
  const hasHidden =
    (items?.hiddenIssues.length ?? 0) +
      (items?.hiddenMergeRequests.length ?? 0) +
      snapshot.filteredOut.hiddenIssues +
      snapshot.filteredOut.hiddenMergeRequests >
    0;
  const lastSuccess =
    lastSuccessMs != null
      ? `ostatnie udane odświeżenie: ${formatAgo(lastSuccessMs, nowMs)}`
      : "brak udanego odświeżenia od uruchomienia aplikacji";
  const offline = state.state === "unavailable";

  let summary: string | null = null;
  if (items && state.state !== "notConfigured") {
    const shown = items.mergeRequests.length + items.issues.length;
    const hid = items.hiddenIssues.length + items.hiddenMergeRequests.length;
    summary = `${shown} ${plural(shown, "widoczne", "widoczne", "widocznych")} · ${hid} ${plural(hid, "ukryte", "ukryte", "ukrytych")}`;
    if (items.reviewRequests.length > 0) summary += ` · ${items.reviewRequests.length} do review`;
  } else if (offline) {
    summary = "źródło niedostępne";
  } else if (state.state === "error") {
    summary = "błąd źródła";
  }

  return (
    <main className="container">
      <div className="dn-view-head">
        <h1>Praca (GitLab)</h1>
        {summary && <span className="dn-view-head-summary">{summary}</span>}
        <span className="dn-spacer" />
        {lastSuccessMs != null && (
          <span className="dn-view-head-note">odświeżone {formatAgo(lastSuccessMs, nowMs)}</span>
        )}
        <Button
          size="sm"
          variant="quiet"
          icon="refresh"
          disabled={refreshing}
          onClick={() => void refresh()}
        >
          {refreshing ? "Odświeżam…" : "Odśwież"}
        </Button>
      </div>
      {state.state === "notConfigured" && (
        <SourceState kind="calm" title="GitLab nie jest skonfigurowany.">
          Dodaj{" "}
          <code>
            &quot;gitlab&quot;: {"{"} &quot;host&quot;: &quot;…&quot; {"}"}
          </code>{" "}
          do settings.json (opcjonalnie <code>&quot;user&quot;</code>: login, gdy glab jest
          zalogowany na konto serwisowe).
        </SourceState>
      )}
      {offline && (
        <SourceState
          kind="calm"
          title="GitLab niedostępny"
          lastOk={lastSuccess}
          action="Sprawdź teraz"
          onAction={() => void refresh()}
          actionDisabled={refreshing}
        >
          Brak połączenia z siecią firmową (VPN) albo serwer GitLaba nie odpowiada. To normalny stan
          poza pracą.{" "}
          {retryText(snapshot.refreshMinutes, snapshot.nextRefreshAtMs, refreshing, nowMs)}
        </SourceState>
      )}
      {state.state === "error" && (
        <ErrorState
          title="Błąd GitLaba"
          message={state.message}
          onRetry={() => void refresh()}
          lastSuccess={lastSuccess}
        />
      )}
      {/* "1–14" and "10 min" mirror REFRESH_MINUTES_MAX and DEFAULT_REFRESH_MINUTES in src-tauri/src/settings.rs. */}
      {snapshot.refreshSettingInvalid && (
        <Notice tone="warn">
          Nieprawidłowe ustawienie <code>gitlabRefresh.minutes</code> (dozwolone 1–14) — odświeżam
          co 10 min
        </Notice>
      )}
      {snapshot.filterInvalid && (
        <Notice tone="warn">
          Nieprawidłowy blok gitlabFilter w settings.json — pokazuję wszystkie przypisane
        </Notice>
      )}
      {snapshot.hiddenError && (
        <Notice tone="warn">
          Lista pokazuje wszystkie pozycje, bo nie udało się odczytać ukrytych.{" "}
          {snapshot.hiddenError}
        </Notice>
      )}
      {hiddenCheckFailed > 0 && (
        <Notice tone="warn">
          Nie udało się sprawdzić {hiddenCheckFailed} ukrytych — spróbuję przy następnym odświeżeniu
        </Notice>
      )}
      {hasHidden && !ownCommentsKnown && (
        <Notice tone="warn">
          Ustaw <code>&quot;user&quot;</code> w bloku <code>&quot;gitlab&quot;</code> w
          settings.json, aby Twoje własne komentarze nie przywracały ukrytych pozycji.
        </Notice>
      )}
      {actionError && (
        <Notice tone="error">
          {actionError}
          {noteNotConfigured && (
            <>
              {" "}
              <Button size="sm" variant="quiet" onClick={() => openAt("issueNotes")}>
                Otwórz ustawienia notatek
              </Button>
            </>
          )}
        </Notice>
      )}
      <TodoPicksNotices todo={todo} />
      {items && state.state !== "notConfigured" && (
        <Lists
          snapshot={{ ...snapshot, items }}
          stale={state.state !== "ok"}
          actions={actions}
          now={nowMs}
        />
      )}
      {refreshError && (
        <ErrorState
          title="Nie udało się odświeżyć"
          message={refreshError}
          onRetry={() => void refresh()}
        />
      )}
    </main>
  );
}
