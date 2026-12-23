import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type LinearIssue, type LinearView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useT } from "../../shared/i18n";
import { useKeymap } from "../../shared/keymap";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { usePopover } from "../../shared/usePopover";
import { useIssueEdit, useLinear } from "./api";
import { AutoSheet } from "./AutoSheet";
import { ConnectCard, TeamsCard } from "./ConnectCard";
import { CreateIssue, type Start } from "./CreateIssue";
import { EditFailure } from "./EditFailure";
import { IssuePage } from "./IssuePage";
import { IssuePicker, type PickKind } from "./IssuePicker";
import styles from "./Issues.module.css";
import { Avatar, Dot, LabelChip, PriorityIcon, progressOf, StateIcon } from "../../entities/linear";
import { filterCount, flat, grouped, labelOf, NO_FILTERS, NOBODY, picked, PRIORITIES, stateFor, stateOf, type Filters, type Group, type Layout, type Tab } from "./model";
import { PartsContext, type Parts } from "./parts";
import { Picker, type Option } from "./Picker";
import { text } from "./text";

const TABS: Tab[] = ["mine", "cycle", "backlog", "all", "project"];
type Prefs = { tab: Tab; layout: Layout; project: string | null };
const prefsKey = (repo: string) => `threadline.issues.${repo}`;

function loadPrefs(repo: string): Prefs {
  try {
    return { tab: "mine", layout: "list", project: null, ...(JSON.parse(localStorage.getItem(prefsKey(repo)) ?? "{}") as Partial<Prefs>) };
  } catch {
    return { tab: "mine", layout: "list", project: null };
  }
}

function typing(target: EventTarget | null): boolean {
  return target instanceof HTMLElement && (target.isContentEditable || ["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName));
}

type Marks = { view: LinearView; onPick: (kind: PickKind, issue: LinearIssue) => void };

function StateButton({ view, issue, onPick }: Marks & { issue: LinearIssue }) {
  const t = useT(text);
  const state = stateOf(view, issue);
  const all = view.teams.find((x) => x.id === issue.team)?.states ?? [];
  return (
    <button
      type="button"
      className={styles.cellButton}
      title={`${t("status")}: ${state?.name ?? ""}`}
      aria-label={`${t("status")}: ${state?.name ?? ""}`}
      onClick={(e) => {
        e.stopPropagation();
        onPick("status", issue);
      }}
    >
      <StateIcon kind={state?.kind ?? "backlog"} color={state?.color} progress={state ? progressOf(state, all) : 0} />
    </button>
  );
}

function PriorityButton({ issue, onPick }: Marks & { issue: LinearIssue }) {
  const t = useT(text);
  const label = `${t("priority")}: ${t(`p${issue.priority as 0 | 1 | 2 | 3 | 4}`)}`;
  return (
    <button
      type="button"
      className={styles.cellButton}
      title={label}
      aria-label={label}
      onClick={(e) => {
        e.stopPropagation();
        onPick("priority", issue);
      }}
    >
      <PriorityIcon priority={issue.priority} />
    </button>
  );
}

function AssigneeButton({ view, issue, onPick }: Marks & { issue: LinearIssue }) {
  const t = useT(text);
  const person = view.people.find((p) => p.id === issue.assignee);
  const label = `${t("assignee")}: ${person?.name ?? t("unassigned")}`;
  return (
    <button
      type="button"
      className={styles.cellButton}
      title={label}
      aria-label={label}
      onClick={(e) => {
        e.stopPropagation();
        onPick("assignee", issue);
      }}
    >
      <Avatar person={person} />
    </button>
  );
}

function Row({ view, issue, current, onPick, onOpen }: Marks & { issue: LinearIssue; current: boolean; onOpen: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (current) ref.current?.scrollIntoView({ block: "nearest" });
  }, [current]);
  const project = view.projects.find((p) => p.id === issue.project);
  const cycle = view.teams.flatMap((x) => x.cycles).find((c) => c.id === issue.cycle);
  return (
    <div ref={ref} role="listitem" className={current ? `${styles.row} ${styles.rowCurrent}` : styles.row} aria-current={current || undefined} data-issue={issue.key} onClick={onOpen}>
      <PriorityButton view={view} issue={issue} onPick={onPick} />
      <span className={styles.key}>{issue.key}</span>
      <StateButton view={view} issue={issue} onPick={onPick} />
      <button
        type="button"
        className={styles.title}
        title={issue.title}
        onClick={(e) => {
          e.stopPropagation();
          onOpen();
        }}
      >
        {issue.title}
      </button>
      <span className={styles.labels}>{issue.labels.map((l) => labelOf(view, l)).map((l) => l && <LabelChip key={l.id} label={l} />)}</span>
      <span className={styles.project} title={project?.name}>
        {project && (
          <>
            <Dot color={project.color} />
            <span className={styles.projectName}>{project.name}</span>
          </>
        )}
      </span>
      <span className={styles.cycle}>{cycle ? (cycle.name ?? t("cycleN", { n: cycle.number })) : ""}</span>
      <span className={styles.estimate} title={issue.estimate != null ? t("points", { n: issue.estimate }) : undefined}>
        {issue.estimate ?? ""}
      </span>
      <AssigneeButton view={view} issue={issue} onPick={onPick} />
      <span className={styles.age}>{ago(issue.updated_ms)}</span>
    </div>
  );
}

function GroupHead({ group, onAdd }: { group: Group; onAdd: () => void }) {
  const t = useT(text);
  return (
    <div className={styles.groupHead}>
      <StateIcon kind={group.column.kind} color={group.column.color} progress={group.column.kind === "started" ? 0.5 : 0} />
      <h2 className={styles.groupName}>{group.column.name}</h2>
      <span className={styles.groupCount}>{group.issues.length}</span>
      <span className={styles.grow} />
      <button type="button" className={styles.iconButton} title={t("addTo", { status: group.column.name })} aria-label={t("addTo", { status: group.column.name })} onClick={onAdd}>
        <Icon name="plus" size={14} />
      </button>
    </div>
  );
}

function Card({ view, issue, current, onPick, onOpen, onDrag }: Marks & { issue: LinearIssue; current: boolean; onOpen: () => void; onDrag: (id: string | null) => void }) {
  const t = useT(text);
  return (
    <article
      className={current ? `${styles.card} ${styles.cardCurrent}` : styles.card}
      draggable
      aria-current={current || undefined}
      data-issue={issue.key}
      onDragStart={(e) => {
        e.dataTransfer.setData("text/plain", issue.id);
        e.dataTransfer.effectAllowed = "move";
        onDrag(issue.id);
      }}
      onDragEnd={() => onDrag(null)}
      onClick={onOpen}
    >
      <div className={styles.cardTop}>
        <span className={styles.key}>{issue.key}</span>
        <span className={styles.grow} />
        <AssigneeButton view={view} issue={issue} onPick={onPick} />
      </div>
      <button
        type="button"
        className={styles.cardTitle}
        onClick={(e) => {
          e.stopPropagation();
          onOpen();
        }}
      >
        {issue.title}
      </button>
      <div className={styles.cardMeta}>
        <PriorityButton view={view} issue={issue} onPick={onPick} />
        {issue.labels.map((l) => labelOf(view, l)).map((l) => l && <LabelChip key={l.id} label={l} />)}
        {issue.estimate != null && (
          <span className={styles.cardEstimate} title={t("points", { n: issue.estimate })}>
            {issue.estimate}
          </span>
        )}
      </div>
    </article>
  );
}

function Board({ view, groups, cursor, dragging, onPick, onOpen, onDrag, onDrop, onAdd }: Marks & { groups: Group[]; cursor: string | null; dragging: string | null; onOpen: (i: LinearIssue) => void; onDrag: (id: string | null) => void; onDrop: (id: string, column: string) => void; onAdd: (g: Group) => void }) {
  const t = useT(text);
  const [over, setOver] = useState<string | null>(null);
  const moving = dragging ? view.issues.find((i) => i.id === dragging) : undefined;
  return (
    <div className={styles.board}>
      {groups.map((g) => {
        const can = !!moving && stateFor(view, moving, g.column.key) !== null && stateFor(view, moving, g.column.key) !== moving.state;
        return (
          <section
            key={g.column.key}
            className={over === g.column.key && can ? `${styles.column} ${styles.columnOver}` : styles.column}
            aria-label={g.column.name}
            data-column={g.column.name}
            onDragOver={(e) => {
              if (!can) return;
              e.preventDefault();
              e.dataTransfer.dropEffect = "move";
              setOver(g.column.key);
            }}
            onDragLeave={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node | null)) setOver(null);
            }}
            onDrop={(e) => {
              e.preventDefault();
              setOver(null);
              const id = e.dataTransfer.getData("text/plain") || dragging;
              if (id) onDrop(id, g.column.key);
            }}
          >
            <GroupHead group={g} onAdd={() => onAdd(g)} />
            <div className={styles.cards}>
              {g.issues.map((i) => (
                <Card key={i.id} view={view} issue={i} current={cursor === i.id} onPick={onPick} onOpen={() => onOpen(i)} onDrag={onDrag} />
              ))}
              {over === g.column.key && can && <p className={styles.dropHint}>{t("dropHere")}</p>}
            </div>
          </section>
        );
      })}
    </div>
  );
}

function Skeleton({ line }: { line?: string }) {
  return (
    <div className={styles.skeleton} aria-busy="true">
      {[0, 1, 2, 3, 4, 5, 6, 7].map((n) => (
        <span key={n} className={styles.bone} />
      ))}
      {line && <p className={styles.waiting}>{line}</p>}
    </div>
  );
}

type FilterKind = "assignee" | "label" | "priority";

export function IssuesScreen({ repo, id, parts }: { repo: RepoInfo; id?: string; parts: Parts }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const { view, loading, sync, set } = useLinear(repo.path);
  const edit = useIssueEdit(repo.path);
  const [prefs, setPrefs] = useState(() => loadPrefs(repo.path));
  const [filters, setFilters] = useState<Filters>(NO_FILTERS);
  const [cursor, setCursor] = useState<string | null>(null);
  const [picker, setPicker] = useState<{ kind: PickKind; issue: string } | null>(null);
  const [filterPicker, setFilterPicker] = useState<FilterKind | "project" | null>(null);
  const [creating, setCreating] = useState<Start | true | null>(null);
  const [dragging, setDragging] = useState<string | null>(null);
  const [editTeams, setEditTeams] = useState(false);
  const [autoOpen, setAutoOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [slowSeen, setSlow] = useState(false);
  const search = useRef<HTMLInputElement>(null);
  const { open: menuOpen, setOpen: setMenuOpen, root: menuRoot, button: menuButton } = usePopover<HTMLDivElement>();
  const { open: filterOpen, setOpen: setFilterOpen, root: filterRoot, button: filterButton } = usePopover<HTMLDivElement>();

  const save = (next: Partial<Prefs>) =>
    setPrefs((p) => {
      const merged = { ...p, ...next };
      localStorage.setItem(prefsKey(repo.path), JSON.stringify(merged));
      return merged;
    });

  const ready = !!view && view.link === "connected" && !!view.workspace && view.picked.length > 0;
  const groups = useMemo(() => (ready && view ? grouped(view, prefs.tab, prefs.project, filters, prefs.layout) : []), [ready, view, prefs.tab, prefs.project, prefs.layout, filters]);
  const order = useMemo(() => flat(groups), [groups]);
  const current = order.find((i) => i.id === cursor) ?? null;
  const open = useCallback((issue: LinearIssue) => go({ name: "issues", id: issue.key }), [go]);

  const waitingFirst = !!view && view.link === "connected" && !view.workspace;
  const waiting = loading || waitingFirst;
  const slow = slowSeen && waiting;
  useEffect(() => {
    if (!waiting) return;
    const timer = setTimeout(() => setSlow(true), 2000);
    return () => clearTimeout(timer);
  }, [waiting]);

  const overlayOpen = !!picker || !!filterPicker || !!creating || editTeams || autoOpen || !!id;
  useEffect(() => {
    if (!ready || overlayOpen) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || typing(e.target) || useKeymap.getState().recording || document.querySelector("dialog[open]")) return;
      const move = (by: number) => {
        if (!order.length) return;
        const at = order.findIndex((i) => i.id === cursor);
        setCursor(order[at < 0 ? (by > 0 ? 0 : order.length - 1) : Math.min(order.length - 1, Math.max(0, at + by))]?.id ?? null);
      };
      const on = (kind: PickKind) => current && setPicker({ kind, issue: current.id });
      switch (e.code) {
        case "KeyJ":
        case "ArrowDown":
          move(1);
          break;
        case "KeyK":
        case "ArrowUp":
          move(-1);
          break;
        case "Enter":
          if (!current) return;
          open(current);
          break;
        case "KeyS":
          if (!on("status")) return;
          break;
        case "KeyA":
          if (!on("assignee")) return;
          break;
        case "KeyP":
          if (!on("priority")) return;
          break;
        case "KeyL":
          if (!on("labels")) return;
          break;
        case "KeyC":
          setCreating(true);
          break;
        case "Slash":
          search.current?.focus();
          break;
        case "Escape":
          if (!cursor && !filters.q) return;
          setCursor(null);
          break;
        default:
          return;
      }
      e.preventDefault();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [ready, overlayOpen, order, cursor, current, open, filters.q]);

  const pickTeams = (teams: string[]) => {
    setBusy(true);
    void call("linear.teams", { repo: repo.path, teams })
      .then(set, () => undefined)
      .finally(() => {
        setBusy(false);
        setEditTeams(false);
      });
  };

  const crumbs = [{ label: t("issues") }];
  if (loading || !view) {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        <Skeleton line={slow ? t("waitingFor") : undefined} />
      </>
    );
  }
  if (view.link !== "connected") {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        <div className={styles.body}>
          <ConnectCard repo={repo.path} revoked={view.link === "revoked"} onConnected={set} />
        </div>
      </>
    );
  }
  if (!view.workspace) {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        {view.problem && !view.syncing ? (
          <div className={styles.body}>
            <div className={styles.cardPage}>
              <StateCard icon="alert" tone="bad" title={view.problem.message} actions={<Button onClick={() => void sync(true)}>{t("retry")}</Button>} />
            </div>
          </div>
        ) : (
          <Skeleton line={slow ? t("loading") : undefined} />
        )}
      </>
    );
  }
  if (view.picked.length === 0 || editTeams) {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        <div className={styles.body}>
          <TeamsCard view={view} busy={busy} onPick={pickTeams} />
        </div>
      </>
    );
  }
  if (id)
    return (
      <PartsContext.Provider value={parts}>
        <IssuePage key={id} repo={repo} view={view} id={id} />
      </PartsContext.Provider>
    );

  const teams = picked(view);
  const project = view.projects.find((p) => p.id === prefs.project);
  const picking = picker ? view.issues.find((i) => i.id === picker.issue) : undefined;
  const total = order.length;
  const filtered = filterCount(filters) > 0 || !!filters.q.trim();
  const toggle = (list: string[], v: string) => (list.includes(v) ? list.filter((x) => x !== v) : [...list, v]);

  const filterOptions = (): { title: "filterAssignee" | "filterLabel" | "filterPriority" | "pickProject"; options: Option[]; selected: string[]; pick: (v: string) => void; multi: boolean } | null => {
    if (filterPicker === "assignee")
      return {
        title: "filterAssignee",
        options: [{ id: NOBODY, label: t("unassigned"), mark: <Avatar person={undefined} /> }, ...view.people.filter((p) => p.active).map((p) => ({ id: p.id, label: p.name, mark: <Avatar person={p} /> }))],
        selected: filters.assignees,
        pick: (v) => setFilters({ ...filters, assignees: toggle(filters.assignees, v) }),
        multi: true,
      };
    if (filterPicker === "label") {
      const all = [...view.labels, ...teams.flatMap((x) => x.labels)];
      return { title: "filterLabel", options: all.map((l) => ({ id: l.id, label: l.name, mark: <Dot color={l.color} /> })), selected: filters.labels, pick: (v) => setFilters({ ...filters, labels: toggle(filters.labels, v) }), multi: true };
    }
    if (filterPicker === "priority")
      return {
        title: "filterPriority",
        options: PRIORITIES.map((p) => ({ id: String(p), label: t(`p${p}`), mark: <PriorityIcon priority={p} /> })),
        selected: filters.priorities.map(String),
        pick: (v) => setFilters({ ...filters, priorities: toggle(filters.priorities.map(String), v).map(Number) }),
        multi: true,
      };
    if (filterPicker === "project")
      return { title: "pickProject", options: view.projects.map((p) => ({ id: p.id, label: p.name, mark: <Dot color={p.color} />, hint: p.status })), selected: prefs.project ? [prefs.project] : [], pick: (v) => save({ tab: "project", project: v }), multi: false };
    return null;
  };
  const fp = filterOptions();

  const chips: { key: string; label: string; clear: () => void }[] = [
    ...filters.assignees.map((a) => ({ key: `a${a}`, label: view.people.find((p) => p.id === a)?.name ?? t("unassigned"), clear: () => setFilters({ ...filters, assignees: filters.assignees.filter((x) => x !== a) }) })),
    ...filters.labels.map((l) => ({ key: `l${l}`, label: labelOf(view, l)?.name ?? l, clear: () => setFilters({ ...filters, labels: filters.labels.filter((x) => x !== l) }) })),
    ...filters.priorities.map((p) => ({ key: `p${p}`, label: t(`p${p as 0 | 1 | 2 | 3 | 4}`), clear: () => setFilters({ ...filters, priorities: filters.priorities.filter((x) => x !== p) }) })),
  ];

  const startFor = (g?: Group): Start => {
    const team = teams[0];
    const cycle = prefs.tab === "cycle" ? (team?.active_cycle ?? null) : null;
    return { team: team?.id, state: g && team ? (team.states.find((s) => `${s.kind}:${s.name.trim().toLowerCase()}` === g.column.key)?.id ?? undefined) : undefined, project: prefs.tab === "project" ? prefs.project : null, cycle, assignee: prefs.tab === "mine" ? view.workspace?.me : null };
  };

  const empty = filtered ? t("emptyFiltered") : t(prefs.tab === "mine" ? "emptyMine" : prefs.tab === "cycle" ? "emptyCycle" : prefs.tab === "backlog" ? "emptyBacklog" : prefs.tab === "project" ? "emptyProject" : "emptyAll");
  const problem = view.problem;

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("issues") }, { label: teams.map((x) => x.name).join(", ") }]}
        right={
          <>
            <span className={styles.synced} aria-live="polite">
              {view.syncing ? t("syncing") : view.synced_ms ? t("synced", { when: ago(view.synced_ms) }) : t("neverSynced")}
            </span>
            <label className={styles.search}>
              <Icon name="search" size={14} />
              <input
                ref={search}
                className={styles.searchInput}
                value={filters.q}
                placeholder={t("search")}
                aria-label={t("search")}
                onChange={(e) => setFilters({ ...filters, q: e.target.value })}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    setFilters({ ...filters, q: "" });
                    e.currentTarget.blur();
                  }
                }}
              />
              <span className={styles.keyHint}>/</span>
            </label>
            <div className={styles.menuRoot} ref={filterRoot}>
              <Button kind="ghost" ref={filterButton} aria-haspopup="menu" aria-expanded={filterOpen} onClick={() => setFilterOpen(!filterOpen)}>
                <Icon name="filter" size={14} />
                {t("filter")}
              </Button>
              {filterOpen && (
                <div className={styles.menu} role="menu">
                  {(["assignee", "label", "priority"] as const).map((k) => (
                    <button
                      key={k}
                      type="button"
                      role="menuitem"
                      className={styles.menuItem}
                      onClick={() => {
                        setFilterOpen(false);
                        setFilterPicker(k);
                      }}
                    >
                      {t(k === "assignee" ? "assignee" : k === "label" ? "labels" : "priority")}
                    </button>
                  ))}
                </div>
              )}
            </div>
            <span className={styles.seg} role="tablist" aria-label={t("layout")}>
              {(["list", "board"] as const).map((l) => (
                <button key={l} type="button" role="tab" aria-selected={prefs.layout === l} className={styles.segItem} onClick={() => save({ layout: l })}>
                  <Icon name={l === "list" ? "features" : "board"} size={14} />
                  {t(l)}
                </button>
              ))}
            </span>
            <div className={styles.menuRoot} ref={menuRoot}>
              <Button kind="ghost" ref={menuButton} aria-label={t("more")} aria-haspopup="menu" aria-expanded={menuOpen} onClick={() => setMenuOpen(!menuOpen)}>
                <Icon name="more" size={14} />
              </Button>
              {menuOpen && (
                <div className={styles.menu} role="menu">
                  <button
                    type="button"
                    role="menuitem"
                    className={styles.menuItem}
                    onClick={() => {
                      setMenuOpen(false);
                      void sync(true);
                    }}
                  >
                    {t("refresh")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className={styles.menuItem}
                    onClick={() => {
                      setMenuOpen(false);
                      setEditTeams(true);
                    }}
                  >
                    {t("teams")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className={styles.menuItem}
                    onClick={() => {
                      setMenuOpen(false);
                      setAutoOpen(true);
                    }}
                  >
                    {t("automation")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className={styles.menuItem}
                    onClick={() => {
                      setMenuOpen(false);
                      void openUrl(`https://linear.app/${view.workspace?.url_key ?? ""}`);
                    }}
                  >
                    {t("openInLinear")}
                  </button>
                  <button
                    type="button"
                    role="menuitem"
                    className={styles.menuItem}
                    onClick={() => {
                      setMenuOpen(false);
                      void call("linear.disconnect", { repo: repo.path }).then(set, () => undefined);
                    }}
                  >
                    {t("disconnect")}
                  </button>
                </div>
              )}
            </div>
            <Button kind="primary" onClick={() => setCreating(startFor())}>
              <Icon name="plus" size={14} />
              {t("newIssue")}
              <span className={styles.keyHintOn}>C</span>
            </Button>
          </>
        }
      />
      <div className={styles.bar}>
        <div className={styles.tabs} role="tablist" aria-label={t("views")}>
          {TABS.filter((tab) => tab !== "project" || view.projects.length > 0).map((tab) => (
            <button
              key={tab}
              type="button"
              role="tab"
              aria-selected={prefs.tab === tab}
              className={styles.tab}
              onClick={() => {
                if (tab === "project") setFilterPicker("project");
                else save({ tab });
              }}
            >
              {tab === "project" ? (project && prefs.tab === "project" ? project.name : t("project")) : t(tab)}
              {tab === "project" && <Icon name="down" size={12} />}
            </button>
          ))}
        </div>
        <div className={styles.chipsBar}>
          {chips.map((c) => (
            <span key={c.key} className={styles.filterChip}>
              {c.label}
              <button type="button" className={styles.chipX} aria-label={`${t("clearFilters")}: ${c.label}`} onClick={c.clear}>
                <Icon name="x" size={12} />
              </button>
            </span>
          ))}
          {chips.length > 0 && (
            <button type="button" className={styles.linkButton} onClick={() => setFilters({ ...NO_FILTERS, q: filters.q })}>
              {t("clearFilters")}
            </button>
          )}
        </div>
        <span className={styles.total}>{total}</span>
      </div>
      {problem && (problem.kind === "rate_limited" || problem.kind === "offline" || problem.kind === "other") && (
        <div className={styles.notice}>
          <Notice tone="info" action={<Button kind="ghost" onClick={() => void sync(true)}>{t("retry")}</Button>}>
            {problem.kind === "rate_limited" ? (problem.retry_after ? t("limitedIn", { s: problem.retry_after }) : t("limited")) : problem.kind === "offline" ? t("offline", { when: view.synced_ms ? ago(view.synced_ms) : "" }) : problem.message}
          </Notice>
        </div>
      )}
      {total === 0 && prefs.layout === "list" ? (
        <div className={styles.body}>
          <div className={styles.empty}>
            <StateCard
              icon={filtered ? "search" : "issue"}
              size="inline"
              title={t("emptyTitle")}
              actions={
                <>
                  {filtered && <Button onClick={() => setFilters(NO_FILTERS)}>{t("clearFilters")}</Button>}
                  {prefs.tab === "project" && !prefs.project && <Button onClick={() => setFilterPicker("project")}>{t("pickProject")}</Button>}
                  {!filtered && prefs.tab !== "all" && <Button onClick={() => save({ tab: "all" })}>{t("all")}</Button>}
                </>
              }
            >
              <p>{empty}</p>
            </StateCard>
          </div>
        </div>
      ) : prefs.layout === "list" ? (
        <div className={styles.body}>
          <div className={styles.list} role="list" aria-label={t("issues")}>
            {groups.map((g) => (
              <section key={g.column.key} className={styles.group} aria-label={g.column.name}>
                <GroupHead group={g} onAdd={() => setCreating(startFor(g))} />
                {g.issues.map((i) => (
                  <Row key={i.id} view={view} issue={i} current={cursor === i.id} onPick={(kind, issue) => setPicker({ kind, issue: issue.id })} onOpen={() => open(i)} />
                ))}
              </section>
            ))}
          </div>
        </div>
      ) : (
        <Board
          view={view}
          groups={groups}
          cursor={cursor}
          dragging={dragging}
          onPick={(kind, issue) => setPicker({ kind, issue: issue.id })}
          onOpen={open}
          onDrag={setDragging}
          onAdd={(g) => setCreating(startFor(g))}
          onDrop={(issueId, column) => {
            const issue = view.issues.find((i) => i.id === issueId);
            const state = issue ? stateFor(view, issue, column) : null;
            setDragging(null);
            if (issue && state && state !== issue.state) void edit(issue, { state });
          }}
        />
      )}
      {picker && picking && <IssuePicker view={view} issue={picking} kind={picker.kind} onEdit={(patch) => void edit(picking, patch)} onClose={() => setPicker(null)} />}
      {fp && <Picker title={t(fp.title)} placeholder={t("type")} empty={t("nothing")} options={fp.options} selected={fp.selected} multi={fp.multi} onPick={fp.pick} onClose={() => setFilterPicker(null)} />}
      {creating && (
        <CreateIssue
          repo={repo.path}
          view={view}
          start={creating === true ? startFor() : creating}
          onClose={() => setCreating(null)}
          onCreated={(issue) => {
            setCursor(issue.id);
            if (prefs.tab !== "all" && !grouped({ ...view, issues: [issue] }, prefs.tab, prefs.project, NO_FILTERS, "list").length) save({ tab: "all" });
          }}
        />
      )}
      {autoOpen && <AutoSheet repo={repo.path} view={view} onChange={set} onClose={() => setAutoOpen(false)} />}
      <EditFailure />
    </>
  );
}
