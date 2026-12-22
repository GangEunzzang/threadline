import type { FeatureScreen, FeatureView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { showsHere } from "../../entities/blocker";
import { FeatureReady, ScreensChanged, useFeatureReadyGate } from "../../entities/map";
import { QueueLine, RunsPanel } from "../../entities/run";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ago } from "../../shared/time";
import { useRunScreens, useScreenChecks } from "./api";
import styles from "./Checks.module.css";

const text: Dict<
  | "title" | "help" | "autoOn" | "run" | "queued" | "loading" | "noMap" | "openMap" | "noScreens" | "noCommand" | "notRun" | "passed" | "failed"
  | "rerun" | "running" | "stepsOfOne" | "stepsOf" | "auto"
> = {
  en: {
    title: "Screen checks",
    help: "Runs the journeys of the screens this feature changes, in its folder, and keeps each step’s screenshot.",
    autoOn: "Runs on its own after each build.",
    run: "Run screen checks",
    queued: "Waiting in line…",
    rerun: "Rerun this screen",
    loading: "Finding the screens this feature changes…",
    noMap: "There’s no map yet, so Threadline can’t tell which screens this feature changes.",
    openMap: "Open the map",
    noScreens: "This feature doesn’t change a screen on the map.",
    noCommand: "No journey on this screen has a command yet. Add one on the map to run it here.",
    notRun: "Not run yet",
    passed: "Passed",
    failed: "Failed",
    running: "Running",
    stepsOfOne: "{passed} of {total} step",
    stepsOf: "{passed} of {total} steps",
    auto: "auto-run",
  },
  ko: {
    title: "화면 점검",
    help: "이 기능이 바꾸는 화면의 사용 흐름을 기능 폴더에서 실행하고, 단계마다 스크린샷을 남겨요.",
    autoOn: "빌드가 끝날 때마다 자동으로 실행해요.",
    run: "화면 점검 실행",
    queued: "차례를 기다리는 중…",
    rerun: "이 화면 다시 실행",
    loading: "이 기능이 바꾸는 화면을 찾는 중…",
    noMap: "아직 지도가 없어서 이 기능이 바꾸는 화면을 알 수 없어요.",
    openMap: "지도 열기",
    noScreens: "이 기능은 지도에 있는 화면을 바꾸지 않아요.",
    noCommand: "이 화면의 사용 흐름에 아직 명령이 없어요. 지도에서 명령을 넣으면 여기서 실행할 수 있어요.",
    notRun: "아직 실행 안 함",
    passed: "통과",
    failed: "실패",
    running: "실행 중",
    stepsOfOne: "{total}단계 중 {passed}단계",
    stepsOf: "{total}단계 중 {passed}단계",
    auto: "자동 실행",
  },
};

const STATE_CLASS = { notRun: styles.stateNotRun, running: styles.stateRunning, passed: styles.statePassed, failed: styles.stateFailed };

function Screen({ repo, feature, screen, onRunAgain, busy }: { repo: string; feature: FeatureView; screen: FeatureScreen; onRunAgain: () => void; busy: boolean }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const latest = screen.runs[0];
  const failedSteps = latest?.steps.some((s) => s.status === "fail") ?? false;
  const state = !latest ? "notRun" : latest.finished_ms === null ? "running" : latest.exit_code === 0 && !failedSteps && !latest.interrupted ? "passed" : "failed";
  const passed = latest?.steps.filter((s) => s.status === "pass").length ?? 0;
  return (
    <details className={styles.screen} open={state === "failed" || state === "running"}>
      <summary className={styles.screenHead}>
        <span className={styles.screenName}>{screen.name}</span>
        <code className={styles.meta}>{screen.route}</code>
        <span className={`${styles.screenState} ${STATE_CLASS[state]}`}>{t(state)}</span>
        {latest && latest.steps.length > 0 && <span className={styles.meta}>{t.plural(latest.steps.length, "stepsOfOne", "stepsOf", { passed, total: latest.steps.length })}</span>}
        {latest && <span className={styles.meta}>· {ago(latest.started_ms)}{latest.auto ? ` · ${t("auto")}` : ""}</span>}
      </summary>
      {screen.runnable ? (
        <>
          <div className={styles.actions}>
            <Button disabled={busy || state === "running"} onClick={onRunAgain}>{t("rerun")}</Button>
          </div>
          <RunsPanel repo={repo} screen={screen.id} feature={feature.id} prUrl={feature.shipped?.merged_ms == null && !feature.shipped?.closed ? feature.shipped?.url : null} onSent={(id) => go({ name: "feature", id })} onRunAgain={busy ? undefined : onRunAgain} />
        </>
      ) : (
        <p className={styles.help}>{t("noCommand")}</p>
      )}
    </details>
  );
}

/** The map screens this feature changes, run in its folder, with every step's screenshot. */
export function ScreenChecks({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const checks = useScreenChecks(repo, feature.id);
  const run = useRunScreens(repo, feature.id);
  const ready = useFeatureReadyGate(repo, feature.id);
  const data = checks.data;
  const mine = data?.queue.current?.feature === feature.id || data?.queue.waiting.some((q) => q.feature === feature.id) || showsHere(data?.queue.ready, feature.id);
  const runnable = data?.screens.some((s) => s.runnable) ?? false;
  if (data && data.kind === "backend" && data.screens.length === 0) return null;
  return (
    <section className={styles.spec} aria-label={t("title")}>
      <div className={styles.specHead}>
        <div>
          <p className={styles.manualTitle}>{t("title")}</p>
          <p className={styles.help}>
            {t("help")}
            {data?.auto_runs && data.screens.length > 0 && ` ${t("autoOn")}`}
          </p>
        </div>
        {runnable && (
          <Button disabled={run.isPending || mine || ready.checking || feature.last_run?.running} onClick={() => ready.run(() => run.mutate(undefined))}>
            {mine ? t("queued") : t("run")}
          </Button>
        )}
      </div>
      {data && <QueueLine repo={repo} queue={data.queue} />}
      <FeatureReady repo={repo} feature={feature.id} queue={data?.queue} gate={ready} />
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {checks.error && <Notice>{checks.error.message}</Notice>}
      {!data && !checks.error && <p className={styles.help}>{t("loading")}</p>}
      {data && !data.map_exists && (
        <div className={styles.actions}>
          <span className={styles.help}>{t("noMap")}</span>
          <Button kind="ghost" onClick={() => go({ name: "map" })}>
            {t("openMap")}
          </Button>
        </div>
      )}
      {data && data.map_exists && data.screens.length === 0 && <p className={styles.help}>{t("noScreens")}</p>}
      {data && data.screens.some((s) => s.visual) && <ScreensChanged repo={repo} feature={feature.id} screens={data.screens} />}
      {data?.screens.map((s) => <Screen key={s.id} repo={repo} feature={feature} screen={s} busy={run.isPending || mine || ready.checking || !!feature.last_run?.running} onRunAgain={() => ready.run(() => run.mutate(s.id), s.id)} />)}
    </section>
  );
}
