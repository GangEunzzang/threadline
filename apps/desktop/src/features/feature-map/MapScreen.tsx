import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureMap, type Health, type MapArea, type MapScreen as Screen, type MapView, type RepoInfo, type MapScreenView, type ReadyGoal, type RunScope } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { QueueLine, Shot } from "../../entities/run";
import { useMapFocus } from "../../entities/map";
import { TidyButton, TidyReview } from "../../entities/tidy";
import { RulesHere } from "../../entities/rule";
import { PrototypeViewer } from "./PrototypeViewer";
import { RunViewer } from "./RunViewer";
import { useRunAllRequest, useRunViewer } from "./runViewerStore";
import { batchRunning, followTarget, nextScreen, withoutBatch } from "./follow";
import { BatchSummary, RunAllButton, RunningPill } from "./RunAll";
import { MapUpdates } from "./MapUpdates";
import { PhotosStrip, ScreenPhoto, useTakePhotos } from "./Photos";
import { useCheckoutGate } from "./checkoutGate";
import { CheckoutCard, FixedOnMac, GetReadyPanel, showsHere, useReadyGate } from "../../entities/blocker";
import { cardState } from "./cardState";
import { ChangeBadge } from "./ChangeBadge";
import { healthText, mapText } from "./mapText";
import { useMapLayout, type MapLayout } from "./mapLayout";
import { ActionErrors, RunAction, ScreenDetail, StateActions, useScreenActions, type DetailTab } from "./ScreenParts";
import { MapEditor } from "./MapEditor";
import { treeRows } from "./mapTree";
import styles from "./Map.module.css";

type RowProps = { repo: string; screen: Screen; view?: MapScreenView; waiting: boolean; onWatch: (screen: string, run?: string | null) => void; gate: Gate };
export type Gate = (goal: ReadyGoal, go: () => void) => void;

function ScreenRow({ repo, screen, view, waiting, onWatch, gate, focused = false, depth = 0 }: RowProps & { focused?: boolean; depth?: number }) {
  const t = useT(mapText);
  const h = useT(healthText);
  const [open, setOpen] = useState(focused);
  const [tab, setTab] = useState<DetailTab>("journeys");
  const actions = useScreenActions(repo, screen.id, () => {
    setOpen(true);
    setTab("runs");
    onWatch(screen.id);
  });
  const stale = view?.out_of_date ?? [];
  const going = view?.running ?? null;
  const latest = view?.latest;
  const state = view?.health ?? "untested";
  const active = view?.changed_by.filter((c) => !c.shipped) ?? [];
  return (
    <li className={styles.screen} data-depth={depth || undefined}>
      <div className={styles.screenRow}>
        <button className={styles.screenMain} aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className={styles.chev} aria-hidden>
            <Icon name="chev" size={12} />
          </span>
          {latest?.cover && <Shot repo={repo} run={latest.id} name={latest.cover} className={styles.cover} alt="" />}
          <span className={styles.screenText}>
            <span className={styles.screenName}>
              {screen.name}
              {view?.mark === "new" && <Badge tone="accent">{t("new")}</Badge>}
              {view?.mark === "removed" && <Badge tone="bad">{t("gone")}</Badge>}
              {stale.length > 0 && view?.mark !== "removed" && <Badge tone="you">{t("outOfDate")}</Badge>}
            </span>
            <span className={styles.screenMeta}>
              <code className={styles.route}>{screen.route}</code>
              {t.plural(screen.journeys.length, "journeyOne", "journeyMany")}
              {active.length > 0 && t("changedBy", { features: active.map((c) => c.feature).join(", ") })}
              {latest && !latest.running && latest.steps > 0 && t("latest", { passed: latest.steps_passed, total: latest.steps, when: ago(Number(latest.started_ms)) })}
            </span>
          </span>
        </button>
        {going ? (
          <span className={styles.now} role="status">
            <span className={styles.spin} aria-hidden />
            <span className={styles.nowStep}>{going.step ?? t("starting")}</span>
            {going.total > 0 && <span className={styles.nowCount}>{t("stepOf", { done: going.done, total: going.total })}</span>}
          </span>
        ) : waiting ? (
          <span className={`${styles.health} ${styles.untested}`}>{t("waiting")}</span>
        ) : (
          <span className={`${styles.health} ${styles[state]}`}>{h(state)}</span>
        )}
        <ChangeBadge repo={repo} screen={screen.id} name={screen.name} view={view} inline />
        <StateActions view={view} actions={actions} />
        <RunAction screen={screen} view={view} actions={actions} onWatch={() => onWatch(screen.id)} gate={gate} />
      </div>
      <ActionErrors actions={actions} />
      {open && <ScreenDetail repo={repo} screen={screen} view={view} tab={tab} onTab={setTab} onWatch={(run) => onWatch(screen.id, run)} onRunAgain={() => gate({ kind: "screen", screen: screen.id }, () => actions.run.mutate())} />}
    </li>
  );
}

const toneClass = { ok: styles.dotOk, bad: styles.dotBad, accent: styles.dotAccent, you: styles.dotYou, none: styles.dotNone };

function ScreenCard({ repo, screen, view, waiting, onWatch, gate, selected, onSelect, onRan, parent }: RowProps & { selected: boolean; onSelect: () => void; onRan: () => void; parent: Screen | null }) {
  const t = useT(mapText);
  const h = useT(healthText);
  const actions = useScreenActions(repo, screen.id, () => {
    onRan();
    onWatch(screen.id);
  });
  const s = cardState(view, waiting);
  const health: Health = view?.health ?? "untested";
  const word = s.word === "new" || s.word === "gone" || s.word === "outOfDate" || s.word === "waiting" ? t(s.word) : h(s.word);
  const cover = view?.latest?.cover;
  const features = view?.changed_by ?? [];
  const going = !!view?.running || health === "running";
  return (
    <li className={styles.tile} data-selected={selected || undefined} data-going={going || undefined}>
      <button className={styles.tileMain} aria-expanded={selected} onClick={onSelect}>
        <span className={styles.thumb}>
          {cover && view?.latest ? (
            <Shot repo={repo} run={view.latest.id} name={cover} className={styles.thumbImg} alt="" />
          ) : view?.photo ? (
            <ScreenPhoto repo={repo} screen={screen.id} at={view.photo} className={styles.thumbImg} alt="" />
          ) : (
            <span className={styles.thumbEmpty} aria-hidden>
              <Icon name="image" size={20} />
            </span>
          )}
        </span>
        <span className={styles.cap}>
          <span className={`${styles.dot} ${toneClass[s.tone]}`} aria-hidden />
          <span className={styles.tileName} title={parent ? `${parent.name} › ${screen.name}` : screen.name}>
            {screen.name}
          </span>
          <span className={styles.tileState}>{s.count ?? word}</span>
        </span>
        <span className={styles.tileMeta}>
          <span className={styles.tileRouteLine}>
            {parent && <span className={styles.tileCrumb}>{parent.name} ›</span>}
            <code className={styles.tileRoute}>{screen.route}</code>
          </span>
          {screen.kind === "modal" && <span>{t("modal")}</span>}
          {view?.running ? (
            <span className={styles.tileStep} role="status">
              {view.running.step ?? t("starting")}
            </span>
          ) : (
            (s.count !== null || s.word !== health) && <span>{h(health)}</span>
          )}
          {features.length > 0 && <span className={styles.tileFeatures}>{features.length > 2 ? t.plural(features.length, "featureOne", "featureMany") : features.map((c) => c.feature).join(" · ")}</span>}
        </span>
      </button>
      <ChangeBadge repo={repo} screen={screen.id} name={screen.name} view={view} />
      <span className={styles.tileActions}>
        <RunAction screen={screen} view={view} actions={actions} onWatch={() => onWatch(screen.id)} gate={gate} />
      </span>
      {(view?.mark === "removed" || view?.repair || (view?.out_of_date.length ?? 0) > 0) && (
        <span className={styles.tileFoot}>
          <StateActions view={view} actions={actions} />
        </span>
      )}
      <ActionErrors actions={actions} />
    </li>
  );
}

function SelectedPanel({ repo, screen, view, tab, onTab, onClose, onWatch, gate }: { repo: string; screen: Screen; view?: MapScreenView; tab: DetailTab; onTab: (t: DetailTab) => void; onClose: () => void; onWatch: (screen: string, run?: string | null) => void; gate: Gate }) {
  const t = useT(mapText);
  const go = useRoute((s) => s.go);
  const ref = useRef<HTMLElement>(null);
  const runAgain = useScreenActions(repo, screen.id, () => onWatch(screen.id));
  useEffect(() => {
    ref.current?.scrollIntoView?.({ block: "nearest" });
  }, [screen.id]);
  return (
    <section ref={ref} className={styles.selected} aria-label={screen.name}>
      <div className={styles.selectedHead}>
        <span className={styles.selectedName}>{screen.name}</span>
        <code className={styles.route}>{screen.route}</code>
        <span className={styles.screenMeta}>{t.plural(screen.journeys.length, "journeyOne", "journeyMany")}</span>
        <span className={styles.spacer} />
        <Button kind="ghost" onClick={() => go({ name: "screen", screen: screen.id })}>
          {t("screenPage")}
        </Button>
        <Button kind="ghost" aria-label={t("close")} title={t("close")} icon={<Icon name="x" size={14} />} onClick={onClose} />
      </div>
      <ActionErrors actions={runAgain} />
      <ScreenDetail repo={repo} screen={screen} view={view} tab={tab} onTab={onTab} onWatch={(run) => onWatch(screen.id, run)} onRunAgain={() => gate({ kind: "screen", screen: screen.id }, () => runAgain.run.mutate())} />
    </section>
  );
}

function AreaGrid({ repo, area, views, waitingIds, onWatch, gate, selected, onSelect, tab, onTab }: { repo: string; area: MapArea; views: MapScreenView[]; waitingIds: Set<string>; onWatch: RowProps["onWatch"]; gate: RowProps["gate"]; selected: string | null; onSelect: (id: string | null, tab?: DetailTab) => void; tab: DetailTab; onTab: (t: DetailTab) => void }) {
  const picked = area.screens.find((s) => s.id === selected);
  return (
    <>
      <ul className={styles.grid}>
        {treeRows(area.screens).map(({ screen: s, parent }) => (
          <ScreenCard
            key={s.id}
            repo={repo}
            screen={s}
            parent={parent}
            view={views.find((x) => x.id === s.id)}
            waiting={waitingIds.has(s.id)}
            onWatch={onWatch}
            gate={gate}
            selected={selected === s.id}
            onSelect={() => onSelect(selected === s.id ? null : s.id)}
            onRan={() => onSelect(s.id, "runs")}
          />
        ))}
      </ul>
      {picked && <SelectedPanel repo={repo} screen={picked} view={views.find((x) => x.id === picked.id)} tab={tab} onTab={onTab} onClose={() => onSelect(null)} onWatch={onWatch} gate={gate} />}
    </>
  );
}

function AreaHead({ area, views, rules }: { area: MapArea; views: MapScreenView[]; rules: ReactNode }) {
  const t = useT(mapText);
  const ids = new Set(area.screens.map((s) => s.id));
  const mine = views.filter((v) => ids.has(v.id));
  const passing = mine.filter((v) => v.health === "passing").length;
  const failing = mine.filter((v) => v.health === "failing").length;
  const journeys = area.screens.reduce((n, s) => n + s.journeys.length, 0);
  return (
    <header className={styles.areaHead}>
      <h2 className={styles.areaTitle}>{area.name}</h2>
      <span className={styles.areaCount}>
        {t.plural(area.screens.length, "screenOne", "screenMany")}
        {journeys > 0 && ` · ${t.plural(journeys, "journeyOne", "journeyMany")}`}
      </span>
      <span className={styles.spacer} />
      {passing > 0 && (
        <span className={styles.areaHealth}>
          <span className={`${styles.dot} ${styles.dotOk}`} aria-hidden />
          {t("passingCount", { n: passing })}
        </span>
      )}
      {failing > 0 && (
        <span className={styles.areaHealth}>
          <span className={`${styles.dot} ${styles.dotBad}`} aria-hidden />
          {t("failingCount", { n: failing })}
        </span>
      )}
      {rules}
    </header>
  );
}

function LayoutSwitch({ layout, onChange }: { layout: MapLayout; onChange: (l: MapLayout) => void }) {
  const t = useT(mapText);
  return (
    <span className={styles.segment} role="radiogroup" aria-label={t("layout")}>
      {(["grid", "list"] as const).map((l) => (
        <button key={l} role="radio" aria-checked={layout === l} className={layout === l ? styles.segOn : styles.seg} onClick={() => onChange(l)}>
          {t(l)}
        </button>
      ))}
    </span>
  );
}

function Editor({ repo, map, onDone }: { repo: string; map: FeatureMap; onDone: () => void }) {
  const t = useT(mapText);
  const client = useQueryClient();
  const [json, setJson] = useState(() => JSON.stringify(map, null, 2));
  const [parseError, setParseError] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: (m: FeatureMap) => call("map.save", { repo, map: m, drafted: null }),
    onSuccess: (v) => {
      client.setQueryData(["map", repo], v);
      onDone();
    },
  });
  return (
    <section className={styles.editor}>
      <p className={styles.help}>
        {t("editHelp")}
        <code>threadline/map.json</code>
        {t("editHelpEnd")}
      </p>
      <textarea className={styles.json} value={json} spellCheck={false} onChange={(e) => setJson(e.target.value)} aria-label={t("jsonLabel")} />
      {(parseError || save.error) && <Notice onDismiss={() => (setParseError(null), save.reset())}>{parseError ?? save.error?.message ?? ""}</Notice>}
      <span className={styles.editorActions}>
        <Button kind="ghost" onClick={onDone}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          disabled={save.isPending}
          onClick={() => {
            try {
              save.mutate(JSON.parse(json) as FeatureMap);
            } catch (e) {
              setParseError(t("invalidJson", { error: (e as Error).message }));
            }
          }}
        >
          {t("saveMap")}
        </Button>
      </span>
    </section>
  );
}

function Skeleton() {
  return (
    <div className={styles.grid} aria-hidden>
      {[0, 1, 2, 3].map((i) => (
        <span key={i} className={styles.tileSkeleton}>
          <span className={styles.thumb} />
          <span className={styles.skeletonBar} />
        </span>
      ))}
    </div>
  );
}

export function ScreenMap({ repo, tabs }: { repo: RepoInfo; tabs?: ReactNode }) {
  const t = useT(mapText);
  const client = useQueryClient();
  const map = useQuery({
    queryKey: ["map", repo.path],
    queryFn: () => call("map.get", { repo: repo.path }),
    refetchInterval: (q) => (q.state.data?.screens.some((s) => s.running || s.health === "running") || q.state.data?.queue.current || q.state.data?.queue.ready || q.state.data?.photos?.phase === "starting" || q.state.data?.photos?.phase === "taking" ? 1000 : 3000),
  });
  const [editing, setEditing] = useState<{ map: FeatureMap; drafted: boolean; json?: boolean } | null>(null);
  const [prototype, setPrototype] = useState(false);
  const [tidying, setTidying] = useState(false);
  const layout = useMapLayout((s) => s.layout);
  const setLayout = useMapLayout((s) => s.setLayout);
  const [selected, setSelected] = useState<string | null>(() => useMapFocus.getState().take());
  const [tab, setTab] = useState<DetailTab>("journeys");
  const select = (id: string | null, next: DetailTab = "journeys") => {
    setSelected(id);
    setTab(next);
  };
  const go = useRoute((s) => s.go);
  const viewing = useRunViewer((s) => s.screen);
  const follow = useRunViewer((s) => s.follow);
  const closedFor = useRunViewer((s) => s.closedFor);
  const openViewer = useRunViewer((s) => s.open);
  const closeViewer = useRunViewer((s) => s.close);
  const seen = useRef(new Set<string>());
  useEffect(
    () => () => {
      closeViewer();
      seen.current.clear();
    },
    [repo.path, closeViewer],
  );
  const [noRoutes, setNoRoutes] = useState(false);
  const [dismissed, setDismissed] = useState(false);
  const draft = useMutation({
    mutationFn: () => call("map.draft", { repo: repo.path }),
    onSuccess: (m) => {
      const found = m.areas.some((a) => a.screens.length > 0);
      setNoRoutes(!found);
      if (found) setEditing({ map: m, drafted: true });
    },
  });
  const checkout = useCheckoutGate(repo.path);
  const setQueue = useCallback((queue: MapView["queue"]) => client.setQueryData<MapView>(["map", repo.path], (old) => (old ? { ...old, queue } : old)), [client, repo.path]);
  const ready = useReadyGate(repo.path, setQueue);
  const readyGate = ready.gate;
  const checkFirst = checkout.gate;
  const gate: Gate = useCallback((goal, go) => void checkFirst(() => void readyGate(goal, go)), [checkFirst, readyGate]);
  const followed = useMutation({
    mutationFn: () => call("map.follow", { repo: repo.path }),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["map", repo.path] }),
  });
  const follow_ = followed.mutate;
  useEffect(() => follow_(), [repo.path, follow_]);
  const autoDrafted = useRef<string | null>(null);
  const settled = followed.isSuccess || followed.isError;
  const missing = map.data && !map.data.exists && !map.isFetching;
  const draft_ = draft.mutate;
  useEffect(() => {
    if (!settled || !missing || editing || autoDrafted.current === repo.path) return;
    autoDrafted.current = repo.path;
    draft_();
  }, [settled, missing, editing, repo.path, draft_]);
  const runAgain = useMutation({
    mutationFn: (screen: string) => call("map.run", { repo: repo.path, screen }),
    onSuccess: (m, screen) => {
      client.setQueryData(["map", repo.path], m);
      void client.invalidateQueries({ queryKey: ["mapRuns", repo.path, screen] });
    },
  });
  const runAll = useMutation({
    mutationFn: (scope: RunScope) => call("map.run_all", { repo: repo.path, scope }),
    onSuccess: (q) => {
      setQueue(q);
      useRunViewer.setState({ follow: true, closedFor: null });
      void client.invalidateQueries({ queryKey: ["map", repo.path] });
    },
  });
  const stopAll = useMutation({ mutationFn: () => call("map.stop_all", { repo: repo.path }), onSuccess: setQueue });
  const clearBatch = useMutation({ mutationFn: () => call("map.clear_batch", { repo: repo.path }), onSuccess: setQueue });
  const v: MapView | undefined = map.data;
  const photos = useTakePhotos(repo.path);

  const asked = useRunAllRequest((s) => s.scope);
  useEffect(() => {
    if (!asked || !v?.exists) return;
    const scope = useRunAllRequest.getState().take();
    if (scope) gate({ kind: "all", scope }, () => runAll.mutate(scope));
  }, [asked, v?.exists, runAll, gate]);

  const target = followTarget(v);
  const targetScreen = target?.screen;
  const targetKey = target?.key;
  useEffect(() => {
    if (!targetScreen || !targetKey) return;
    const next = nextScreen({ screen: targetScreen, key: targetKey }, viewing, follow, closedFor, seen.current.has(targetKey));
    seen.current.add(targetKey);
    if (next) openViewer(next, null, true);
  }, [targetScreen, targetKey, viewing, follow, closedFor, openViewer]);

  const all = v?.screens ?? [];
  const count = (h: Health) => all.filter((s) => s.health === h).length;
  const nameOf = (id: string | null | undefined) => v?.map.areas.flatMap((a) => a.screens).find((s) => s.id === id)?.name ?? id ?? "";
  const screenName = nameOf(viewing);
  const batch = v?.queue.batch ?? null;
  const going = batchRunning(batch);
  const targetView = target ? all.find((s) => s.id === target.screen) : undefined;
  const waitingIds = new Set((v?.queue.waiting ?? []).filter((r) => !r.feature).map((r) => r.screen));
  const watch = (screen: string, run: string | null = null) => openViewer(screen, run, run === null && (!target || target.screen === screen));
  const runnable = v?.map.areas.some((a) => a.screens.some((s) => s.journeys.some((j) => j.command?.trim()))) ?? false;

  return (
    <>
      <ScreenHeader
        crumbs={editing ? [{ label: t("map") }, { label: t("editMap") }] : [{ label: t("map") }]}
        right={
          (tabs || (v?.exists && !editing)) && (
            <span className={styles.headActions}>
              {tabs}
              {v?.exists && !editing && (
                <>
              {target && (
                <RunningPill
                  batch={going ? batch : null}
                  screen={nameOf(target.screen)}
                  step={targetView?.running?.step ?? null}
                  watching={viewing === target.screen}
                  onWatch={() => openViewer(target.screen, null, true)}
                  onStop={() => stopAll.mutate()}
                  stopping={stopAll.isPending || !!batch?.stopped}
                  paused={v.queue.ready?.goal.kind === "resume"}
                />
              )}
              <TidyButton repo={repo.path} onOpen={() => setTidying(true)} />
              {v.can_photo && !v.photos && all.some((s) => s.photo !== null || s.latest?.cover) && (
                <Button kind="ghost" disabled={photos.take.isPending} onClick={() => photos.take.mutate()}>
                  {t("photos")}
                </Button>
              )}
              <Button kind="ghost" onClick={() => setPrototype(true)}>
                {t("prototype")}
              </Button>
              <Button kind="ghost" onClick={() => draft.mutate()} disabled={draft.isPending}>
                {t("draftAgain")}
              </Button>
              <Button onClick={() => setEditing({ map: v.map, drafted: false })}>{t("editMap")}</Button>
              {runnable && !going && <RunAllButton onRun={(s) => gate({ kind: "all", scope: s }, () => runAll.mutate(s))} busy={runAll.isPending || checkout.checking || ready.checking || !!v.queue.ready} failing={count("failing")} />}
                </>
              )}
            </span>
          )
        }
      />
      <div className={styles.layout}>
        <div className={`${styles.page} ${layout === "grid" ? styles.pageWide : ""}`}>
          {map.error && <Notice>{map.error.message}</Notice>}
          {draft.error && <Notice onDismiss={() => draft.reset()}>{draft.error.message}</Notice>}
          {followed.error && <Notice onDismiss={() => followed.reset()}>{followed.error.message}</Notice>}
          {checkout.asking && <CheckoutCard repo={repo.path} view={checkout.asking} error={checkout.error} onUpdated={checkout.updated} onRunAnyway={checkout.runAnyway} onDismiss={checkout.dismiss} />}
          {v && showsHere(v.queue.ready, null) && <GetReadyPanel repo={repo.path} view={v.queue.ready} onQueue={setQueue} />}
          {v && !v.queue.ready && <FixedOnMac repo={repo.path} notes={v.queue.fixed} />}
          {ready.error && <Notice onDismiss={ready.clearError}>{ready.error}</Notice>}
          {runAll.error && <Notice onDismiss={() => runAll.reset()}>{runAll.error.message}</Notice>}
          {stopAll.error && <Notice onDismiss={() => stopAll.reset()}>{stopAll.error.message}</Notice>}
          {((!v && !map.error) || (v && !v.exists && !editing && !noRoutes && !dismissed && !draft.error)) && <Skeleton />}
          {editing?.json ? (
            <Editor key={JSON.stringify(editing.map).length} repo={repo.path} map={editing.map} onDone={() => setEditing(null)} />
          ) : editing ? (
            <MapEditor repo={repo.path} map={editing.map} drafted={editing.drafted} onJson={(m) => setEditing({ map: m, drafted: editing.drafted, json: true })}
              onDone={() => {
                setEditing(null);
                setDismissed(!v?.exists);
              }}
            />
          ) : v && !v.exists && (noRoutes || dismissed || draft.error) ? (
            <div className={styles.empty}>
              <span className={styles.emptyIcon}>
                <Icon name="globe" size={20} />
              </span>
              <h1 className={styles.hero}>{t("heroEmpty")}</h1>
              {noRoutes && <p className={styles.help}>{t("noRoutes")}</p>}
              <p className={styles.help}>
                {t("emptyHelp")}
                <code>threadline/map.json</code>
                {t("emptyHelpEnd")}
              </p>
              <Button kind="primary" size="large" onClick={() => draft.mutate()} disabled={draft.isPending}>
                {draft.isPending ? t("reading") : t("draft")}
              </Button>
            </div>
          ) : (
            v?.exists && (
              <>
                <section className={styles.summary}>
                  <div className={styles.summaryText}>
                    <div className={styles.heroRow}>
                      <h1 className={styles.hero}>{t.plural(all.length, "screenOne", "screenMany")}</h1>
                      {count("failing") > 0 && <Badge tone="bad">{t("failingCount", { n: count("failing") })}</Badge>}
                    </div>
                    <p className={styles.help}>{t("summary", { passing: count("passing"), changing: count("changing"), untested: count("untested") })}</p>
                    {!v.living.follows && <p className={styles.help}>{t("manual")}</p>}
                  </div>
                  {all.length > 0 && <LayoutSwitch layout={layout} onChange={setLayout} />}
                </section>
                <PhotosStrip repo={repo.path} view={v} {...photos} />
                <QueueLine repo={repo.path} queue={withoutBatch(v.queue)} />
                <MapUpdates repo={repo.path} view={v} />
                {batch && batch.finished_ms !== null && (
                  <BatchSummary batch={batch} onWatch={(screen, run) => openViewer(screen, run, false)} onDismiss={() => clearBatch.mutate()} onAgain={() => gate({ kind: "all", scope: "failing" }, () => runAll.mutate("failing"))} />
                )}
                {v.map.areas.map((a, i) => (
                  <section key={`${i}-${a.name}`} className={styles.area} aria-label={a.name}>
                    <AreaHead area={a} views={v.screens} rules={<RulesHere repo={repo.path} where={{ area: a.name }} folded />} />
                    {layout === "grid" ? (
                      <AreaGrid repo={repo.path} area={a} views={v.screens} waitingIds={waitingIds} onWatch={watch} gate={gate} selected={selected} onSelect={select} tab={tab} onTab={setTab} />
                    ) : (
                      <ul className={styles.card}>
                        {treeRows(a.screens).map(({ screen: s, depth }) => (
                          <ScreenRow key={s.id} repo={repo.path} screen={s} depth={depth} view={v.screens.find((x) => x.id === s.id)} waiting={waitingIds.has(s.id)} onWatch={watch} gate={gate} focused={selected === s.id} />
                        ))}
                      </ul>
                    )}
                  </section>
                ))}
                {v.map.areas.length === 0 && (
                  <div className={styles.empty}>
                    <p className={styles.help}>{t("empty")}</p>
                    <Button onClick={() => void client.invalidateQueries({ queryKey: ["map", repo.path] })}>{t("reload")}</Button>
                  </div>
                )}
              </>
            )
          )}
        </div>
        {prototype && <PrototypeViewer repo={repo.path} onClose={() => setPrototype(false)} />}
        {tidying && <TidyReview repo={repo.path} from="map" onClose={() => setTidying(false)} />}
        {viewing && (
          <RunViewer
            repo={repo.path}
            screenName={screenName}
            followKey={target?.key ?? null}
            followable={!!target}
            expectRun={!!target && follow}
            photo={all.find((s) => s.id === viewing)?.photo ?? null}
            onSent={(id: FeatureId) => go({ name: "feature", id })}
            onRunAgain={() => gate({ kind: "screen", screen: viewing }, () => runAgain.mutate(viewing))}
            paused={(v?.queue.ready?.goal.kind === "resume" || v?.queue.ready?.goal.kind === "again") && v.queue.ready.goal.screen === viewing}
          />
        )}
      </div>
    </>
  );
}
