import { useQuery } from "@tanstack/react-query";
import { call, type OwnProcess, type OwnRole, type ResourceItem, type ResourceKind } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useState } from "react";
import { size } from "../../entities/run";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Memory.module.css";

type Key =
  | "memory" | "total" | "totalMac" | "copy" | "copied" | "own" | "agents" | "terminals" | "other" | "noAgents" | "noTerminals" | "noOther"
  | "processes" | "oneProcess" | "asleep" | "working" | "idle" | OwnRole | ResourceKind;

const text: Dict<Key> = {
  en: {
    memory: "Memory",
    total: "Threadline uses {total} in all",
    totalMac: "Threadline uses {total} in all · this Mac {used} of {all}",
    copy: "Copy report",
    copied: "Copied",
    own: "Threadline",
    agents: "Agents",
    terminals: "Terminals",
    other: "Previews and commands",
    noAgents: "No agent is running.",
    noTerminals: "No terminal is open.",
    noOther: "Nothing else is running.",
    processes: "{n} processes",
    oneProcess: "1 process",
    asleep: "Asleep",
    working: "Working",
    idle: "Idle",
    daemon: "Background service",
    app: "App window",
    voice: "Voice",
    cli: "threadline command",
    browser: "Agent browser",
    awake: "Keep awake",
    agent: "Agent run",
    agent_pane: "Agent terminal",
    terminal: "Terminal",
    preview: "Preview",
    command: "Command",
    journey: "Journey",
  },
  ko: {
    memory: "메모리",
    total: "Threadline 전체 {total}",
    totalMac: "Threadline 전체 {total} · 이 Mac {all} 중 {used} 사용",
    copy: "보고서 복사",
    copied: "복사됨",
    own: "Threadline",
    agents: "에이전트",
    terminals: "터미널",
    other: "미리보기·명령",
    noAgents: "실행 중인 에이전트가 없어요.",
    noTerminals: "열린 터미널이 없어요.",
    noOther: "그 밖에 실행 중인 것이 없어요.",
    processes: "프로세스 {n}개",
    oneProcess: "프로세스 1개",
    asleep: "잠듦",
    working: "작업 중",
    idle: "쉬는 중",
    daemon: "백그라운드 서비스",
    app: "앱 창",
    voice: "음성",
    cli: "threadline 명령",
    browser: "에이전트 브라우저",
    awake: "잠자기 방지",
    agent: "에이전트 실행",
    agent_pane: "에이전트 터미널",
    terminal: "터미널",
    preview: "미리보기",
    command: "명령",
    journey: "여정",
  },
};

const GROUPS: { key: "agents" | "terminals" | "other"; empty: "noAgents" | "noTerminals" | "noOther"; kinds: ResourceKind[] }[] = [
  { key: "agents", empty: "noAgents", kinds: ["agent", "agent_pane"] },
  { key: "terminals", empty: "noTerminals", kinds: ["terminal"] },
  { key: "other", empty: "noOther", kinds: ["preview", "command", "journey"] },
];

export function useMemory() {
  return useQuery({ queryKey: ["memory"], queryFn: () => call("memory.get"), refetchInterval: 10_000 });
}

/** Settings → This Mac → Memory: Threadline's own programs, its agents and terminals, with what each holds. */
export function MemorySection() {
  const t = useT(text);
  const memory = useMemory();
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    if (!copied) return;
    const timer = window.setTimeout(() => setCopied(false), 2000);
    return () => window.clearTimeout(timer);
  }, [copied]);
  const v = memory.data;
  const ownLabel = (p: OwnProcess) => (p.role === "other" ? p.name : t(p.role));
  const itemLabel = (i: ResourceItem) => (i.kind === "agent" || i.kind === "agent_pane" ? i.label : i.kind === "terminal" ? t("terminal") : i.label || t(i.kind));
  const itemMeta = (i: ResourceItem) => [i.title ?? i.feature, i.repo_name, i.state === "asleep" ? t("asleep") : i.state === "working" ? t("working") : t("idle")].filter(Boolean).join(" · ");
  const copy = () => {
    if (!v) return;
    const report = `${v.report.split("\n")[0]}, ${new Date().toLocaleString()}\n${v.report.split("\n").slice(1).join("\n")}`;
    void navigator.clipboard.writeText(report).then(() => setCopied(true));
  };

  return (
    <>
      <div className={styles.head}>
        <span className={styles.headText}>
          <h3 className={styles.title}>{t("memory")}</h3>
          <span className={styles.total}>
            {v
              ? v.machine
                ? t("totalMac", { total: size(v.total), used: size(v.machine.memory_used), all: size(v.machine.memory_total) })
                : t("total", { total: size(v.total) })
              : " "}
          </span>
        </span>
        <Button kind="secondary" icon={<Icon name={copied ? "check" : "copy"} size={13} />} disabled={!v} onClick={copy}>
          {copied ? t("copied") : t("copy")}
        </Button>
      </div>
      {memory.error && <Notice>{memory.error.message}</Notice>}
      <div className={styles.card} role="region" aria-label={t("memory")}>
        {!v && !memory.error && (
          <>
            <div className={styles.skeleton} />
            <div className={styles.skeleton} />
          </>
        )}
        {v && (
          <>
            <div className={styles.group}>
              <span>{t("own")}</span>
            </div>
            {v.own.map((p) => (
              <div key={p.pid} className={styles.item}>
                <span className={styles.itemText}>
                  <span className={styles.itemTitle}>{ownLabel(p)}</span>
                  <span className={styles.itemMeta} title={`${p.name} · pid ${p.pid}`}>
                    {p.processes > 1 ? t("processes", { n: p.processes }) : t("oneProcess")}
                  </span>
                </span>
                <span className={styles.num}>{size(p.memory)}</span>
              </div>
            ))}
            {GROUPS.map((g) => {
              const list = v.items.filter((i) => g.kinds.includes(i.kind));
              return (
                <div key={g.key} className={styles.block}>
                  <div className={styles.group}>
                    <span>{t(g.key)}</span>
                    {list.length > 0 && <span>{size(list.reduce((n, i) => n + i.memory, 0))}</span>}
                  </div>
                  {list.length === 0 && <p className={styles.empty}>{t(g.empty)}</p>}
                  {list.map((i) => (
                    <div key={`${i.repo}#${i.id}`} className={styles.item}>
                      <span className={styles.itemText}>
                        <span className={styles.itemTitle}>{itemLabel(i)}</span>
                        <span className={styles.itemMeta} title={itemMeta(i)}>
                          {itemMeta(i)}
                        </span>
                      </span>
                      <span className={styles.num}>{i.state === "asleep" ? "–" : size(i.memory)}</span>
                    </div>
                  ))}
                </div>
              );
            })}
          </>
        )}
      </div>
    </>
  );
}
