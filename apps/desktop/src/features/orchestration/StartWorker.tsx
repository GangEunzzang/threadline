import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type WorkerView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./Workers.module.css";

const text: Dict<"title" | "role" | "implement" | "review" | "test" | "agent" | "defaultAgent" | "task" | "after" | "now" | "start" | "isolated" | "readOnly" | "empty" | "useResult" | "noResult"> = {
  en: {
    title: "Add a worker", role: "Role", implement: "Implementation", review: "Review", test: "Testing",
    agent: "Agent", defaultAgent: "Repository default", task: "What should the worker do?", after: "Start after",
    now: "As soon as an agent is available", start: "Start worker", empty: "Describe the task first.",
    readOnly: "Review uses read-only agent mode.",
    isolated: "Each worker runs in its own worktree. Open its changes to review what it did.",
    useResult: "Start from this worker’s saved changes",
    noResult: "This worker has no saved changes to pass on. Run it again to save its result.",
  },
  ko: {
    title: "워커 추가", role: "역할", implement: "구현", review: "리뷰", test: "테스트",
    agent: "에이전트", defaultAgent: "저장소 기본값", task: "워커에게 무엇을 맡길까요?", after: "시작 조건",
    now: "에이전트를 쓸 수 있을 때", start: "워커 시작", empty: "맡길 일을 적어 주세요.",
    readOnly: "리뷰는 읽기 전용 에이전트 모드로 실행해요.",
    isolated: "워커마다 별도 작업 폴더에서 실행돼요. 워커를 열어 변경 내용을 검토할 수 있어요.",
    useResult: "이 워커의 저장된 변경에서 시작",
    noResult: "넘겨받을 저장된 변경 없음. 이 워커를 다시 실행하면 결과가 저장돼요.",
  },
};

export function StartWorker({ repo, parent, workers, onClose }: { repo: string; parent: FeatureId; workers: WorkerView[]; onClose: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const [role, setRole] = useState<"implement" | "review" | "test">("implement");
  const [agent, setAgent] = useState("");
  const [task, setTask] = useState("");
  const [after, setAfter] = useState("");
  const [useResult, setUseResult] = useState<boolean | null>(null);
  const [required, setRequired] = useState(false);
  const source = workers.find((worker) => worker.id === after);
  const canUseResult = !!source && source.parent === parent && !source.read_only && (source.state !== "done" || !!source.output);
  const takeResult = canUseResult && (useResult ?? role !== "implement");
  const start = useMutation({
    mutationFn: () => call("worker.start", {
      repo, parent, title: t(role), task: task.trim(), agent: agent || undefined, read_only: role === "review",
      after: after && !takeResult ? [after] : undefined, input_from: takeResult ? source?.id : undefined,
    }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: keys.workers(repo, parent) });
      void client.invalidateQueries({ queryKey: keys.feature(repo, parent) });
      void client.invalidateQueries({ queryKey: keys.features(repo) });
      onClose();
    },
  });

  return (
    <ConfirmDialog title={t("title")} action={t("start")} busy={start.isPending} onClose={onClose} onConfirm={() => {
      if (!task.trim()) setRequired(true);
      else start.mutate();
    }}>
      <div className={styles.form}>
        <p className={styles.meta}>{t("isolated")}</p>
        <label>{t("role")}
          <select value={role} onChange={(e) => { setRole(e.target.value as typeof role); setAgent(""); }}>
            <option value="implement">{t("implement")}</option><option value="review">{t("review")}</option><option value="test">{t("test")}</option>
          </select>
        </label>
        <label>{t("agent")}
          <select value={agent} onChange={(e) => setAgent(e.target.value)}>
            <option value="">{t("defaultAgent")}</option>
            {agents.data?.filter((item) => item.installed && (role !== "review" || item.agent === "claude_code" || item.agent === "codex")).map((item) => <option key={item.agent} value={item.agent}>{item.label}</option>)}
          </select>
        </label>
        {role === "review" && <p className={styles.meta}>{t("readOnly")}</p>}
        {workers.length > 0 && (
          <label>{t("after")}
            <select value={after} onChange={(e) => setAfter(e.target.value)}>
              <option value="">{t("now")}</option>
              {workers.filter((worker) => worker.state !== "failed").map((worker) => <option key={worker.id} value={worker.id}>{worker.id} · {worker.title}</option>)}
            </select>
          </label>
        )}
        {canUseResult && (
          <label className={styles.option}>
            <input type="checkbox" checked={takeResult} onChange={(e) => setUseResult(e.target.checked)} />
            {t("useResult")}
          </label>
        )}
        {source?.parent === parent && source.state === "done" && !source.output && !source.read_only && <p className={styles.meta}>{t("noResult")}</p>}
        <label>{t("task")}
          <textarea className={styles.answerInput} value={task} onChange={(e) => { setTask(e.target.value); setRequired(false); }} />
        </label>
        {required && <Notice>{t("empty")}</Notice>}
        {start.error && <Notice>{start.error.message}</Notice>}
      </div>
    </ConfirmDialog>
  );
}

export function StopWorker({ repo, parent, worker, label }: { repo: string; parent: FeatureId; worker: FeatureId; label: string }) {
  const t = useT(stopText);
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const stop = useMutation({
    mutationFn: () => call("workers.stop", { repo, id: worker }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: keys.workers(repo, parent) });
      void client.invalidateQueries({ queryKey: keys.feature(repo, worker) });
      setOpen(false);
    },
  });

  return (
    <div className={styles.workerAction}>
      <Button kind="ghost" onClick={() => setOpen(true)}>{t("stop")}</Button>
      {open && (
        <ConfirmDialog title={label} action={t("stop")} danger busy={stop.isPending} onClose={() => setOpen(false)} onConfirm={() => stop.mutate()}>
          <p>{t("body")}</p>
          {stop.error && <Notice>{stop.error.message}</Notice>}
        </ConfirmDialog>
      )}
    </div>
  );
}

const stopText: Dict<"stop" | "body"> = {
  en: { stop: "Stop worker", body: "This stops the worker and any workers it started." },
  ko: { stop: "워커 중단", body: "이 워커와 이 워커가 시작한 하위 워커를 멈춰요." },
};
