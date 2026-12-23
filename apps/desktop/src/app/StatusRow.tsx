import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { outsideRollUp, useLiveSessions } from "../entities/outside";
import { rollUp, useTermAgents } from "../entities/term-agent";
import { bytes, cpu, memoryAlert, useResources } from "../features/resources";
import { rememberAgentNames } from "../shared/agentName";
import { useT, type Dict } from "../shared/i18n";
import { useMachine } from "../shared/machine";
import { keys } from "../shared/queryKeys";
import { useRoute } from "../shared/route";
import { usePopover } from "../shared/usePopover";
import styles from "./Shell.module.css";

const text: Dict<
  | "starting" | "looking" | "ready" | "readyMany" | "noAgent" | "awake" | "awakeTitle" | "usage" | "usageMemory" | "usageCpu" | "usageTitle" | "warn" | "critical" | "warnShort" | "criticalShort"
  | "status" | "macTight" | "macShort" | "agentsTitle" | "termWorking" | "termWaiting" | "termBoth" | "termTitle"
  | "outWorking" | "outWaiting" | "outBoth" | "outTitle"
> = {
  en: {
    starting: "Starting background service…",
    looking: "Looking for agents…",
    ready: "{agents} ready",
    readyMany: "{n} agents ready",
    noAgent: "No agent found",
    awake: "Keeping the Mac awake",
    awakeTitle: "Change in Settings → This Mac",
    usage: "Threadline uses {memory} · CPU {cpu}",
    usageMemory: "Threadline {memory}",
    usageCpu: "CPU {cpu}",
    usageTitle: "What Threadline is using. Open Resources.",
    warn: "Mac memory tight · Threadline {memory}",
    critical: "Mac out of memory · Threadline {memory}",
    warnShort: "Memory tight",
    criticalShort: "Out of memory",
    macTight: "The Mac’s memory is tight; nothing of Threadline’s can be let go right now",
    macShort: "The Mac is out of memory; nothing of Threadline’s can be let go right now",
    status: "Status",
    agentsTitle: "Open Agents",
    termWorking: "{n} working in terminals",
    termWaiting: "{n} waiting in terminals",
    termBoth: "{working} working · {waiting} waiting in terminals",
    termTitle: "Agents you started in Threadline’s terminals. Open All work.",
    outWorking: "{n} working outside Threadline",
    outWaiting: "{n} waiting outside Threadline",
    outBoth: "{working} working · {waiting} waiting outside Threadline",
    outTitle: "Agent sessions in other terminals, in repositories whose outside work is collected. Open the Brief.",
  },
  ko: {
    starting: "백그라운드 서비스를 시작하는 중…",
    looking: "에이전트 찾는 중…",
    ready: "{agents} 준비됐어요",
    readyMany: "에이전트 {n}개 준비됐어요",
    noAgent: "에이전트를 찾지 못했어요",
    awake: "잠자기 방지 중",
    awakeTitle: "설정 → 이 Mac에서 바꿀 수 있어요",
    usage: "Threadline 사용량 {memory} · CPU {cpu}",
    usageMemory: "Threadline {memory}",
    usageCpu: "CPU {cpu}",
    usageTitle: "Threadline 자원 사용량 · 리소스 열기",
    warn: "Mac 메모리 부족 직전 · Threadline {memory}",
    critical: "Mac 메모리 부족 · Threadline {memory}",
    warnShort: "메모리 부족 직전",
    criticalShort: "메모리 부족",
    macTight: "Mac 메모리가 빠듯하지만 Threadline이 줄일 수 있는 건 없어요",
    macShort: "Mac 메모리가 부족하지만 Threadline이 줄일 수 있는 건 없어요",
    status: "상태",
    agentsTitle: "에이전트 열기",
    termWorking: "터미널에서 {n}개 작업 중",
    termWaiting: "터미널에서 {n}개 기다림",
    termBoth: "터미널에서 {working}개 작업 중 · {waiting}개 기다림",
    termTitle: "Threadline 터미널에서 직접 실행한 에이전트 · 전체 작업 열기",
    outWorking: "Threadline 밖에서 {n}개 작업 중",
    outWaiting: "Threadline 밖에서 {n}개 기다림",
    outBoth: "Threadline 밖에서 {working}개 작업 중 · {waiting}개 기다림",
    outTitle: "수집을 켠 저장소에서 다른 터미널로 실행한 에이전트 세션 · 브리프 열기",
  },
};

type Connection = "connecting" | "connected" | "lost";

/** One quiet line at the bottom of the sidebar: agents, memory and keep-awake, with the details a click away. */
export function StatusRow({ connection }: { connection: Connection }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const connected = connection === "connected";
  const { open: popOpen, setOpen, root, button } = usePopover<HTMLDivElement>();
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), enabled: connected, staleTime: 300_000 });
  if (agents.data) rememberAgentNames(agents.data);
  const ready = agents.data?.filter((a) => a.installed).map((a) => a.label) ?? [];
  const awake = useMachine(connected).data?.awake ?? false;
  const res = useResources(false, connected).data;
  const alert = res ? memoryAlert(res) : null;
  const memory = res ? bytes(res.memory) : "";
  const pressure = res?.machine?.pressure ?? "normal";

  const term = rollUp(useTermAgents(connected).data);
  const termLine =
    term.working > 0 && term.waiting > 0
      ? t("termBoth", { working: term.working, waiting: term.waiting })
      : term.waiting > 0
        ? t("termWaiting", { n: term.waiting })
        : term.working > 0
          ? t("termWorking", { n: term.working })
          : null;
  const termDot = term.waiting > 0 ? styles.statusDotOff : styles.statusDotRun;
  const out = outsideRollUp(useLiveSessions(connected).data);
  const outLine =
    out.working > 0 && out.waiting > 0
      ? t("outBoth", { working: out.working, waiting: out.waiting })
      : out.waiting > 0
        ? t("outWaiting", { n: out.waiting })
        : out.working > 0
          ? t("outWorking", { n: out.working })
          : null;
  const outDot = out.waiting > 0 ? styles.statusDotOff : styles.statusDotRun;
  const agentLine = !connected ? t("starting") : agents.isPending ? t("looking") : ready.length > 0 ? t("ready", { agents: ready.join(" · ") }) : t("noAgent");
  // The row is 190px wide: two names never fit, so it counts them and the details name them.
  const agentShort = connected && !agents.isPending && ready.length > 1 ? t("readyMany", { n: ready.length }) : agentLine;
  const agentTone = !connected || ready.length === 0 ? "off" : "ok";
  const alertLine = alert ? t(alert, { memory }) : null;
  const usageLine = res ? t("usage", { memory, cpu: cpu(res.cpu) }) : null;
  const quietPressure = !alert && pressure !== "normal" ? t(pressure === "critical" ? "macShort" : "macTight") : null;
  const title = [alertLine, termLine, outLine, agentLine, usageLine, quietPressure, awake ? t("awake") : null].filter(Boolean).join("\n");

  const open = (fn: () => void) => () => {
    setOpen(false);
    fn();
  };

  return (
    <div className={styles.statusWrap} ref={root}>
      {popOpen && (
        <div className={styles.statusPop} role="dialog" aria-label={t("status")}>
          {alertLine && (
            <button className={styles.statusItem} onClick={open(() => go({ name: "resources" }))} title={t("usageTitle")}>
              <span className={`${styles.statusDot} ${alert === "critical" ? styles.statusDotBad : styles.statusDotOff}`} />
              <span className={styles.statusItemText}>{alertLine}</span>
            </button>
          )}
          {termLine && (
            <button className={styles.statusItem} onClick={open(() => go({ name: "work" }))} title={t("termTitle")}>
              <span className={`${styles.statusDot} ${termDot}`} />
              <span className={styles.statusItemText}>{termLine}</span>
            </button>
          )}
          {outLine && (
            <button className={styles.statusItem} onClick={open(() => go({ name: "brief" }))} title={t("outTitle")}>
              <span className={`${styles.statusDot} ${outDot}`} />
              <span className={styles.statusItemText}>{outLine}</span>
            </button>
          )}
          <button className={styles.statusItem} onClick={open(() => go({ name: "agents" }))} title={t("agentsTitle")}>
            <span className={`${styles.statusDot} ${agentTone === "off" ? styles.statusDotOff : ""}`} />
            <span className={styles.statusItemText}>{agentLine}</span>
          </button>
          {usageLine && (
            <button className={styles.statusItem} onClick={open(() => go({ name: "resources" }))} title={t("usageTitle")}>
              <Icon name="gauge" size={12} />
              <span className={styles.statusItemText}>
                <span className={styles.statusMetric}>{t("usageMemory", { memory })}</span>
                <span className={styles.statusMetric}>{t("usageCpu", { cpu: res ? cpu(res.cpu) : "" })}</span>
              </span>
            </button>
          )}
          {quietPressure && (
            <p className={styles.statusNote}>
              <Icon name="info" size={12} />
              <span className={styles.statusItemText}>{quietPressure}</span>
            </p>
          )}
          {awake && (
            <button className={styles.statusItem} onClick={open(() => go({ name: "settings", at: "mac" }))} title={t("awakeTitle")}>
              <Icon name="sun" size={12} />
              <span className={styles.statusItemText}>{t("awake")}</span>
            </button>
          )}
        </div>
      )}
      <button
        ref={button}
        className={styles.status}
        onClick={() => setOpen(!popOpen)}
        aria-expanded={popOpen}
        aria-label={alertLine ?? termLine ?? outLine ?? agentShort}
        title={title}
      >
        {alertLine ? (
          <>
            <span className={`${styles.statusDot} ${alert === "critical" ? styles.statusDotBad : styles.statusDotOff}`} />
            <span className={styles.statusText} role="status">
              {t(alert === "critical" ? "criticalShort" : "warnShort")} · {memory}
            </span>
          </>
        ) : termLine ? (
          <>
            <span className={`${styles.statusDot} ${termDot}`} />
            <span className={styles.statusText}>{termLine}</span>
          </>
        ) : outLine ? (
          <>
            <span className={`${styles.statusDot} ${outDot}`} />
            <span className={styles.statusText}>{outLine}</span>
          </>
        ) : (
          <>
            <span className={`${styles.statusDot} ${agentTone === "off" ? styles.statusDotOff : ""}`} />
            <span className={styles.statusText}>{agentShort}</span>
          </>
        )}
      </button>
    </div>
  );
}
