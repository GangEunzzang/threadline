import type { FeatureView } from "@threadline/api-client";
import { Icon, type IconName } from "@threadline/ui";
import { useEffect, useMemo, useState } from "react";
import { CriteriaList, isDesignDraft } from "../../entities/feature";
import { iaText, ScreenShot, useFeatureScreens, useMapView } from "../../entities/ia";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { duration, relativeTime } from "../../shared/time";
import { useThread } from "./api";
import { buildRuns, fileTree, type ProgressStep } from "./progress";
import { toolLabel } from "./timeline";
import styles from "./Progress.module.css";

const text: Dict<
  | "timeline" | "working" | "built" | "failed" | "asked" | "plan" | "planDone" | "steps" | "earlier" | "files" | "noFiles" | "live" | "noScreens"
  | "read" | "edited" | "ran" | "searched" | "run" | "lastRun" | "runningNow" | "under" | "progress"
> = {
  en: {
    timeline: "Steps",
    working: "{agent} is working · {time}",
    built: "{agent} · built in {time}",
    failed: "{agent} · stopped after {time}",
    asked: "Asked: {text}",
    plan: "Plan",
    planDone: "{done} of {total}",
    steps: "{n} steps",
    earlier: "{n} earlier steps",
    files: "Changed files",
    noFiles: "No files changed yet",
    live: "Screens it changes",
    noScreens: "This feature doesn’t touch a mapped screen yet.",
    read: "Read",
    edited: "Edited",
    ran: "Ran",
    searched: "Searched",
    run: "Run {n}",
    lastRun: "Last run {when}",
    runningNow: "Running now",
    under: "under 1s",
    progress: "Build progress",
  },
  ko: {
    timeline: "단계",
    working: "{agent} 작업 중 · {time}",
    built: "{agent} · {time} 만에 빌드",
    failed: "{agent} · {time} 후 멈춤",
    asked: "요청: {text}",
    plan: "계획",
    planDone: "{total}개 중 {done}개",
    steps: "{n}단계",
    earlier: "앞선 {n}단계",
    files: "바뀐 파일",
    noFiles: "아직 바뀐 파일 없음",
    live: "바뀌는 화면",
    noScreens: "아직 지도에 있는 화면을 건드리지 않음",
    read: "읽음",
    edited: "수정",
    ran: "실행",
    searched: "검색",
    run: "{n}번째 실행",
    lastRun: "마지막 실행 {when}",
    runningNow: "지금 실행 중",
    under: "1초 미만",
    progress: "빌드 진행",
  },
};

const VERB: Record<string, ["read" | "edited" | "ran" | "searched", IconName]> = {
  Read: ["read", "docs"],
  Write: ["edited", "edit"],
  Edit: ["edited", "edit"],
  MultiEdit: ["edited", "edit"],
  Bash: ["ran", "terminal"],
  Grep: ["searched", "search"],
  Glob: ["searched", "search"],
};

const SHOWN = 14;

function Step({ s }: { s: ProgressStep }) {
  const t = useT(text);
  const verb = VERB[s.tool];
  return (
    <li className={styles.step}>
      <span className={styles.stepIcon}>
        <Icon name={verb?.[1] ?? "pointer"} size={12} />
      </span>
      <span className={styles.stepText}>
        <span className={styles.stepVerb}>{verb ? t(verb[0]) : toolLabel(s.tool)}</span>
        <code className={styles.stepTarget}>{s.target}</code>
      </span>
      <span className={styles.stepMs}>{s.ms === null ? "…" : s.ms < 1000 ? t("under") : duration(s.ms)}</span>
    </li>
  );
}

function Screens({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const it = useT(iaText);
  const map = useMapView(repo);
  const go = useRoute((s) => s.go);
  const screens = useFeatureScreens(repo, feature.id);
  return (
    <section className={styles.card} aria-label={t("live")}>
      <h3 className={styles.cardTitle}>{t("live")}</h3>
      {screens.length === 0 ? (
        <p className={styles.muted}>{t("noScreens")}</p>
      ) : (
        <div className={styles.screens}>
          {screens.map((s) => {
            const running = s.view?.running;
            const check = feature.screen_checks.find((c) => c.screen === s.id);
            return (
              <button key={s.id} className={styles.screen} onClick={() => go({ name: "screen", screen: s.id })}>
                <ScreenShot repo={repo} map={map.data} id={s.id} />
                <span className={styles.screenName}>
                  <span className={`${styles.dot} ${styles[`dot_${s.view?.health ?? "untested"}`] ?? ""}`} />
                  <span className={styles.grow}>{s.name}</span>
                  <span className={styles.muted}>
                    {running ? t("runningNow") : check ? `${check.steps_passed}/${check.steps}` : it(`health_${s.view?.health ?? "untested"}` as "health_passing")}
                  </span>
                </span>
                {s.view?.latest && !running && <span className={styles.small}>{t("lastRun", { when: relativeTime(s.view.latest.started_ms) })}</span>}
              </button>
            );
          })}
        </div>
      )}
    </section>
  );
}

/** What the build did, step by step, next to the done-when items, the changed files and the screens it changes. */
export function ProgressPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const thread = useThread(repo, feature.id);
  const runs = useMemo(() => buildRuns(thread.data ?? []), [thread.data]);
  const run = runs[runs.length - 1];
  const files = feature.files.filter((f) => !isDesignDraft(f.path));
  const tree = fileTree(files);
  const most = Math.max(1, ...files.map((f) => f.added + f.removed));
  const steps = run?.steps ?? [];
  const live = !!feature.last_run?.running;
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!live) return;
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [live]);
  const elapsed = run ? (run.ms ?? Math.max(0, now - run.started)) : 0;
  const planDone = run?.plan.filter((p) => p.state === "done").length ?? 0;
  return (
    <div className={styles.grid} aria-label={t("progress")}>
      <section className={styles.card}>
        {run && (
          <header className={styles.runHead}>
            <span className={`${styles.runMark} ${live ? styles.runLive : run.ok === false ? styles.runBad : styles.runOk}`}>
              {live ? <span className={styles.pulse} /> : <Icon name={run.ok === false ? "x" : "check"} size={11} />}
            </span>
            <span className={styles.runTitle}>{t(live ? "working" : run.ok === false ? "failed" : "built", { agent: agentName(run.agent), time: duration(elapsed) })}</span>
            {runs.length > 1 && <span className={styles.muted}>{t("run", { n: runs.length })}</span>}
          </header>
        )}
        {run?.asked && <p className={styles.asked}>{t("asked", { text: run.asked.split("\n")[0] ?? "" })}</p>}
        {run && run.plan.length > 0 && (
          <div className={styles.plan}>
            <h3 className={styles.cardTitle}>
              {t("plan")}
              <span className={styles.meta}>{t("planDone", { done: planDone, total: run.plan.length })}</span>
            </h3>
            <ol className={styles.planList}>
              {run.plan.map((p) => (
                <li key={p.text} className={styles[`plan_${p.state}`]}>
                  <span className={styles.planMark}>{p.state === "done" ? <Icon name="check" size={10} /> : null}</span>
                  {p.text}
                </li>
              ))}
            </ol>
          </div>
        )}
        <h3 className={styles.cardTitle}>
          {t("timeline")}
          <span className={styles.meta}>{t("steps", { n: steps.length })}</span>
        </h3>
        {steps.length > SHOWN && <p className={styles.small}>{t("earlier", { n: steps.length - SHOWN })}</p>}
        <ol className={styles.steps}>
          {steps.slice(-SHOWN).map((s, i) => (
            <Step key={`${s.at}-${i}`} s={s} />
          ))}
        </ol>
      </section>
      <div className={styles.side}>
        <CriteriaList feature={feature} only="build" />
        <Screens repo={repo} feature={feature} />
        <section className={styles.card} aria-label={t("files")}>
          <h3 className={styles.cardTitle}>
            {t("files")}
            <span className={styles.meta}>{files.length}</span>
          </h3>
          {files.length === 0 && <p className={styles.muted}>{t("noFiles")}</p>}
          {tree.map((g) => (
            <div key={g.dir} className={styles.dir}>
              {g.dir && (
                <span className={styles.dirName}>
                  <Icon name="folder" size={12} />
                  {g.dir}
                </span>
              )}
              {g.files.map((f) => (
                <span key={f.path} className={g.dir ? styles.fileIn : styles.file} title={f.path}>
                  <span className={styles.fileName}>{f.name}</span>
                  <span className={styles.add}>+{f.added}</span>
                  <span className={styles.del}>−{f.removed}</span>
                  <span className={styles.spark} aria-hidden>
                    <span className={styles.sparkAdd} data-n={Math.round((f.added / most) * 5)} />
                    <span className={styles.sparkDel} data-n={Math.round((f.removed / most) * 5)} />
                  </span>
                </span>
              ))}
            </div>
          ))}
        </section>
      </div>
    </div>
  );
}
