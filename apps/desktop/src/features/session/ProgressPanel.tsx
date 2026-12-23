import type { FeatureView } from "@threadline/api-client";
import { Icon, type IconName } from "@threadline/ui";
import { useEffect, useMemo, useState } from "react";
import { CriteriaList, isDesignDraft } from "../../entities/feature";
import { FeatureScreensPanel } from "../../entities/map";
import { shortPaths } from "../../entities/source";
import { agentName } from "../../shared/agentName";
import { useT, type Dict } from "../../shared/i18n";
import { parseInline } from "../../shared/parseMarkdown";
import { duration } from "../../shared/time";
import { useThread } from "./api";
import { buildRuns, fileTree, type ProgressStep } from "./progress";
import { toolLabel } from "./timeline";
import styles from "./Progress.module.css";

const text: Dict<
  | "timeline" | "working" | "built" | "failed" | "plan" | "planDone" | "steps" | "stepOne" | "earlier" | "files" | "noFiles"
  | "read" | "edited" | "ran" | "searched" | "run" | "under" | "progress" | "moreFiles" | "fewerFiles" | "askedLabel" | "askedFix" | "askedComments" | "askedBuild" | "askedDesign"
> = {
  en: {
    timeline: "Steps",
    working: "{agent} is working · {time}",
    built: "{agent} · built in {time}",
    failed: "{agent} · stopped after {time}",
    moreFiles: "Show all {n} files",
    fewerFiles: "Show fewer files",
    askedLabel: "Asked",
    askedFix: "Fix what failed in {command}",
    askedComments: "Address the review comments on the changes",
    askedBuild: "Build it as the spec says",
    askedDesign: "Make the running screen match the approved design",
    plan: "Plan",
    planDone: "{done} of {total}",
    steps: "{n} steps",
    stepOne: "1 step",
    earlier: "{n} earlier steps",
    files: "Changed files",
    noFiles: "No files changed yet",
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
    failed: "{agent} · {time} 후 멈춤",
    moreFiles: "파일 {n}개 모두 보기",
    fewerFiles: "줄여서 보기",
    askedLabel: "요청",
    askedFix: "{command} 점검 실패 수정",
    askedComments: "변경 내용에 남긴 의견 반영",
    askedBuild: "스펙대로 빌드",
    askedDesign: "실행 화면을 승인한 시안에 맞추기",
    plan: "계획",
    planDone: "{total}개 중 {done}개",
    steps: "{n}단계",
    stepOne: "{n}단계",
    earlier: "앞선 {n}단계",
    files: "바뀐 파일",
    noFiles: "아직 바뀐 파일 없음",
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

const SHOWN = 14;
const FILES_SHOWN = 24;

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

/** A step's target without the feature folder in front of every path, and without the `cd` into it. */
function shortTarget(target: string, roots: (string | undefined)[]): string {
  return shortPaths(target, roots)
    .replace(/^cd \.\s*(&&|;)\s*/, "")
    .replace(/\s+/g, " ");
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
        <code className={styles.stepTarget} title={target}>
          {target}
        </code>
      </span>
      <span className={styles.stepMs}>{s.ms === null ? "…" : s.ms < 1000 ? t("under") : duration(s.ms)}</span>
    </li>
  );
}

/** What the build did, step by step, next to the done-when items, the changed files and the screens it changes. */
export function ProgressPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const thread = useThread(repo, feature.id);
  const runs = useMemo(() => buildRuns(thread.data ?? []), [thread.data]);
  const run = runs[runs.length - 1];
  const files = feature.files.filter((f) => !isDesignDraft(f.path));
  const [allFiles, setAllFiles] = useState(false);
  const capped = files.length > FILES_SHOWN + 6 && !allFiles;
  const tree = fileTree(capped ? [...files].sort((a, b) => a.path.localeCompare(b.path)).slice(0, FILES_SHOWN) : files);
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
        {asked && (
          <p className={styles.asked}>
            <span className={styles.askedLabel}>{t("askedLabel")}</span>
            <span className={styles.askedText} title={typeof asked === "string" ? asked.replace(/`/g, "") : undefined}>
              {typeof asked === "string"
                ? parseInline(asked).map((p, i) => (p.kind === "code" ? <code key={i}>{p.text}</code> : <span key={i}>{p.text}</span>))
                : parseInline(t(asked.key, { command: asked.command ? `\`${asked.command}\`` : "" })).map((p, i) => (p.kind === "code" ? <code key={i}>{p.text}</code> : <span key={i}>{p.text}</span>))}
            </span>
          </p>
        )}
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
          <span className={styles.meta}>{t.plural(steps.length, "stepOne", "steps")}</span>
        </h3>
        {steps.length > SHOWN && <p className={styles.small}>{t("earlier", { n: steps.length - SHOWN })}</p>}
        <ol className={styles.steps}>
          {steps.slice(-SHOWN).map((s, i) => (
            <Step key={`${s.at}-${i}`} s={s} roots={roots} />
          ))}
        </ol>
      </section>
      <div className={styles.side}>
        <CriteriaList feature={feature} expects="build" />
        <FeatureScreensPanel repo={repo} feature={feature.id} />
        <section className={styles.card} aria-label={t("files")}>
          <h3 className={styles.cardTitle}>
            {t("files")}
            <span className={styles.meta}>{files.length}</span>
          </h3>
          {files.length === 0 && <p className={styles.muted}>{t("noFiles")}</p>}
          {tree.map((g) => (
            <div key={g.dir} className={styles.dir}>
              {g.dir && (
                <span className={styles.dirName} title={g.dir}>
                  <Icon name="folder" size={12} />
                  <span className={styles.dirText}>{g.dir}</span>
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
          {files.length > FILES_SHOWN + 6 && (
            <button className={styles.more} aria-expanded={allFiles} onClick={() => setAllFiles(!allFiles)}>
              <Icon name={allFiles ? "up" : "down"} size={12} />
              {allFiles ? t("fewerFiles") : t("moreFiles", { n: files.length })}
            </button>
          )}
        </section>
      </div>
    </div>
  );
}
