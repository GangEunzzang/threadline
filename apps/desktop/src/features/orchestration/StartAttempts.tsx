import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useUsage } from "../../entities/usage";
import { agentName } from "../../shared/agentName";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useModelsList, useStartAttempts } from "./attemptsApi";
import { atLimit, defaultPicks, installed, MAX_ATTEMPTS, MIN_ATTEMPTS, type Pick } from "./attemptsModel";
import styles from "./Attempts.module.css";

const text: Dict<
  "title" | "start" | "intro" | "task" | "taskHint" | "attempt" | "agent" | "model" | "defaultModel" | "add" | "remove" | "oneAgent" | "oneAgentBody" | "setUp" | "atLimit" | "limitedPick" | "starts"
> = {
  en: {
    title: "Try several ways",
    start: "Start {n} attempts",
    intro: "Each attempt does the same task in its own folder and branch. Compare them side by side, then keep one.",
    task: "Task",
    taskHint: "Leave empty to build the spec as it is.",
    attempt: "Attempt {n}",
    agent: "Agent",
    model: "Model",
    defaultModel: "Default model",
    add: "Add attempt",
    remove: "Remove attempt {n}",
    oneAgent: "Only {agent} is installed",
    oneAgentBody: "Attempts can use it with different models. Set up another agent to compare agents too.",
    setUp: "Set up agents",
    atLimit: "{agent} (at its limit)",
    limitedPick: "{agent} is at its plan limit. Pick another agent for this attempt.",
    starts: "Agents start right away while slots are free; the rest wait their turn.",
  },
  ko: {
    title: "여러 방법으로 시도",
    start: "시도 {n}개 시작",
    intro: "시도마다 같은 일을 자기 기능 폴더와 브랜치에서 해요. 나란히 비교한 뒤 하나를 남겨요.",
    task: "할 일",
    taskHint: "비워 두면 스펙 그대로 만들어요.",
    attempt: "시도 {n}",
    agent: "에이전트",
    model: "모델",
    defaultModel: "기본 모델",
    add: "시도 추가",
    remove: "시도 {n} 빼기",
    oneAgent: "설치된 에이전트는 {agent}뿐",
    oneAgentBody: "모델을 바꿔 가며 시도할 수 있어요. 에이전트끼리 비교하려면 다른 에이전트를 설정해요.",
    setUp: "에이전트 설정",
    atLimit: "{agent} (한도 도달)",
    limitedPick: "{agent}이(가) 사용 한도에 도달했어요. 이 시도엔 다른 에이전트를 골라 주세요.",
    starts: "빈 자리가 있으면 바로 시작하고, 나머지는 차례를 기다려요.",
  },
};

export function StartAttempts({ repo, lead, onClose, onStarted }: { repo: string; lead: FeatureId; onClose: () => void; onStarted?: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const usage = useUsage();
  const models = useModelsList(repo);
  const [now] = useState(() => Date.now());
  const blocked = atLimit(usage.data, now);
  const ready = installed(agents.data ?? []);
  const [picks, setPicks] = useState<Pick[] | null>(null);
  const [task, setTask] = useState("");
  const start = useStartAttempts(repo, lead);
  const list = picks ?? (agents.data ? defaultPicks(agents.data, blocked) : []);
  const set = (i: number, p: Partial<Pick>) => setPicks(list.map((x, j) => (j === i ? { ...x, ...p } : x)));
  const limited = list.find((p) => blocked.has(p.agent));
  const optionsFor = (agent: string) => models.data?.agents.find((m) => m.agent === agent)?.models ?? [];

  return (
    <ConfirmDialog
      wide
      title={t("title")}
      action={t("start", { n: list.length })}
      busy={start.isPending || list.length < MIN_ATTEMPTS || !!limited}
      onClose={onClose}
      onConfirm={() =>
        start.mutate(
          { attempts: list.map((p) => ({ agent: p.agent, model: p.model || undefined })), task: task.trim() || undefined },
          {
            onSuccess: () => {
              onStarted?.();
              onClose();
            },
          },
        )
      }
    >
      <div className={styles.form}>
        <p className={styles.formIntro}>{t("intro")}</p>
        {agents.data && ready.length === 1 && (
          <div className={styles.fixCard} role="status">
            <Icon name="agents" size={14} />
            <span className={styles.fixText}>
              <span className={styles.fixTitle}>{t("oneAgent", { agent: ready[0]!.label })}</span>
              <span className={styles.fixBody}>{t("oneAgentBody")}</span>
            </span>
            <Button onClick={() => go({ name: "agents" })}>{t("setUp")}</Button>
          </div>
        )}
        <label className={styles.field}>
          <span className={styles.label}>{t("task")}</span>
          <textarea className={styles.textarea} rows={3} value={task} placeholder={t("taskHint")} onChange={(e) => setTask(e.target.value)} />
        </label>
        <ol className={styles.picks}>
          {list.map((p, i) => (
            <li key={i} className={styles.pickRow}>
              <span className={styles.pickName}>{t("attempt", { n: i + 1 })}</span>
              <select aria-label={`${t("attempt", { n: i + 1 })} · ${t("agent")}`} className={styles.select} value={p.agent} onChange={(e) => set(i, { agent: e.target.value, model: "" })}>
                {ready.map((a) => (
                  <option key={a.agent} value={a.agent}>
                    {blocked.has(a.agent) ? t("atLimit", { agent: a.label }) : a.label}
                  </option>
                ))}
              </select>
              <select aria-label={`${t("attempt", { n: i + 1 })} · ${t("model")}`} className={styles.select} value={p.model} onChange={(e) => set(i, { model: e.target.value })}>
                <option value="">{t("defaultModel")}</option>
                {optionsFor(p.agent).map((m) => (
                  <option key={m.id} value={m.id}>
                    {m.label}
                  </option>
                ))}
              </select>
              <Button kind="ghost" aria-label={t("remove", { n: i + 1 })} title={t("remove", { n: i + 1 })} disabled={list.length <= MIN_ATTEMPTS} icon={<Icon name="x" size={12} />} onClick={() => setPicks(list.filter((_, j) => j !== i))} />
            </li>
          ))}
        </ol>
        {list.length < MAX_ATTEMPTS && (
          <span>
            <Button kind="ghost" icon={<Icon name="plus" size={14} />} onClick={() => setPicks([...list, { agent: list[list.length - 1]?.agent ?? ready[0]?.agent ?? "claude_code", model: "" }])}>
              {t("add")}
            </Button>
          </span>
        )}
        <p className={styles.formHint}>{t("starts")}</p>
        {limited && <Notice>{t("limitedPick", { agent: agentName(limited.agent) })}</Notice>}
        {start.error && <Notice>{start.error.message}</Notice>}
      </div>
    </ConfirmDialog>
  );
}
