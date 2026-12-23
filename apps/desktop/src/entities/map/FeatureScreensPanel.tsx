import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useState } from "react";
import { call, type FeatureId, type FeatureScreen, type FeatureScreens, type QueueView, type Region, type RunSummary } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { GetReadyPanel, showsHere, useReadyGate } from "../blocker";
import { Shot } from "../run";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ago } from "../../shared/time";
import { CodeChanged } from "./CodeChanged";
import { DiffShot } from "./DiffShot";
import { useMapFocus } from "./focus";
import { journeyResult } from "./journeyResult";
import { ScreenCompare } from "./ScreenCompare";
import { changedPercent, groupScreens } from "./visual";
import styles from "./MapLinks.module.css";

const text: Dict<
  | "title" | "help" | "before" | "after" | "noBefore" | "noAfter" | "newScreen" | "journeys" | "added" | "updated" | "noJourneys"
  | "passed" | "failed" | "running" | "notRun" | "steps" | "onMap" | "page" | "loading" | "noMap" | "openMap" | "noScreens" | "run" | "queued" | "repo"
  | "changedBy" | "notOnRepo" | "compare" | "sameOne" | "sameMany" | "autoTitle" | "autoBody" | "autoOn" | "turningOn"
> = {
  en: {
    title: "Screens this changed",
    help: "Each screen as this feature leaves it, next to the newest capture on the repository.",
    before: "Before",
    after: "After",
    noBefore: "No run on the repository yet",
    notOnRepo: "Not on the repository",
    noAfter: "Not run in this feature yet",
    newScreen: "New screen",
    journeys: "Journeys",
    added: "Added",
    updated: "Updated",
    noJourneys: "No journey added or changed",
    passed: "Passed",
    failed: "Failed",
    running: "Running",
    notRun: "Not run yet",
    steps: "{passed}/{total}",
    onMap: "Show on map",
    page: "Screen page",
    loading: "Finding the screens it changes…",
    noMap: "There’s no map yet, so the screens it changes aren’t known.",
    openMap: "Open the map",
    noScreens: "It doesn’t change a screen on the map.",
    run: "Run screen checks",
    queued: "Waiting in line…",
    repo: "Repository",
    changedBy: "{pct}% changed",
    compare: "Compare",
    sameOne: "{n} screen looks the same: {names}",
    sameMany: "{n} screens look the same: {names}",
    autoTitle: "Captures after builds are off",
    autoBody: "Turn them back on to capture these screens in the feature’s folder when a build finishes, so what changed shows up here on its own.",
    autoOn: "Turn on",
    turningOn: "Turning on…",
  },
  ko: {
    title: "바꾼 화면",
    help: "이 기능이 바꾼 화면과 저장소의 최근 화면",
    before: "전",
    after: "후",
    noBefore: "저장소 실행 기록 없음",
    notOnRepo: "저장소에 없음",
    noAfter: "이 기능에서 아직 실행 안 함",
    newScreen: "새 화면",
    journeys: "사용 흐름",
    added: "추가",
    updated: "변경",
    noJourneys: "추가·변경된 사용 흐름 없음",
    passed: "통과",
    failed: "실패",
    running: "실행 중",
    notRun: "아직 실행 안 함",
    steps: "{passed}/{total}",
    onMap: "지도에서 보기",
    page: "화면 페이지",
    loading: "바꾸는 화면 찾는 중…",
    noMap: "지도가 없어서 바꾸는 화면을 알 수 없어요.",
    openMap: "지도 열기",
    noScreens: "지도에 있는 화면을 바꾸지 않음",
    run: "화면 점검 실행",
    queued: "차례 기다리는 중…",
    repo: "저장소",
    changedBy: "{pct}% 바뀜",
    compare: "비교",
    sameOne: "같아 보이는 화면 {n}개: {names}",
    sameMany: "같아 보이는 화면 {n}개: {names}",
    autoTitle: "빌드 뒤 화면 찍기 꺼짐",
    autoBody: "다시 켜면 빌드가 끝날 때 기능 폴더에서 화면을 찍어 바뀐 곳을 여기에 보여 줘요.",
    autoOn: "켜기",
    turningOn: "켜는 중…",
  },
};

type Outcome = "passed" | "failed" | "running" | "notRun";
const outcomeOf = (r: RunSummary | null): Outcome => (!r ? "notRun" : r.running ? "running" : r.passed ? "passed" : "failed");
const dotClass: Record<Outcome, string | undefined> = { passed: styles.dotOk, failed: styles.dotBad, running: styles.dotAccent, notRun: styles.dotNone };

/** The screens a feature changes, fetched with its runs; shared with the Checks step's list. */
export function useFeatureScreenRuns(repo: string, id: FeatureId) {
  return useQuery({
    queryKey: keys.screenChecks(repo, id),
    queryFn: () => call("qa.screens", { repo, id }),
    refetchInterval: (q) => (q.state.data?.queue.current || q.state.data?.queue.ready || q.state.data?.screens.some((s) => s.runs[0]?.finished_ms === null) ? 1000 : 5000),
  });
}

/** A feature's screen checks, run only once the Mac is ready for them. */
export function useFeatureReadyGate(repo: string, id: FeatureId) {
  const client = useQueryClient();
  const onQueue = useCallback((queue: QueueView) => client.setQueryData<FeatureScreens>(keys.screenChecks(repo, id), (old) => (old ? { ...old, queue } : old)), [client, repo, id]);
  const ready = useReadyGate(repo, onQueue);
  return { ...ready, onQueue, run: (go: () => void, screen?: string) => void ready.gate({ kind: "feature", feature: id, screen }, go) };
}

/** The Get ready panel for a feature's screen checks, while they wait on the Mac. */
export function FeatureReady({ repo, feature, queue, gate }: { repo: string; feature: FeatureId; queue: QueueView | undefined; gate: ReturnType<typeof useFeatureReadyGate> }) {
  return (
    <>
      {queue && showsHere(queue.ready, feature) && <GetReadyPanel repo={repo} view={queue.ready} onQueue={gate.onQueue} />}
      {gate.error && <Notice onDismiss={gate.clearError}>{gate.error}</Notice>}
    </>
  );
}

type Pick = { run: string; shot: string; regions: Region[] } | null;

function Frame({ repo, label, run, empty, by, pick }: { repo: string; label: string; run: RunSummary | null; empty: string; by: string; pick?: Pick }) {
  const t = useT(text);
  const outcome = outcomeOf(run);
  return (
    <figure className={styles.frame}>
      {pick ? (
        <DiffShot repo={repo} run={pick.run} name={pick.shot} regions={pick.regions} alt={label} />
      ) : run?.cover ? (
        <Shot repo={repo} run={run.id} name={run.cover} className={styles.shot} alt={label} />
      ) : (
        <span className={styles.noShot}>{run ? "" : empty}</span>
      )}
      <figcaption className={styles.caption}>
        <span className={styles.captionLabel}>{label}</span>
        <span className={styles.captionMeta}>
          {run && <span className={`${styles.dot} ${dotClass[outcome]}`} aria-hidden />}
          {run ? `${by} · ${run.steps > 0 ? t("steps", { passed: run.steps_passed, total: run.steps }) : t(outcome)} · ${ago(run.started_ms)}` : by}
        </span>
      </figcaption>
    </figure>
  );
}

/** The feature's finished run a comparison came from. */
export const capturedRun = (screen: FeatureScreen) => screen.runs.find((r) => r.finished_ms !== null && !r.interrupted) ?? null;

function ScreenBlock({ repo, feature, screen, onCompare }: { repo: string; feature: FeatureId; screen: FeatureScreen; onCompare: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const focus = useMapFocus((s) => s.focus);
  const outcome = outcomeOf(screen.after);
  const visual = screen.visual ?? null;
  const lead = visual?.shots[0];
  const captured = capturedRun(screen);
  const before: Pick = visual?.base && lead?.before ? { run: visual.base, shot: lead.before, regions: lead.regions } : null;
  const after: Pick = captured && lead?.after ? { run: captured.id, shot: lead.after, regions: lead.regions } : null;
  const isNew = screen.added || visual?.kind === "new";
  return (
    <li className={styles.block} aria-label={screen.name}>
      <div className={styles.blockHead}>
        <span className={styles.blockName}>{screen.name}</span>
        <code className={styles.route}>{screen.route}</code>
        {isNew && <Badge tone="accent">{t("newScreen")}</Badge>}
        {visual?.kind === "changed" && <Badge tone="accent">{t("changedBy", { pct: changedPercent(visual.share) })}</Badge>}
        <span className={styles.spacer} />
        <span className={styles.result}>
          <span className={`${styles.dot} ${dotClass[outcome]}`} aria-hidden />
          {t(outcome)}
          {screen.after && screen.after.steps > 0 && ` · ${t("steps", { passed: screen.after.steps_passed, total: screen.after.steps })}`}
        </span>
        {visual && (
          <Button kind="ghost" onClick={onCompare}>
            {t("compare")}
          </Button>
        )}
        {!screen.added && (
          <span className={styles.links}>
            <Button
              kind="ghost"
              onClick={() => {
                focus(screen.id);
                go({ name: "map" });
              }}
            >
              {t("onMap")}
            </Button>
            <Button kind="ghost" onClick={() => go({ name: "screen", screen: screen.id })}>
              {t("page")}
            </Button>
          </span>
        )}
      </div>
      <div className={styles.compare}>
        <Frame repo={repo} label={t("before")} run={isNew ? null : screen.before} empty={isNew ? t("notOnRepo") : t("noBefore")} by={t("repo")} pick={before} />
        <Frame repo={repo} label={t("after")} run={screen.after} empty={t("noAfter")} by={feature} pick={after} />
      </div>
      <div className={styles.journeys}>
        <span className={styles.label}>{t("journeys")}</span>
        {screen.journeys.length === 0 && <span className={styles.muted}>{t("noJourneys")}</span>}
        {screen.journeys.map((j, i) => {
          const r = journeyResult(screen.runs[0], j.name);
          const state: Outcome = r.state === "pass" ? "passed" : r.state === "fail" ? "failed" : r.state === "running" ? "running" : "notRun";
          return (
            <span key={`${i}-${j.name}`} className={styles.journey}>
              <Badge>{t(j.edit)}</Badge>
              <span className={styles.journeyName}>{j.name}</span>
              <span className={styles.result}>
                <span className={`${styles.dot} ${dotClass[state]}`} aria-hidden />
                {r.total > 0 ? t("steps", { passed: r.passed, total: r.total }) : t(state)}
              </span>
            </span>
          );
        })}
      </div>
    </li>
  );
}

/** Offers to capture a feature's screens after each build again, when the repository turned it off. */
function AutoCapture({ repo }: { repo: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const on = useMutation({
    mutationFn: async () => {
      const setup = await call("repo.setup", { repo });
      return call("config.save", { repo, config: { ...setup.config, auto_runs: true } });
    },
    onSuccess: () => void client.invalidateQueries({ queryKey: ["screen-checks", repo] }),
  });
  return (
    <div className={styles.ask}>
      <span className={styles.askText}>
        <span className={styles.askTitle}>{t("autoTitle")}</span>
        <span className={styles.muted}>{t("autoBody")}</span>
      </span>
      <Button disabled={on.isPending} onClick={() => on.mutate()}>
        {on.isPending ? t("turningOn") : t("autoOn")}
      </Button>
      {on.error && <Notice onDismiss={() => on.reset()}>{on.error.message}</Notice>}
    </div>
  );
}

/**
 * The map side of a feature: each screen it changes before and after, and the journeys it adds or changes with their latest result.
 * `embedded` drops the run button and the empty states, for a place that already has them.
 */
export function FeatureScreensPanel({ repo, feature, embedded = false }: { repo: string; feature: FeatureId; embedded?: boolean }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const screens = useFeatureScreenRuns(repo, feature);
  const run = useMutation({
    mutationFn: () => call("qa.run_screens", { repo, id: feature }),
    onSuccess: (data) => {
      client.setQueryData(keys.screenChecks(repo, feature), data);
      void client.invalidateQueries({ queryKey: ["map", repo] });
    },
  });
  const data = screens.data;
  const groups = data ? groupScreens(data.screens) : null;
  const quiet = groups?.same.filter((s) => s.journeys.length === 0) ?? [];
  const [comparing, setComparing] = useState<string | null>(null);
  const ready = useFeatureReadyGate(repo, feature);
  const mine = data?.queue.current?.feature === feature || data?.queue.waiting.some((q) => q.feature === feature) || showsHere(data?.queue.ready, feature);
  const runButton = !embedded;
  if (embedded && !data?.screens.length) return null;
  if (data && data.kind === "backend" && data.screens.length === 0) return <CodeChanged domains={data.domains} />;
  return (
    <section className={styles.panel} aria-label={t("title")}>
      <div className={styles.head}>
        <div>
          <h2 className={styles.title}>{t("title")}</h2>
          <p className={styles.muted}>{t("help")}</p>
        </div>
        {runButton && data?.screens.some((s) => s.runnable) && (
          <Button disabled={run.isPending || mine || ready.checking} onClick={() => ready.run(() => run.mutate())}>
            {mine ? t("queued") : t("run")}
          </Button>
        )}
      </div>
      {!embedded && <FeatureReady repo={repo} feature={feature} queue={data?.queue} gate={ready} />}
      {screens.error && <Notice>{screens.error.message}</Notice>}
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {!data && !screens.error && (
        <div className={styles.skeleton} aria-label={t("loading")}>
          <span className={styles.bar} />
          <span className={styles.bar} />
        </div>
      )}
      {data && !data.map_exists && (
        <div className={styles.row}>
          <span className={styles.muted}>{t("noMap")}</span>
          <Button kind="ghost" onClick={() => go({ name: "map" })}>
            {t("openMap")}
          </Button>
        </div>
      )}
      {data?.map_exists && data.screens.length === 0 && <p className={styles.muted}>{t("noScreens")}</p>}
      {data && data.screens.length > 0 && !data.auto_runs && groups && groups.pending.some((s) => s.runnable) && <AutoCapture repo={repo} />}
      {data && data.screens.length > 0 && groups && (
        <ul className={styles.blocks}>
          {[...groups.changed, ...groups.added, ...groups.pending, ...groups.same.filter((s) => s.journeys.length > 0)].map((s) => (
            <ScreenBlock key={s.id} repo={repo} feature={feature} screen={s} onCompare={() => setComparing(s.id)} />
          ))}
        </ul>
      )}
      {quiet.length > 0 && <p className={styles.sameLine}>{t.plural(quiet.length, "sameOne", "sameMany", { n: quiet.length, names: quiet.map((s) => s.name).join(", ") })}</p>}
      {comparing && <ScreenCompare repo={repo} screen={comparing} feature={feature} onClose={() => setComparing(null)} />}
    </section>
  );
}
