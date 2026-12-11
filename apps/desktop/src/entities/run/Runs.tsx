import { useMutation, useQuery } from "@tanstack/react-query";
import { call, type EvidenceStep, type FeatureId, type MapRun } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { BlockerCards, runText } from "../blocker";
import { ago, duration } from "../../shared/time";
import styles from "./Runs.module.css";
import { Compare } from "./Compare";
import { counts, outcome, stripOrder, type RunOutcome } from "./runModel";
import { size, usePinRun, useStorage } from "./storage";

const text: Dict<
  | "empty" | "loading" | "noSteps" | "output" | "steps" | "passedOf" | "tree" | "noShot" | "sendBack" | "sending" | "close" | "runs" | "stepStatus"
  | RunOutcome | "pass" | "fail" | "skip" | "target" | "watch" | "watchLive" | "compare" | "backToSteps" | "auto"
  | "attachReview" | "noReview" | "loadReviews" | "keep" | "kept" | "keepHint" | "keptHint" | "keptChip" | "storage"
> = {
  en: {
    empty: "No runs yet. Press Run and each step’s result and screenshot stays here.",
    loading: "Loading runs…",
    noSteps: "This command didn’t report steps, so only the exit code is known. To see each step, have it write manifest.json to THREADLINE_RUN_DIR.",
    output: "Command output",
    steps: "Steps",
    passedOf: "{passed} of {total} passed",
    tree: "Screen tree",
    noShot: "No screenshot",
    sendBack: "Send back to the agent",
    attachReview: "Include PR review conversation",
    noReview: "Screen evidence only",
    loadReviews: "Load PR conversations",
    sending: "Sending…",
    close: "Back to the steps",
    runs: "Runs",
    stepStatus: "Step {n}",
    running: "Running",
    passed: "Passed",
    failed: "Failed",
    stopped: "Stopped",
    pass: "Passed",
    fail: "Failed",
    skip: "Skipped",
    target: "on {target}",
    watch: "Watch the replay",
    watchLive: "Watch it live",
    compare: "Compare with the last pass",
    backToSteps: "Back to the steps",
    auto: "auto",
    keep: "Keep this run",
    kept: "Kept",
    keepHint: "Cleanup won’t delete this run or its video",
    keptHint: "Let cleanup delete this run again",
    keptChip: "kept",
    storage: "All runs {total} of {cap} · videos {videos}",
  },
  ko: {
    empty: "아직 실행 기록이 없어요. 실행을 누르면 단계마다 결과와 스크린샷이 여기 남아요.",
    loading: "실행 기록을 불러오는 중…",
    noSteps: "이 명령은 단계를 알려 주지 않아서 종료 코드만 알 수 있어요. 단계마다 보려면 THREADLINE_RUN_DIR 에 manifest.json 을 쓰게 하세요.",
    output: "명령 출력",
    steps: "단계",
    passedOf: "{total}단계 중 {passed}단계 통과",
    tree: "화면 구조",
    noShot: "스크린샷 없음",
    sendBack: "에이전트에게 보내기",
    attachReview: "PR 리뷰 대화 첨부",
    noReview: "화면 점검 증거만 보내기",
    loadReviews: "PR 리뷰 대화 불러오기",
    sending: "보내는 중…",
    close: "단계 목록으로",
    runs: "실행 기록",
    stepStatus: "{n}단계",
    running: "실행 중",
    passed: "통과",
    failed: "실패",
    stopped: "중단됨",
    pass: "통과",
    fail: "실패",
    skip: "건너뜀",
    target: "{target}에서",
    watch: "다시 보기",
    watchLive: "실시간으로 보기",
    compare: "마지막 통과와 비교",
    backToSteps: "단계 목록으로",
    auto: "자동",
    keep: "이 실행 보관",
    kept: "보관됨",
    keepHint: "정리할 때 이 실행과 영상 유지",
    keptHint: "보관 해제",
    keptChip: "보관",
    storage: "전체 실행 기록 {total} / {cap} · 영상 {videos}",
  },
};

export function Shot({ repo, run, name, className, alt }: { repo: string; run: string; name: string; className?: string; alt: string }) {
  const file = useQuery({ queryKey: ["runFile", repo, run, name], queryFn: () => call("map.run_file", { repo, run, name }), staleTime: Infinity });
  return file.data ? <img className={className} src={file.data} alt={alt} /> : <span className={`${className} ${styles.placeholder}`} aria-hidden />;
}

function Tree({ repo, run, name }: { repo: string; run: string; name: string }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const file = useQuery({ queryKey: ["runFile", repo, run, name], queryFn: () => call("map.run_file", { repo, run, name }), enabled: open, staleTime: Infinity });
  return (
    <details className={styles.output} onToggle={(e) => setOpen((e.target as HTMLDetailsElement).open)}>
      <summary>{t("tree")}</summary>
      <pre data-selectable>{file.data ?? "…"}</pre>
    </details>
  );
}

function Step({ repo, run, step, index, prUrl, onClose, onSent }: { repo: string; run: MapRun; step: EvidenceStep; index: number; prUrl?: string | null; onClose: () => void; onSent: (id: FeatureId) => void }) {
  const t = useT(text);
  const [include, setInclude] = useState(false);
  const [review, setReview] = useState("");
  const feature = run.feature;
  const threads = useQuery({
    queryKey: ["pr-threads", repo, feature, prUrl],
    queryFn: () => call("pr.threads", { repo, id: feature! }),
    enabled: include && !!feature && !!prUrl,
    staleTime: 30_000,
    retry: false,
  });
  const send = useMutation({
    mutationFn: () => call("map.send_back", { repo, screen: run.screen, run: run.id, step: index, review_thread: review || undefined }),
    onSuccess: (f) => onSent(f.id),
  });
  return (
    <div className={styles.opened}>
      <div className={styles.openedHead}>
        <Button kind="ghost" onClick={onClose}>
          {t("close")}
        </Button>
        {step.status === "fail" && (
          <Button kind="primary" disabled={send.isPending} onClick={() => send.mutate()}>
            {send.isPending ? t("sending") : t("sendBack")}
          </Button>
        )}
      </div>
      {step.status === "fail" && feature && prUrl && (
        <div className={styles.reviewAttach}>
          {include ? (
            <label>{t("attachReview")}
              <select value={review} onChange={(e) => setReview(e.target.value)} disabled={send.isPending}>
                <option value="">{t("noReview")}</option>
                {threads.data?.threads.filter((thread) => !thread.resolved && thread.comments.length > 0).map((thread) => {
                  const comment = thread.comments.at(-1)!;
                  return <option key={thread.id} value={thread.id}>{comment.author} · {thread.path ?? comment.body.replace(/\s+/g, " ").slice(0, 75)}</option>;
                })}
              </select>
            </label>
          ) : <Button kind="ghost" onClick={() => setInclude(true)}>{t("loadReviews")}</Button>}
          {threads.error && <Notice>{threads.error.message}</Notice>}
        </div>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
      <div className={styles.openedBody}>
        {step.screenshot ? <Shot repo={repo} run={run.id} name={step.screenshot} className={styles.full} alt={step.name} /> : <span className={styles.noShot}>{t("noShot")}</span>}
        <div className={styles.openedText}>
          <span className={`${styles.status} ${styles[step.status]}`}>{t(step.status)}</span>
          <span className={styles.stepName}>{step.name || t("stepStatus", { n: index + 1 })}</span>
          {step.journey && <span className={styles.meta}>{step.journey}</span>}
          {step.detail && <p className={styles.detail} data-selectable>{step.detail}</p>}
          {step.ms !== null && <span className={styles.meta}>{duration(step.ms)}</span>}
          {step.tree && <Tree repo={repo} run={run.id} name={step.tree} />}
        </div>
      </div>
    </div>
  );
}

/** The repository's run storage in one line, under the runs of a screen. */
function StorageLine({ repo }: { repo: string }) {
  const t = useT(text);
  const storage = useStorage(repo, true);
  const v = storage.data;
  if (!v || v.runs === 0) return null;
  return <p className={styles.help}>{t("storage", { total: size(v.total_bytes), cap: size(v.settings.cap_mb * 1024 ** 2), videos: size(v.video_bytes) })}</p>;
}

/** A screen's runs: pick a run, see its steps with screenshots, open one, or compare it with the last pass. `feature` keeps one feature's runs. */
export function RunsPanel({
  repo,
  screen,
  feature = null,
  onSent,
  onWatch,
  onRunAgain,
  blockers = true,
  prUrl,
}: {
  repo: string;
  screen: string;
  feature?: FeatureId | null;
  onSent: (id: FeatureId) => void;
  onWatch?: (run: string) => void;
  onRunAgain?: () => void;
  prUrl?: string | null;
  /** Off while the run panel shows the same run's cards. */
  blockers?: boolean;
}) {
  const t = useT(text);
  const runs = useQuery({
    queryKey: ["mapRuns", repo, screen, feature],
    queryFn: () => call("map.runs", { repo, screen, feature }),
    refetchInterval: (q) => (q.state.data?.some((r) => r.finished_ms === null) ? 1000 : 5000),
  });
  const [chosen, setChosen] = useState<string | null>(null);
  const [opened, setOpened] = useState<number | null>(null);
  const [comparing, setComparing] = useState(false);
  const pin = usePinRun(repo);
  if (runs.error) return <Notice>{runs.error.message}</Notice>;
  if (!runs.data) return <p className={styles.help}>{t("loading")}</p>;
  if (runs.data.length === 0) return <p className={styles.help}>{t("empty")}</p>;
  const run = runs.data.find((r) => r.id === chosen) ?? runs.data[0];
  if (!run) return null;
  const state = outcome(run);
  const { passed, total } = counts(run);
  const step = opened !== null ? run.steps[opened] : undefined;
  return (
    <div className={styles.panel}>
      <div className={styles.runList} role="listbox" aria-label={t("runs")}>
        {runs.data.map((r) => {
          const c = counts(r);
          const o = outcome(r);
          return (
            <button
              key={r.id}
              role="option"
              aria-selected={r.id === run.id}
              className={styles.runChip}
              onClick={() => {
                setChosen(r.id);
                setOpened(null);
              }}
            >
              <span className={`${styles.dot} ${styles[o]}`} aria-hidden />
              {ago(r.started_ms)} · {t(o)}
              {c.total > 0 && ` · ${c.passed}/${c.total}`}
              {!feature && r.feature && ` · ${r.feature}`}
              {r.auto && ` · ${t("auto")}`}
              {r.pinned && (
                <span className={styles.keptChip}>
                  <Icon name="pin" size={11} />
                  {t("keptChip")}
                </span>
              )}
            </button>
          );
        })}
      </div>
      <p className={styles.help}>
        {onWatch && (
          <button className={styles.watch} onClick={() => onWatch(run.id)}>
            {state === "running" ? t("watchLive") : t("watch")}
          </button>
        )}
        <span className={`${styles.status} ${styles[state]}`}>{t(state)}</span>
        {total > 0 && ` · ${t("passedOf", { passed, total })}`}
        {run.finished_ms !== null && ` · ${duration(run.finished_ms - run.started_ms)}`}
        {run.target && ` · ${t("target", { target: run.target })}`}
        {state !== "running" && total > 0 && (
          <button className={styles.textButton} aria-pressed={comparing} onClick={() => (setComparing(!comparing), setOpened(null))}>
            {comparing ? t("backToSteps") : t("compare")}
          </button>
        )}
        {state !== "running" && (
          <button className={styles.textButton} aria-pressed={run.pinned} title={run.pinned ? t("keptHint") : t("keepHint")} disabled={pin.isPending} onClick={() => pin.mutate({ run, pinned: !run.pinned })}>
            {run.pinned ? t("kept") : t("keep")}
          </button>
        )}
      </p>
      {pin.error && <Notice onDismiss={() => pin.reset()}>{pin.error.message}</Notice>}
      {!feature && <StorageLine repo={repo} />}
      {blockers && state === "failed" && run.id === runs.data[0]?.id && <BlockerCards repo={repo} text={runText(run)} needs={run.needs} command={run.command} onRetry={onRunAgain} />}
      {comparing && state !== "running" ? (
        <Compare repo={repo} screen={screen} run={run.id} />
      ) : step && opened !== null ? (
        <Step key={`${run.id}:${opened}`} repo={repo} run={run} step={step} index={opened} prUrl={prUrl} onClose={() => setOpened(null)} onSent={onSent} />
      ) : total > 0 ? (
        <ol className={styles.strip} aria-label={t("steps")}>
          {stripOrder(run.steps).map((i) => {
            const s = run.steps[i];
            if (!s) return null;
            return (
              <li key={i}>
                <button className={styles.stepCard} onClick={() => setOpened(i)}>
                  {s.screenshot ? <Shot repo={repo} run={run.id} name={s.screenshot} className={styles.thumb} alt="" /> : <span className={`${styles.thumb} ${styles.noShotThumb}`}>{t("noShot")}</span>}
                  <span className={`${styles.status} ${styles[s.status]}`}>{t(s.status)}</span>
                  <span className={styles.cardName}>{s.name || t("stepStatus", { n: i + 1 })}</span>
                </button>
              </li>
            );
          })}
        </ol>
      ) : (
        state !== "running" && (
          <>
            <p className={styles.help}>{t("noSteps")}</p>
            <details className={styles.output}>
              <summary>{t("output")}</summary>
              <pre data-selectable>{run.output || "—"}</pre>
            </details>
          </>
        )
      )}
    </div>
  );
}
