import type { FeatureView } from "@threadline/api-client";
import { Button, Icon, type IconName } from "@threadline/ui";
import { useEffect, useMemo, useState } from "react";
import { CriteriaList, isDesignDraft, runEndOf, runEndText } from "../../entities/feature";
import { FeatureScreensPanel } from "../../entities/map";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { parseInline } from "../../shared/parseMarkdown";
import { duration } from "../../shared/time";
import { Truncate } from "../../shared/ui";
import { useThread } from "./api";
import { buildRuns, shortTarget, type ProgressStep } from "./progress";
import { toolLabel } from "./timeline";
import styles from "./Progress.module.css";

const text: Dict<
  | "timeline" | "working" | "built" | "plan" | "planDone" | "steps" | "stepOne" | "earlier" | "files" | "noFiles"
  | "read" | "edited" | "ran" | "searched" | "run" | "under" | "progress" | "moreFiles" | "fewerFiles" | "allSteps" | "fewerSteps" | "seeChanges" | "lines" | "askedLabel" | "askedFix" | "askedComments" | "askedBuild" | "askedDesign"
> = {
  en: {
    timeline: "Steps",
    working: "{agent} is working · {time}",
    built: "{agent} · built in {time}",
    moreFiles: "Show all {n} files",
    fewerFiles: "Show fewer files",
    allSteps: "Show all {n} steps",
    fewerSteps: "Show fewer steps",
    seeChanges: "See the changes",
    lines: "Lines added and removed",
    askedLabel: "Asked",
    askedFix: "Fix what failed in {command}",
    askedComments: "Address the review comments on the changes",
    askedBuild: "Build it as the spec says",
    askedDesign: "Make the running screen match the approved design",
    plan: "Plan",
    planDone: "{done} of {total}",
    steps: "{n} steps",
    stepOne: "1 step",
    earlier: "{n} earlier steps are folded away",
    files: "Changed files",
    noFiles: "No files changed yet.",
    read: "Read",
    edited: "Edited",
    ran: "Ran",
    searched: "Searched",
    run: "Run {n}",
    under: "under 1s",
    progress: "Build progress",
  },
  ko: {
    timeline: "단계",
    working: "{agent} 작업 중 · {time}",
    built: "{agent} · {time} 만에 빌드",
    moreFiles: "파일 {n}개 모두 보기",
    fewerFiles: "줄여서 보기",
    allSteps: "{n}단계 모두 보기",
    fewerSteps: "줄여서 보기",
    seeChanges: "변경 내용 보기",
    lines: "추가하고 지운 줄 수",
    askedLabel: "요청",
    askedFix: "{command} 점검 실패 수정",
    askedComments: "변경 내용에 남긴 의견 반영",
    askedBuild: "스펙대로 빌드",
    askedDesign: "실행 화면을 승인한 시안에 맞추기",
    plan: "계획",
    planDone: "{total}개 중 {done}개",
    steps: "{n}단계",
    stepOne: "{n}단계",
    earlier: "앞선 {n}단계는 접어 뒀어요",
    files: "바뀐 파일",
    noFiles: "아직 바뀐 파일이 없어요.",
    read: "읽음",
    edited: "수정",
    ran: "실행",
    searched: "검색",
    run: "{n}번째 실행",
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

const RECENT = 5;
const SHOWN = 60;
const FILES_SHOWN = 12;
const CAP_SLACK = 3;

/** What the run was asked, in the reader's words when the app itself wrote the message. */
function askedOf(asked: string): { key: "askedFix" | "askedComments" | "askedBuild" | "askedDesign"; command?: string } | string {
  const first = asked.split("\n").find((l) => l.trim()) ?? "";
  const fix = /^The checks failed when I ran `([^`]+)`/.exec(first);
  if (fix) return { key: "askedFix", command: fix[1] ?? "" };
  if (first.startsWith("Please address these review comments")) return { key: "askedComments" };
  if (first === "Build it as the spec says.") return { key: "askedBuild" };
  if (first.startsWith("The running screen doesn't match the approved design")) return { key: "askedDesign" };
  return first;
}

function Step({ s, roots }: { s: ProgressStep; roots: (string | undefined)[] }) {
  const t = useT(text);
  const verb = VERB[s.tool];
  const target = shortTarget(s.target, roots);
  return (
    <li className={styles.step}>
      <span className={styles.stepIcon}>
        <Icon name={verb?.[1] ?? "pointer"} size={12} />
      </span>
      <span className={styles.stepText}>
        <span className={styles.stepVerb}>{verb ? t(verb[0]) : toolLabel(s.tool)}</span>
        <Truncate className={styles.stepTarget} title={target}>
          {target}
        </Truncate>
      </span>
      <span className={styles.stepMs}>{s.ms === null ? "…" : s.ms < 1000 ? t("under") : duration(s.ms)}</span>
    </li>
  );
}

/** What the build did, step by step, next to the done-when items, the changed files and the screens it changes. */
export function ProgressPanel({ repo, feature, onReview }: { repo: string; feature: FeatureView; onReview?: (path?: string) => void }) {
  const t = useT(text);
  const thread = useThread(repo, feature.id);
  const runs = useMemo(() => buildRuns(thread.data ?? []), [thread.data]);
  const run = runs[runs.length - 1];
  const files = useMemo(() => feature.files.filter((f) => !isDesignDraft(f.path)), [feature.files]);
  const [allFiles, setAllFiles] = useState(false);
  const [allSteps, setAllSteps] = useState(false);
  const sorted = useMemo(() => [...files].sort((a, b) => a.path.localeCompare(b.path)), [files]);
  const listed = files.length > FILES_SHOWN + CAP_SLACK && !allFiles ? sorted.slice(0, FILES_SHOWN) : sorted;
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
  const roots = [feature.last_run?.worktree, repo];
  const asked = run?.asked ? askedOf(run.asked) : "";
  const end = run ? (run.end ?? runEndOf(run)) : null;
  const ended = end && end !== "finished" ? end : null;
  const stepCap = allSteps ? SHOWN : live ? 14 : RECENT;
  const added = files.reduce((n, f) => n + f.added, 0);
  const removed = files.reduce((n, f) => n + f.removed, 0);
  return (
    <div className={styles.flow} aria-label={t("progress")}>
      {run && (
        <section className={styles.card}>
          <header className={styles.runHead}>
            <span className={`${styles.runMark} ${live ? styles.runLive : ended === "failed" ? styles.runBad : ended ? styles.runStopped : styles.runOk}`}>
              {live ? <span className={styles.pulse} /> : <Icon name={ended === "failed" ? "x" : ended ? "stop" : "check"} size={11} />}
            </span>
            <Truncate className={styles.runTitle}>
              {live || !ended ? t(live ? "working" : "built", { agent: agentName(run.agent), time: duration(elapsed) }) : runEndText(ended, "head", { agent: agentName(run.agent), time: duration(elapsed) })}
            </Truncate>
            {runs.length > 1 && <span className={styles.muted}>{t("run", { n: runs.length })}</span>}
          </header>
          {asked && (
            <p className={styles.asked}>
              <span className={styles.askedLabel}>{t("askedLabel")}</span>
              <span className={styles.askedText} data-quoted title={typeof asked === "string" ? asked.replace(/`/g, "") : undefined}>
                {typeof asked === "string"
                  ? parseInline(asked).map((p, i) => (p.kind === "code" ? <code key={i}>{p.text}</code> : <span key={i}>{p.text}</span>))
                  : parseInline(t(asked.key, { command: asked.command ? `\`${asked.command}\`` : "" })).map((p, i) => (p.kind === "code" ? <code key={i}>{p.text}</code> : <span key={i}>{p.text}</span>))}
              </span>
            </p>
          )}
          {run.plan.length > 0 && (
            <div className={styles.plan}>
              <h3 className={styles.cardTitle}>
                {t("plan")}
                <span className={styles.meta}>{t("planDone", { done: planDone, total: run.plan.length })}</span>
              </h3>
              <ol className={styles.planList} data-quoted>
                {run.plan.map((p) => (
                  <li key={p.text} className={styles[`plan_${p.state}`]}>
                    <span className={styles.planMark}>{p.state === "done" ? <Icon name="check" size={10} /> : null}</span>
                    {p.text}
                  </li>
                ))}
              </ol>
            </div>
          )}
          {steps.length > 0 && (
            <>
              <h3 className={styles.cardTitle}>
                {t("timeline")}
                <span className={styles.meta}>{t.plural(steps.length, "stepOne", "steps")}</span>
              </h3>
              {allSteps && steps.length > SHOWN && <p className={styles.small}>{t("earlier", { n: steps.length - SHOWN })}</p>}
              <ol className={styles.steps} data-quoted>
                {steps.slice(-stepCap).map((s, i) => (
                  <Step key={`${s.at}-${i}`} s={s} roots={roots} />
                ))}
              </ol>
              {steps.length > (live ? 14 : RECENT) && (
                <button className={styles.more} aria-expanded={allSteps} onClick={() => setAllSteps(!allSteps)}>
                  <Icon name={allSteps ? "up" : "down"} size={12} />
                  {allSteps ? t("fewerSteps") : t("allSteps", { n: steps.length })}
                </button>
              )}
            </>
          )}
        </section>
      )}
      <section className={styles.card} aria-label={t("files")}>
        <h3 className={styles.filesHead}>
          <span className={styles.filesTitle}>{t("files")}</span>
          <span className={styles.filesCount}>{files.length}</span>
          {files.length > 0 && (
            <span className={styles.filesStat} aria-label={t("lines")}>
              <span className={styles.add}>+{added}</span> <span className={styles.del}>−{removed}</span>
            </span>
          )}
          {files.length > 0 && onReview && (
            <Button className={styles.filesAction} onClick={() => onReview()}>
              {t("seeChanges")}
            </Button>
          )}
        </h3>
        {files.length === 0 && <p className={styles.muted}>{t("noFiles")}</p>}
        {files.length > 0 && (
          <ul className={styles.files}>
            {listed.map((f) => {
              const at = f.path.lastIndexOf("/");
              return (
                <li key={f.path}>
                  <button className={styles.file} title={f.path} onClick={() => onReview?.(f.path)}>
                    <span className={styles.fileName}>{f.path.slice(at + 1)}</span>
                    <Truncate className={styles.fileDir} title={f.path}>
                      {at < 0 ? "" : f.path.slice(0, at)}
                    </Truncate>
                    <span className={styles.add}>+{f.added}</span>
                    <span className={styles.del}>−{f.removed}</span>
                    <span className={styles.spark} aria-hidden>
                      <span className={styles.sparkAdd} data-n={Math.round((f.added / most) * 5)} />
                      <span className={styles.sparkDel} data-n={Math.round((f.removed / most) * 5)} />
                    </span>
                  </button>
                </li>
              );
            })}
          </ul>
        )}
        {files.length > FILES_SHOWN + CAP_SLACK && (
          <button className={styles.more} aria-expanded={allFiles} onClick={() => setAllFiles(!allFiles)}>
            <Icon name={allFiles ? "up" : "down"} size={12} />
            {allFiles ? t("fewerFiles") : t("moreFiles", { n: files.length })}
          </button>
        )}
      </section>
      <CriteriaList feature={feature} expects="build" limit={8} />
      {files.length > 0 && <FeatureScreensPanel repo={repo} feature={feature.id} />}
    </div>
  );
}
