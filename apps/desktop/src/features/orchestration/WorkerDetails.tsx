import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type ScreenCheckView, type WorkerView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef } from "react";
import { FeatureReady, useFeatureReadyGate, useFeatureScreenRuns } from "../../entities/map";
import { Shot } from "../../entities/run";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { taskBody, verbOf, type Verb } from "./model";
import styles from "./Workers.module.css";

type Key =
  | "close" | "open" | "task" | "files" | "noFiles" | "activity" | "noActivity" | "loading" | "run" | "rerun" | "send" | "sent"
  | "failure" | "passedOf" | "output" | "checkFailed" | "verb_read" | "verb_edit" | "verb_run" | "verb_search" | "retest" | "startedFrom";

export const detailText: Dict<Key> = {
  en: {
    close: "Close details", open: "Open worker", task: "Task", files: "Changed files", noFiles: "No changes yet",
    activity: "Activity", noActivity: "No tool calls in this run yet", loading: "Loading details…",
    run: "Run screen checks", rerun: "Run again", send: "Send back to {worker}", sent: "Sent back to {worker}",
    failure: "{name} failed", passedOf: "{n} of {total} steps passed", output: "Check output", checkFailed: "{command} failed",
    verb_read: "Read", verb_edit: "Edited", verb_run: "Ran", verb_search: "Searched",
    retest: "Test the updated result", startedFrom: "Started from {worker}’s saved result",
  },
  ko: {
    close: "상세 닫기", open: "워커 열기", task: "할 일", files: "바뀐 파일", noFiles: "아직 변경이 없어요.",
    activity: "활동", noActivity: "이번 실행에는 도구 호출이 없어요.", loading: "상세 불러오는 중…",
    run: "화면 점검 실행", rerun: "다시 실행", send: "{worker}에 돌려보내기", sent: "{worker}에 돌려보냄",
    failure: "{name} 점검 실패", passedOf: "{total}단계 중 {n} 통과", output: "점검 출력", checkFailed: "{command} 실패",
    verb_read: "읽음", verb_edit: "수정", verb_run: "실행", verb_search: "검색",
    retest: "새 결과로 다시 점검", startedFrom: "{worker}의 저장된 결과에서 시작",
  },
};

export function useVerb() {
  const t = useT(detailText);
  return (tool: string) => {
    const verb: Verb = verbOf({ tool });
    return verb === "other" ? tool : t(`verb_${verb}`);
  };
}

function clock(ms: number): string {
  const d = new Date(ms);
  return [d.getHours(), d.getMinutes(), d.getSeconds()].map((n) => String(n).padStart(2, "0")).join(":");
}

function FailureDetails({ repo, check, worker, source }: { repo: string; check: ScreenCheckView; worker: WorkerView; source?: WorkerView }) {
  const t = useT(detailText);
  const runs = useQuery({
    queryKey: ["mapRuns", repo, check.screen, worker.id],
    queryFn: () => call("map.runs", { repo, screen: check.screen, feature: worker.id }),
  });
  const run = runs.data?.find((item) => item.id === check.run);
  const fixer = source && worker.input?.worker === source.id && !source.read_only ? source : worker.read_only ? null : worker;
  const send = useMutation({
    mutationFn: (step: number) => call("map.send_back", { repo, screen: check.screen, run: check.run, step, to_source_worker: fixer !== worker || undefined }),
  });
  const failures = run?.steps.flatMap((step, i) => (step.status === "fail" ? [{ step, i }] : [])) ?? [];
  return (
    <section className={styles.detailSection} aria-label={t("failure", { name: check.name })}>
      <h4 className={styles.detailLabel}>
        <span className={`${styles.dot} ${styles.dot_bad}`} aria-hidden />
        {t("failure", { name: check.name })}
        <span className={styles.meta}>{t("passedOf", { n: check.steps_passed, total: check.steps })}</span>
      </h4>
      {runs.error && <Notice>{runs.error.message}</Notice>}
      {runs.isPending && <p className={styles.meta}>{t("loading")}</p>}
      {failures.map(({ step, i }) => (
        <div key={i} className={styles.failStep}>
          <span className={styles.failName}>{step.name}</span>
          {step.detail && <pre className={styles.pre} data-selectable>{step.detail}</pre>}
          {step.screenshot && <Shot repo={repo} run={check.run} name={step.screenshot} className={styles.failShot} alt={step.name} />}
          {fixer && !send.isSuccess && (
            <Button disabled={send.isPending} icon={<Icon name="reply" size={14} />} onClick={() => send.mutate(i)}>{t("send", { worker: fixer.title })}</Button>
          )}
        </div>
      ))}
      {run?.output && failures.length === 0 && <pre className={styles.pre} data-selectable>{run.output}</pre>}
      {run?.output && failures.length > 0 && (
        <details className={styles.more}>
          <summary>{t("output")}</summary>
          <pre className={styles.pre} data-selectable>{run.output}</pre>
        </details>
      )}
      {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
      {send.isSuccess && fixer && <p role="status" className={styles.meta}>{t("sent", { worker: fixer.title })}</p>}
    </section>
  );
}

export function WorkerDetails({ repo, lead, worker, source, focus, onClose, onRetest }: {
  repo: string; lead: FeatureId; worker: WorkerView; source?: WorkerView; focus: number; onClose: () => void; onRetest: (id: FeatureId) => void;
}) {
  const t = useT(detailText);
  const verb = useVerb();
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const ref = useRef<HTMLElement>(null);
  const id = worker.id;
  const feature = useQuery({ queryKey: keys.feature(repo, id), queryFn: () => call("feature.get", { repo, id }) });
  const screens = useFeatureScreenRuns(repo, id);
  const gate = useFeatureReadyGate(repo, id);
  const startCheck = useMutation({
    mutationFn: (screen?: string) => call("qa.run_screens", { repo, id, screen }),
    onSuccess: (view) => {
      client.setQueryData(keys.screenChecks(repo, id), view);
      void client.invalidateQueries({ queryKey: keys.workers(repo, lead) });
    },
  });
  const input = worker.input;
  const retest = useMutation({
    mutationFn: (from: FeatureId) => call("worker.start", {
      repo, parent: worker.parent ?? lead, task: taskBody(worker), title: worker.title, agent: worker.agent ?? undefined, input_from: from, read_only: worker.read_only,
    }),
    onSuccess: (view) => {
      void client.invalidateQueries({ queryKey: keys.workers(repo, lead) });
      onRetest(view.id);
    },
  });
  useEffect(() => {
    if (focus) ref.current?.scrollIntoView({ block: "nearest", behavior: "smooth" });
  }, [focus]);
  const failed = worker.screen_result?.passed === false ? worker.screen_result : null;
  const canRetest = !!failed && !!input && source?.id === input.worker && source.state === "done" && !!source.output && source.output.commit !== input.commit;
  const busy = startCheck.isPending || gate.checking || worker.state === "working" || !!worker.screen_running || !!worker.check_running;
  const canRun = !!feature.data?.last_run && !!screens.data?.screens.some((screen) => screen.runnable);
  const checks = feature.data?.checks;
  const files = feature.data?.files ?? [];
  return (
    <section ref={ref} id={`worker-details-${id}`} className={styles.details} aria-label={worker.title}>
      <div className={styles.detailHead}>
        <span className={styles.detailLabel}>{t("task")}</span>
        <span className={styles.grow} />
        <Button kind="ghost" icon={<Icon name="popOut" size={14} />} onClick={() => go({ name: "feature", id })}>{t("open")}</Button>
        <Button kind="ghost" icon={<Icon name="x" size={14} />} aria-label={t("close")} onClick={onClose} />
      </div>
      <p className={styles.detailTask}>{taskBody(worker)}</p>
      {input && (
        <p className={styles.input}>
          {t("startedFrom", { worker: source?.title ?? input.worker })}
          <code className={styles.target} title={input.commit}>{input.commit.slice(0, 8)}</code>
        </p>
      )}
      {feature.error && <Notice>{feature.error.message}</Notice>}
      {failed && <FailureDetails key={failed.run} repo={repo} check={failed} worker={worker} source={source} />}
      {checks && !checks.running && !checks.stale && checks.ok === false && (
        <section className={styles.detailSection}>
          <h4 className={styles.detailLabel}>
            <span className={`${styles.dot} ${styles.dot_bad}`} aria-hidden />
            {t("checkFailed", { command: checks.command })}
          </h4>
          <pre className={styles.pre} data-selectable>{checks.output}</pre>
        </section>
      )}
      <div className={styles.detailCols}>
        <section className={styles.detailSection}>
          <h4 className={styles.detailLabel}>{t("activity")}</h4>
          {worker.activity.length === 0 ? (
            <p className={styles.meta}>{t("noActivity")}</p>
          ) : (
            <ol className={styles.toolList}>
              {worker.activity.map((a) => (
                <li key={a.seq} className={styles.toolRow}>
                  <time className={styles.toolTime}>{clock(a.at_ms)}</time>
                  <span className={styles.toolVerb}>{verb(a.tool)}</span>
                  {a.target && <code className={styles.target} title={a.target}>{a.target}</code>}
                </li>
              ))}
            </ol>
          )}
        </section>
        <section className={styles.detailSection}>
          <h4 className={styles.detailLabel}>{t("files")}</h4>
          {feature.isPending ? (
            <p className={styles.meta}>{t("loading")}</p>
          ) : files.length === 0 ? (
            <p className={styles.meta}>{t("noFiles")}</p>
          ) : (
            <ul className={styles.fileList}>
              {files.map((file) => (
                <li key={file.path} className={styles.fileRow}>
                  <code className={styles.target} title={file.path}>{file.path}</code>
                  <span className={styles.meta}>+{file.added} −{file.removed}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>
      {(canRun || canRetest) && (
        <div className={styles.detailActions}>
          {canRetest && <Button kind="primary" disabled={retest.isPending} onClick={() => retest.mutate(input.worker)}>{t("retest")}</Button>}
          {canRun && <Button disabled={busy} icon={<Icon name="play" size={14} />} onClick={() => gate.run(() => startCheck.mutate(failed?.screen), failed?.screen)}>
            {t(failed ? "rerun" : "run")}
          </Button>}
        </div>
      )}
      <FeatureReady repo={repo} feature={id} queue={screens.data?.queue} gate={gate} />
      {retest.error && <Notice onDismiss={() => retest.reset()}>{retest.error.message}</Notice>}
      {startCheck.error && <Notice onDismiss={() => startCheck.reset()}>{startCheck.error.message}</Notice>}
      {screens.error && <Notice>{screens.error.message}</Notice>}
    </section>
  );
}
