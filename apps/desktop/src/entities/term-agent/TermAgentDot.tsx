import type { TermAgentState, TermAgentStatus } from "@threadline/api-client";
import { agentName } from "../../shared/agentName";
import { tr, useT, type Dict } from "../../shared/i18n";
import styles from "./TermAgentDot.module.css";

const text: Dict<TermAgentState | "lastPrompt"> = {
  en: { working: "Working", waiting: "Waiting for you", done: "Done", error: "Stopped with an error", lastPrompt: "Last prompt: {prompt}" },
  ko: { working: "작업 중", waiting: "나를 기다림", done: "완료", error: "오류로 멈춤", lastPrompt: "마지막 요청: {prompt}" },
};

export function TermAgentDot({ state }: { state: TermAgentState }) {
  return <span className={`${styles.dot} ${styles[state]}`} aria-hidden />;
}

/** "Claude Code · Waiting for you", then what it waits on and the last prompt, for a tooltip. */
export function termAgentText(s: TermAgentStatus, t = tr(text)) {
  const label = t(s.state);
  const lines = [`${agentName(s.agent)} · ${label}`, s.detail, s.title ? t("lastPrompt", { prompt: s.title }) : null].filter(Boolean);
  return { label, title: lines.join("\n") };
}

export function useTermAgentText() {
  const t = useT(text);
  return (s: TermAgentStatus) => termAgentText(s, t);
}
