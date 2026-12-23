import type { FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { duration } from "../../shared/time";
import { useT, type Dict, type T } from "../../shared/i18n";
import { useStopTask } from "./api";
import { useSessionPanel } from "./panel";
import styles from "./Session.module.css";
import { agentLabel, type Task } from "./timeline";

const text: Dict<
  | "helpers" | "agentsOne" | "agents" | "shellsOne" | "shells" | "running" | "failed" | "stopped" | "subagent" | "shell" | "startedBy"
  | "task" | "result" | "working" | "stop" | "close" | "noSteps" | "helper" | "ended" | "show" | "hide" | "startedOne" | "started" | "waiting"
  | "messageIt" | "messageTitle"
> = {
  en: {
    helpers: "Helpers",
    agentsOne: "{n} subagent",
    agents: "{n} subagents",
    shellsOne: "{n} background task",
    shells: "{n} background tasks",
    running: "running · {time}",
    failed: "failed",
    stopped: "stopped",
    subagent: "subagent",
    shell: "background command",
    startedBy: "started by {agent}",
    task: "Task from {agent}",
    result: "Result",
    working: "Working on it",
    stop: "Stop",
    close: "Close",
    noSteps: "No steps yet.",
    helper: "Helper",
    ended: "Ended with the run.",
    show: "Show helpers",
    hide: "Hide helpers",
    startedOne: "Started {n} helper",
    started: "Started {n} helpers",
    waiting: "Waiting for {names}",
    messageIt: "Message it",
    messageTitle: "Claude Code takes messages for a subagent only from its own app, not from tools like Threadline. Message the main agent instead.",
  },
  ko: {
    helpers: "도우미",
    agentsOne: "서브에이전트 {n}개",
    agents: "서브에이전트 {n}개",
    shellsOne: "백그라운드 작업 {n}개",
    shells: "백그라운드 작업 {n}개",
    running: "실행 중 · {time}",
    failed: "실패",
    stopped: "멈춤",
    subagent: "서브에이전트",
    shell: "백그라운드 명령",
    startedBy: "{agent}이(가) 시작",
    task: "{agent}이(가) 맡긴 일",
    result: "결과",
    working: "작업 중",
    stop: "중지",
    close: "닫기",
    noSteps: "아직 진행한 단계가 없어요.",
    helper: "도우미",
    ended: "실행이 끝나면서 멈췄어요.",
    show: "도우미 보기",
    hide: "도우미 숨기기",
    startedOne: "도우미 {n}개 시작",
    started: "도우미 {n}개 시작",
    waiting: "{names} 기다리는 중",
    messageIt: "메시지 보내기",
    messageTitle: "서브에이전트 메시지는 Claude Code 앱에서만 가능 · 메인 에이전트에게 보내기",
  },
};

function taskName(task: Task, fallback: string): string {
  if (task.kind === "shell") return task.description;
  return task.name && task.name !== "general-purpose" ? task.name : fallback;
}

function StateMark({ task }: { task: Task }) {
  if (task.state === "done") return <Icon name="check" size={12} color="var(--tl-ok)" />;
  if (task.state === "failed") return <Icon name="x" size={12} color="var(--tl-bad)" />;
  if (task.state === "stopped") return <span className={styles.markStopped} aria-hidden />;
  return <span className={styles.markRunning} aria-hidden />;
}

function stateText(task: Task, t: T<keyof (typeof text)["en"]>): string {
  if (task.state === "running") return t("running", { time: duration(Date.now() - task.startedAt) });
  if (task.state === "failed") return t("failed");
  if (task.state === "stopped") return t("stopped");
  return task.durationMs ? duration(task.durationMs) : "";
}

/** A line in the agent's reply: how many helpers it started, and which it is waiting for. */
export function HelpersChip({ featureId, tasks, running }: { featureId: string; tasks: Task[]; running: boolean }) {
  const t = useT(text);
  const open = useSessionPanel((s) => s.open);
  const busy = tasks.filter((x) => x.state === "running");
  return (
    <div className={styles.chipRow}>
      <button className={styles.chip} onClick={() => open(featureId, { kind: "helpers", task: tasks[0]?.id ?? null })}>
        <Icon name="agents" size={12} />
        {t.plural(tasks.length, "startedOne", "started")}
      </button>
      {running && busy.length > 0 && (
        <span className={styles.waiting}>
          <span className={styles.markRunning} aria-hidden />
          {t("waiting", { names: busy.map((x) => taskName(x, t("helper"))).join(", ") })}
        </span>
      )}
    </div>
  );
}

export function HelpersStrip({ featureId, tasks, live }: { featureId: string; tasks: Task[]; live: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState<boolean | null>(null);
  const shown = open ?? live;
  const openPanel = useSessionPanel((s) => s.open);
  const selected = useSessionPanel((s) => s.byFeature[featureId]);
  const agents = tasks.filter((x) => x.kind !== "shell").length;
  const shells = tasks.length - agents;
  const counts = [agents > 0 && t.plural(agents, "agentsOne", "agents"), shells > 0 && t.plural(shells, "shellsOne", "shells")].filter(Boolean).join(" · ");
  return (
    <div className={styles.strip}>
      <button className={styles.stripHead} aria-expanded={shown} onClick={() => setOpen(!shown)} title={shown ? t("hide") : t("show")}>
        <span className={styles.stripTitle}>{t("helpers")}</span>
        <span className={styles.stripCount}>{counts}</span>
        <span className={styles.stripChev}>
          <Icon name="down" size={12} />
        </span>
      </button>
      {shown && (
        <ul className={styles.stripList}>
          {tasks.map((task) => (
            <li key={task.id}>
              <button
                className={`${styles.stripRow} ${selected?.kind === "helpers" && selected.task === task.id ? styles.stripRowOn : ""}`}
                onClick={() => openPanel(featureId, { kind: "helpers", task: task.id })}
              >
                <StateMark task={task} />
                <span className={task.kind === "shell" ? styles.stripNameMono : styles.stripName}>{taskName(task, t("helper"))}</span>
                {task.kind !== "shell" && <span className={styles.stripDesc}>{task.description}</span>}
                <span className={`${styles.stripState} ${task.state === "running" ? styles.stateRun : task.state === "failed" ? styles.stateBad : ""}`}>{stateText(task, t)}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export function HelpersPanel({ repo, feature, tasks, agent, taskId }: { repo: string; feature: FeatureView; tasks: Task[]; agent: string; taskId: string | null }) {
  const t = useT(text);
  const open = useSessionPanel((s) => s.open);
  const close = useSessionPanel((s) => s.close);
  const stop = useStopTask(repo, feature.id);
  const task = tasks.find((x) => x.id === taskId) ?? tasks[0];
  if (!task) return null;
  const who = agentLabel(agent);
  const running = task.state === "running" && !!feature.last_run?.running;
  return (
    <div className={styles.panel}>
      {tasks.length > 1 && (
        <div className={styles.taskTabs} role="tablist" aria-label={t("helpers")}>
          {tasks.map((x) => (
            <button key={x.id} role="tab" aria-selected={x.id === task.id} className={`${styles.taskTab} ${x.id === task.id ? styles.taskTabOn : ""}`} onClick={() => open(feature.id, { kind: "helpers", task: x.id })}>
              <StateMark task={x} />
              {taskName(x, t("helper"))}
            </button>
          ))}
        </div>
      )}
      <div className={styles.panelHead}>
        <StateMark task={task} />
        <span className={styles.panelTitle}>{taskName(task, t("helper"))}</span>
        <span className={styles.panelMeta}>
          {[task.kind === "shell" ? t("shell") : t("subagent"), task.kind !== "shell" && task.name, t("startedBy", { agent: who })].filter(Boolean).join(" · ")}
        </span>
        <span className={styles.grow} />
        {running && (
          <Button kind="ghost" icon={<Icon name="x" size={12} />} onClick={() => stop.mutate(task.id)} disabled={stop.isPending}>
            {t("stop")}
          </Button>
        )}
        {running && task.kind === "agent" && (
          <span title={t("messageTitle")}>
            <Button kind="secondary" icon={<Icon name="send" size={12} />} disabled aria-describedby="helper-message-why">
              {t("messageIt")}
            </Button>
          </span>
        )}
        <Button kind="ghost" onClick={() => close(feature.id)}>
          {t("close")}
        </Button>
      </div>
      {stop.error && <Notice onDismiss={() => stop.reset()}>{stop.error.message}</Notice>}
      {running && task.kind === "agent" && (
        <span id="helper-message-why" className="tl-sr-only">
          {t("messageTitle")}
        </span>
      )}
      {(task.prompt || task.description) && (
        <div className={styles.brief}>
          <span className={styles.briefLabel}>{t("task", { agent: who })}</span>
          <span className={styles.briefText}>{task.prompt || task.description}</span>
        </div>
      )}
      {task.steps.length === 0 && task.kind !== "shell" && task.state === "running" && <span className={styles.muted}>{t("noSteps")}</span>}
      {task.steps.length > 0 && (
        <ol className={styles.taskSteps}>
          {task.steps.map((s, i) => (
            <li key={i} className={styles.taskStep} title={s.target}>
              <Icon name="chev" size={11} />
              {s.tool}
              {s.target && <span className={styles.taskTarget}>{s.target}</span>}
            </li>
          ))}
        </ol>
      )}
      {task.state === "running" ? (
        <span className={styles.workingLine}>
          <span className={styles.markRunning} aria-hidden />
          {running ? t("working") : t("ended")}
        </span>
      ) : (
        <div className={styles.result}>
          <span className={styles.briefLabel}>
            {t("result")} · {stateText(task, t) || t(task.state === "stopped" ? "stopped" : "result")}
          </span>
          {task.summary ? <Markdown text={task.summary} /> : <span className={styles.muted}>{task.state === "stopped" ? t("ended") : ""}</span>}
        </div>
      )}
    </div>
  );
}
