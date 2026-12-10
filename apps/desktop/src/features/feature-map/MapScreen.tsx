import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureMap, type Health, type MapScreen as Screen, type MapView, type RepoInfo, type MapScreenView, type RunScope, type RepairState } from "@threadline/api-client";
import { Badge, Button, Icon, type Tone } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { QueueLine, RunsPanel, Shot } from "../../entities/run";
import { PrototypeViewer } from "./PrototypeViewer";
import { RunViewer } from "./RunViewer";
import { useRunAllRequest, useRunViewer } from "./runViewerStore";
import { batchRunning, followTarget, nextScreen, withoutBatch } from "./follow";
import { BatchSummary, RunAllButton, RunningPill } from "./RunAll";
import { canUpdateJourney, causeLabel, shownRepair } from "./living";
import { MapUpdates } from "./MapUpdates";
import { useCheckoutGate } from "./checkoutGate";
import { CheckoutCard } from "../../entities/blocker";
import styles from "./Map.module.css";

const health: Dict<Health> = {
  en: { passing: "Passing", failing: "Failing", running: "Running", changing: "Being changed", untested: "Not run yet", no_journey: "No journey" },
  ko: { passing: "통과", failing: "실패", running: "실행 중", changing: "바뀌는 중", untested: "아직 실행 안 함", no_journey: "사용 흐름 파일 없음" },
};

const repairTone: Record<RepairState, Tone> = { building: "accent", checking: "accent", passed: "ok", failed: "bad" };

const text: Dict<
  | "journeyOne" | "journeyMany" | "changedBy" | "run" | "noJourneys" | "passWhen" | "watchOut" | "checkedBy" | "changedThis" | "shipped"
  | "inProgress" | "lastRun" | "running" | "exit" | "noOutput" | "editHelp" | "editHelpEnd" | "jsonLabel" | "cancel" | "invalidJson" | "saveMap"
  | "map" | "draftAgain" | "editMap" | "heroEmpty" | "emptyHelp" | "emptyHelpEnd" | "reading" | "draft" | "screenOne" | "screenMany"
  | "failingCount" | "summary" | "empty" | "reload" | "journeysTab" | "runsTab" | "latest" | "prototype" | "watch" | "starting" | "waiting" | "stepOf"
  | "new" | "gone" | "outOfDate" | "goneBody" | "removeScreen" | "keepScreen" | "changedSince" | "updateJourney" | "updating"
  | "repair_building" | "repair_checking" | "repair_passed" | "repair_failed" | "manual"
  | "pill_building" | "pill_checking" | "pill_passed" | "pill_failed"
> = {
  en: {
    journeyOne: "{n} journey",
    journeyMany: "{n} journeys",
    changedBy: " · changed by {features}",
    run: "Run",
    noJourneys: "No journeys yet. Add them with Edit map: how to get there, the steps, when it passes and what to watch out for.",
    passWhen: "Pass when",
    watchOut: "Watch out",
    checkedBy: "Checked by",
    changedThis: "Features that changed this screen",
    shipped: "(shipped)",
    inProgress: "(in progress)",
    lastRun: "Last run: ",
    running: "running",
    exit: "exit {code}",
    noOutput: "No output.",
    editHelp: "Edit ",
    editHelpEnd: ". Each screen has a name, route, the files that make it up, and journeys with steps, a pass condition, things to watch out for and an optional command.",
    jsonLabel: "Map as JSON",
    cancel: "Cancel",
    invalidJson: "That isn’t valid JSON: {error}",
    saveMap: "Save map",
    map: "Map",
    draftAgain: "Draft again from code",
    editMap: "Edit map",
    heroEmpty: "Map your app’s screens",
    emptyHelp: "Threadline reads your routes and pages to list the screens, and your tests to suggest journeys for each. You review it, then it’s saved as ",
    emptyHelpEnd: " for the team. Each screen shows whether its journeys pass and which features changed it.",
    reading: "Reading the code…",
    draft: "Draft the map from code",
    screenOne: "{n} screen",
    screenMany: "{n} screens",
    failingCount: " · {n} failing",
    summary: "{passing} passing · {changing} being changed · {untested} not run yet",
    empty: "The map is empty.",
    reload: "Reload",
    journeysTab: "Journeys",
    runsTab: "Runs",
    latest: " · {passed} of {total} passed · {when}",
    prototype: "Prototype",
    watch: "Watch",
    starting: "Starting…",
    waiting: "Waiting",
    stepOf: "{done} of {total}",
    new: "New",
    gone: "Route gone",
    outOfDate: "Out of date",
    goneBody: "This route is gone from the code.",
    removeScreen: "Remove from map",
    keepScreen: "Keep",
    changedSince: "Changed since its last pass",
    updateJourney: "Update journey",
    updating: "Starting…",
    repair_building: "Updating the journey in {feature}…",
    repair_checking: "Running the updated journey in {feature}…",
    repair_passed: "Updated journey passes in {feature}. Ship it to keep it.",
    repair_failed: "The updated journey still fails. Review {feature}.",
    manual: "The map changes only by hand here.",
    pill_building: "Updating journey",
    pill_checking: "Checking the fix",
    pill_passed: "Fix passes",
    pill_failed: "Fix fails",
  },
  ko: {
    journeyOne: "사용 흐름 {n}개",
    journeyMany: "사용 흐름 {n}개",
    changedBy: " · {features}에서 바꾸는 중",
    run: "실행",
    noJourneys: "아직 사용 흐름이 없어요. 지도 고치기에서 가는 길, 단계, 통과 기준, 조심할 점을 넣으세요.",
    passWhen: "통과 기준",
    watchOut: "조심할 점",
    checkedBy: "점검 명령",
    changedThis: "이 화면을 바꾼 기능",
    shipped: "(출시됨)",
    inProgress: "(진행 중)",
    lastRun: "마지막 실행: ",
    running: "실행 중",
    exit: "종료 코드 {code}",
    noOutput: "출력이 없어요.",
    editHelp: "",
    editHelpEnd: " 파일을 고쳐요. 화면마다 이름, 경로, 이루는 파일, 사용 흐름(단계, 통과 기준, 조심할 점, 선택 명령)이 있어요.",
    jsonLabel: "JSON으로 본 지도",
    cancel: "취소",
    invalidJson: "올바른 JSON이 아니에요: {error}",
    saveMap: "지도 저장",
    map: "지도",
    draftAgain: "코드에서 다시 그리기",
    editMap: "지도 고치기",
    heroEmpty: "앱 화면을 지도로 그려 보세요",
    emptyHelp: "Threadline이 라우트와 페이지를 읽어 화면 목록을 만들고, 테스트를 읽어 화면마다 사용 흐름을 제안해요. 검토하고 나면 팀이 함께 보도록 ",
    emptyHelpEnd: "에 저장돼요. 화면마다 사용 흐름 통과 여부와 그 화면을 바꾼 기능이 보여요.",
    reading: "코드를 읽는 중…",
    draft: "코드에서 지도 그리기",
    screenOne: "화면 {n}개",
    screenMany: "화면 {n}개",
    failingCount: " · 실패 {n}개",
    summary: "통과 {passing} · 바뀌는 중 {changing} · 아직 실행 안 함 {untested}",
    empty: "지도가 비어 있어요.",
    reload: "다시 불러오기",
    journeysTab: "사용 흐름",
    runsTab: "실행 기록",
    latest: " · {total}단계 중 {passed}단계 통과 · {when}",
    prototype: "프로토타입",
    watch: "보기",
    starting: "시작하는 중…",
    waiting: "대기 중",
    stepOf: "{total}단계 중 {done}",
    new: "새 화면",
    gone: "사라진 경로",
    outOfDate: "변경 후 미확인",
    goneBody: "코드에서 사라진 경로",
    removeScreen: "지도에서 빼기",
    keepScreen: "유지",
    changedSince: "마지막 통과 뒤 변경",
    updateJourney: "사용 흐름 고치기",
    updating: "시작하는 중…",
    repair_building: "{feature}에서 사용 흐름 고치는 중…",
    repair_checking: "{feature}에서 고친 사용 흐름 실행 중…",
    repair_passed: "{feature}의 고친 사용 흐름 통과. 출시하면 반영",
    repair_failed: "고친 사용 흐름도 실패. {feature} 검토 필요",
    manual: "이 저장소의 지도는 직접 고칠 때만 바뀜",
    pill_building: "사용 흐름 고치는 중",
    pill_checking: "수정 확인 중",
    pill_passed: "수정 통과",
    pill_failed: "수정 실패",
  },
};

function ScreenRow({ repo, screen, view, waiting, onWatch, gate }: { repo: string; screen: Screen; view?: MapScreenView; waiting: boolean; onWatch: (screen: string, run?: string | null) => void; gate: (go: () => void) => void }) {
  const t = useT(text);
  const h = useT(health);
  const [open, setOpen] = useState(false);
  const [tab, setTab] = useState<"journeys" | "runs">("journeys");
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const viewing = useRunViewer((s) => s.screen);
  const run = useMutation({
    mutationFn: () => call("map.run", { repo, screen: screen.id }),
    onSuccess: (v) => {
      client.setQueryData(["map", repo], v);
      void client.invalidateQueries({ queryKey: ["mapRuns", repo, screen.id] });
      setOpen(true);
      setTab("runs");
      onWatch(screen.id);
    },
  });
  const done = (v: MapView) => client.setQueryData(["map", repo], v);
  const resolve = useMutation({ mutationFn: (remove: boolean) => call("map.resolve_removed", { repo, screen: screen.id, remove }), onSuccess: done });
  const repairStart = useMutation({ mutationFn: () => call("map.update_journey", { repo, screen: screen.id }), onSuccess: done });
  const repair = shownRepair(view);
  const stale = view?.out_of_date ?? [];
  const going = view?.running ?? null;
  const latest = view?.latest;
  const state = view?.health ?? "untested";
  const runnable = screen.journeys.some((j) => j.command?.trim());
  const active = view?.changed_by.filter((c) => !c.shipped) ?? [];
  return (
    <li className={styles.screen}>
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
              <code className={styles.route}>{screen.route}</code>{t.plural(screen.journeys.length, "journeyOne", "journeyMany")}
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
        {repair && <Badge tone={repairTone[repair.state]}>{t(`pill_${repair.state}`)}</Badge>}
        {view?.mark === "removed" && (
          <>
            <Button kind="ghost" disabled={resolve.isPending} onClick={() => resolve.mutate(false)}>
              {t("keepScreen")}
            </Button>
            <Button kind="ghost" disabled={resolve.isPending} onClick={() => resolve.mutate(true)}>
              {t("removeScreen")}
            </Button>
          </>
        )}
        {canUpdateJourney(view) && !going && (
          <Button kind="ghost" disabled={repairStart.isPending} onClick={() => repairStart.mutate()}>
            {repairStart.isPending ? t("updating") : t("updateJourney")}
          </Button>
        )}
        {going || state === "running" ? (
          <Button kind="ghost" onClick={() => onWatch(screen.id)}>
            {t("watch")}
          </Button>
        ) : (
          runnable && view?.mark !== "removed" && (
            <Button kind="ghost" disabled={run.isPending} onClick={() => gate(() => run.mutate())}>
              {t("run")}
            </Button>
          )
        )}
      </div>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {repairStart.error && <Notice onDismiss={() => repairStart.reset()}>{repairStart.error.message}</Notice>}
      {resolve.error && <Notice onDismiss={() => resolve.reset()}>{resolve.error.message}</Notice>}
      {open && (
        <div className={styles.detail}>
          {view?.mark === "removed" && <p className={styles.help}>{t("goneBody")}</p>}
          {repair && (
            <p className={styles.repair} role="status">
              {(repair.state === "building" || repair.state === "checking") && <span className={styles.spin} aria-hidden />}
              <button className={styles.link} onClick={() => go({ name: "feature", id: repair.feature })}>
                {t(`repair_${repair.state}`, { feature: repair.feature })}
              </button>
            </p>
          )}
          <div className={styles.tabs} role="tablist">
            <button role="tab" aria-selected={tab === "journeys"} className={styles.tab} onClick={() => setTab("journeys")}>
              {t("journeysTab")}
            </button>
            <button role="tab" aria-selected={tab === "runs"} className={styles.tab} onClick={() => setTab("runs")}>
              {t("runsTab")}
            </button>
          </div>
          {tab === "runs" && <RunsPanel repo={repo} screen={screen.id} onSent={(id: FeatureId) => go({ name: "feature", id })} onWatch={(runId) => onWatch(screen.id, runId)} onRunAgain={() => gate(() => run.mutate())} blockers={viewing !== screen.id} />}
          {tab === "journeys" && screen.journeys.length === 0 && <p className={styles.help}>{t("noJourneys")}</p>}
          {tab === "journeys" && screen.journeys.map((j, i) => (
            <div key={i} className={styles.journey}>
              <span className={styles.journeyName}>{j.name}</span>
              {j.steps.length > 0 && (
                <ol className={styles.steps}>
                  {j.steps.map((s, k) => (
                    <li key={k}>{s}</li>
                  ))}
                </ol>
              )}
              <dl className={styles.facts}>
                {j.pass_when && (
                  <>
                    <dt>{t("passWhen")}</dt>
                    <dd>{j.pass_when}</dd>
                  </>
                )}
                {j.watch_out && (
                  <>
                    <dt>{t("watchOut")}</dt>
                    <dd>{j.watch_out}</dd>
                  </>
                )}
                {j.command && (
                  <>
                    <dt>{t("checkedBy")}</dt>
                    <dd>
                      <code>{j.command}</code>
                    </dd>
                  </>
                )}
              </dl>
            </div>
          ))}
          {tab === "journeys" && stale.length > 0 && (
            <div className={styles.changes}>
              <span className={styles.label}>{t("changedSince")}</span>
              {stale.map((c) =>
                c.feature ? (
                  <button key={`${c.commit}-${c.feature}`} className={styles.link} onClick={() => c.feature && go({ name: "feature", id: c.feature })}>
                    {causeLabel(c)}
                  </button>
                ) : (
                  <code key={c.commit ?? c.title} className={styles.cause}>
                    {causeLabel(c)}
                  </code>
                ),
              )}
            </div>
          )}
          {tab === "journeys" && (view?.changed_by.length ?? 0) > 0 && (
            <div className={styles.changes}>
              <span className={styles.label}>{t("changedThis")}</span>
              {view?.changed_by.map((c) => (
                <button key={c.feature} className={styles.link} onClick={() => go({ name: "feature", id: c.feature })}>
                  {c.feature} · {c.title} {c.shipped ? t("shipped") : t("inProgress")}
                </button>
              ))}
            </div>
          )}
          {tab === "journeys" && view?.last_run && (
            <details className={styles.output}>
              <summary>
                {t("lastRun")}
                <code>{view.last_run.command}</code> · {view.last_run.running ? t("running") : t("exit", { code: view.last_run.exit_code ?? "?" })}
              </summary>
              <pre data-selectable>{view.last_run.output.slice(-6000) || t("noOutput")}</pre>
            </details>
          )}
        </div>
      )}
    </li>
  );
}

function Editor({ repo, map, onDone }: { repo: string; map: FeatureMap; onDone: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const [json, setJson] = useState(() => JSON.stringify(map, null, 2));
  const [parseError, setParseError] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: (m: FeatureMap) => call("map.save", { repo, map: m }),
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

export function MapScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const map = useQuery({
    queryKey: ["map", repo.path],
    queryFn: () => call("map.get", { repo: repo.path }),
    refetchInterval: (q) => (q.state.data?.screens.some((s) => s.running || s.health === "running") || q.state.data?.queue.current ? 1000 : 3000),
  });
  const [editing, setEditing] = useState<FeatureMap | null>(null);
  const [prototype, setPrototype] = useState(false);
  const go = useRoute((s) => s.go);
  const viewing = useRunViewer((s) => s.screen);
  const follow = useRunViewer((s) => s.follow);
  const closedFor = useRunViewer((s) => s.closedFor);
  const openViewer = useRunViewer((s) => s.open);
  const closeViewer = useRunViewer((s) => s.close);
  useEffect(() => () => closeViewer(), [repo.path, closeViewer]);
  const draft = useMutation({ mutationFn: () => call("map.draft", { repo: repo.path }), onSuccess: (m) => setEditing(m) });
  const checkout = useCheckoutGate(repo.path);
  const gate = (go: () => void) => void checkout.gate(go);
  const followed = useMutation({
    mutationFn: () => call("map.follow", { repo: repo.path }),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["map", repo.path] }),
  });
  const follow_ = followed.mutate;
  useEffect(() => follow_(), [repo.path, follow_]);
  const runAgain = useMutation({
    mutationFn: (screen: string) => call("map.run", { repo: repo.path, screen }),
    onSuccess: (m, screen) => {
      client.setQueryData(["map", repo.path], m);
      void client.invalidateQueries({ queryKey: ["mapRuns", repo.path, screen] });
    },
  });
  const setQueue = (queue: MapView["queue"]) => client.setQueryData<MapView>(["map", repo.path], (old) => (old ? { ...old, queue } : old));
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

  const asked = useRunAllRequest((s) => s.scope);
  const checkFirst = checkout.gate;
  useEffect(() => {
    if (!asked || !v?.exists) return;
    const scope = useRunAllRequest.getState().take();
    if (scope) void checkFirst(() => runAll.mutate(scope));
  }, [asked, v?.exists, runAll, checkFirst]);

  const target = followTarget(v);
  const seen = useRef(new Set<string>());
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
        crumbs={[{ label: t("map") }]}
        right={
          v?.exists &&
          !editing && (
            <span className={styles.headActions}>
              {target && (
                <RunningPill
                  batch={going ? batch : null}
                  screen={nameOf(target.screen)}
                  step={targetView?.running?.step ?? null}
                  watching={viewing === target.screen}
                  onWatch={() => openViewer(target.screen, null, true)}
                  onStop={() => stopAll.mutate()}
                  stopping={stopAll.isPending || !!batch?.stopped}
                />
              )}
              <Button kind="ghost" onClick={() => setPrototype(true)}>
                {t("prototype")}
              </Button>
              <Button kind="ghost" onClick={() => draft.mutate()} disabled={draft.isPending}>
                {t("draftAgain")}
              </Button>
              <Button onClick={() => setEditing(v.map)}>{t("editMap")}</Button>
              {runnable && !going && <RunAllButton onRun={(s) => gate(() => runAll.mutate(s))} busy={runAll.isPending || checkout.checking} failing={count("failing")} />}
            </span>
          )
        }
      />
      <div className={styles.layout}>
      <div className={styles.page}>
        {map.error && <Notice>{map.error.message}</Notice>}
        {draft.error && <Notice onDismiss={() => draft.reset()}>{draft.error.message}</Notice>}
        {followed.error && <Notice onDismiss={() => followed.reset()}>{followed.error.message}</Notice>}
        {checkout.asking && <CheckoutCard repo={repo.path} view={checkout.asking} onUpdated={checkout.updated} onRunAnyway={checkout.runAnyway} onDismiss={checkout.dismiss} />}
        {runAll.error && <Notice onDismiss={() => runAll.reset()}>{runAll.error.message}</Notice>}
        {stopAll.error && <Notice onDismiss={() => stopAll.reset()}>{stopAll.error.message}</Notice>}
        {editing ? (
          <Editor key={JSON.stringify(editing).length} repo={repo.path} map={editing} onDone={() => setEditing(null)} />
        ) : v && !v.exists ? (
          <div className={styles.empty}>
            <h1 className={styles.hero}>{t("heroEmpty")}</h1>
            <p className={styles.help}>
              {t("emptyHelp")}
              <code>threadline/map.json</code>
              {t("emptyHelpEnd")}
            </p>
            <Button kind="primary" onClick={() => draft.mutate()} disabled={draft.isPending}>
              {draft.isPending ? t("reading") : t("draft")}
            </Button>
          </div>
        ) : (
          v && (
            <>
              <section>
                <h1 className={styles.hero}>
                  {t.plural(all.length, "screenOne", "screenMany")}
                  {count("failing") > 0 && <span className={styles.failing}>{t("failingCount", { n: count("failing") })}</span>}
                </h1>
                <p className={styles.help}>
                  {t("summary", { passing: count("passing"), changing: count("changing"), untested: count("untested") })}
                </p>
                {!v.living.follows && <p className={styles.help}>{t("manual")}</p>}
                <QueueLine repo={repo.path} queue={withoutBatch(v.queue)} />
              </section>
              <MapUpdates repo={repo.path} view={v} />
              {batch && batch.finished_ms !== null && (
                <BatchSummary batch={batch} onWatch={(screen, run) => openViewer(screen, run, false)} onDismiss={() => clearBatch.mutate()} onAgain={() => gate(() => runAll.mutate("failing"))} />
              )}
              {v.map.areas.map((a) => (
                <section key={a.name} className={styles.area}>
                  <h2 className={styles.areaTitle}>{a.name}</h2>
                  <ul className={styles.card}>
                    {a.screens.map((s) => (
                      <ScreenRow key={s.id} repo={repo.path} screen={s} view={v.screens.find((x) => x.id === s.id)} waiting={waitingIds.has(s.id)} onWatch={watch} gate={gate} />
                    ))}
                  </ul>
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
      {viewing && (
        <RunViewer
          repo={repo.path}
          screenName={screenName}
          followKey={target?.key ?? null}
          followable={!!target}
          expectRun={!!target && follow}
          onSent={(id: FeatureId) => go({ name: "feature", id })}
          onRunAgain={() => gate(() => runAgain.mutate(viewing))}
        />
      )}
      </div>
    </>
  );
}
