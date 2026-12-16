import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type Detection, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useUsage } from "../../entities/usage";
import { agentName } from "../../shared/agentName";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./Handoff.module.css";

const text: Dict<
  | "title" | "send" | "to" | "fresh" | "note" | "noteHint" | "drafting" | "redraft" | "running" | "stopNow" | "afterTurn" | "oneAgent" | "oneAgentBody" | "setUp" | "atLimit"
  | "limitedTitle" | "handOffTo" | "handOff" | "sameAgent"
> = {
  en: {
    title: "Hand off",
    send: "Hand off to {agent}",
    to: "Hand off to",
    fresh: "{agent} · a fresh session",
    note: "Handoff note",
    noteHint: "The next agent starts from this note and the files in the folder. Edit it before it goes.",
    drafting: "Writing the note…",
    redraft: "Write it again",
    running: "{agent} is working",
    stopNow: "Stop it now and hand off",
    afterTurn: "Let it finish this turn first",
    oneAgent: "Only {agent} is installed",
    oneAgentBody: "This starts a fresh {agent} session with the note. Set up another agent to hand off to it.",
    setUp: "Set up agents",
    atLimit: "{agent} (at its limit)",
    limitedTitle: "{agent} is at its plan limit too. Pick another agent.",
    handOffTo: "Hand off to {agent}",
    handOff: "Hand off…",
    sameAgent: "a fresh session",
  },
  ko: {
    title: "다른 에이전트에게 넘기기",
    send: "{agent}에게 넘기기",
    to: "넘길 대상",
    fresh: "{agent} · 새 세션",
    note: "인계 메모",
    noteHint: "다음 에이전트는 이 메모와 폴더의 파일에서 시작해요. 보내기 전에 고칠 수 있어요.",
    drafting: "메모 쓰는 중…",
    redraft: "다시 쓰기",
    running: "{agent} 작업 중",
    stopNow: "지금 멈추고 넘기기",
    afterTurn: "이번 차례를 마친 뒤 넘기기",
    oneAgent: "설치된 에이전트는 {agent}뿐",
    oneAgentBody: "메모를 들고 새 {agent} 세션을 시작해요. 다른 에이전트에게 넘기려면 먼저 설정해요.",
    setUp: "에이전트 설정",
    atLimit: "{agent} (한도 도달)",
    limitedTitle: "{agent}도 사용 한도에 도달했어요. 다른 에이전트를 골라 주세요.",
    handOffTo: "{agent}에게 넘기기",
    handOff: "넘기기…",
    sameAgent: "새 세션",
  },
};

function limitedAgents(reports: ReturnType<typeof useUsage>["data"]): Set<string> {
  const now = Date.now();
  return new Set((reports ?? []).filter((r) => r.windows.some((w) => w.used_percent >= 100 && (w.resets_ms == null || w.resets_ms > now))).map((r) => r.agent));
}

/** The agent a handoff goes to first: another installed one that isn't at its limit, else a fresh session of the same. */
export function handoffTarget(feature: FeatureView, agents: Detection[], limited: Set<string>): string {
  const from = feature.last_run?.agent ?? "claude_code";
  const other = agents.find((a) => a.installed && a.agent !== from && !limited.has(a.agent));
  return other?.agent ?? from;
}

export function useInstalledAgents() {
  return useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
}

export function HandoffDialog({ repo, feature, initial, onClose }: { repo: string; feature: FeatureView; initial?: string; onClose: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const agents = useInstalledAgents();
  const usage = useUsage();
  const limited = limitedAgents(usage.data);
  const installed = (agents.data ?? []).filter((a) => a.installed);
  const from = feature.last_run?.agent ?? null;
  const [to, setTo] = useState<string | null>(initial ?? null);
  const target = to ?? (agents.data ? handoffTarget(feature, agents.data, limited) : null);
  const [note, setNote] = useState<{ for: string; text: string } | null>(null);
  const [stop, setStop] = useState(true);
  const draft = useQuery({
    queryKey: ["handoff-draft", repo, feature.id, target],
    queryFn: () => call("handoff.draft", { repo, id: feature.id, agent: target ?? undefined }),
    enabled: !!target,
    staleTime: Infinity,
  });
  const body = note && note.for === target ? note.text : (draft.data?.note ?? "");
  const send = useMutation({
    mutationFn: () => call("handoff.send", { repo, id: feature.id, agent: target ?? undefined, note: body, stop }),
    onSuccess: (view) => {
      client.setQueryData(keys.feature(repo, feature.id), view);
      void client.invalidateQueries({ queryKey: keys.thread(repo, feature.id) });
      void client.invalidateQueries({ queryKey: keys.features(repo) });
      onClose();
    },
  });
  const running = !!feature.last_run?.running;
  const blocked = !!target && limited.has(target) && target !== from;
  const label = (a: Detection) => {
    const name = a.agent === from ? t("fresh", { agent: a.label }) : a.label;
    return limited.has(a.agent) ? t("atLimit", { agent: name }) : name;
  };
  return (
    <ConfirmDialog
      wide
      title={t("title")}
      action={t("send", { agent: target ? (target === from ? `${agentName(target)} · ${t("sameAgent")}` : agentName(target)) : "" })}
      busy={send.isPending || !body.trim() || !target || blocked}
      onClose={onClose}
      onConfirm={() => send.mutate()}
    >
      <div className={styles.form}>
        {agents.data && installed.length === 1 && (
          <div className={styles.fixCard} role="status">
            <Icon name="agents" size={14} />
            <span className={styles.fixText}>
              <span className={styles.fixTitle}>{t("oneAgent", { agent: installed[0]!.label })}</span>
              <span className={styles.fixBody}>{t("oneAgentBody", { agent: installed[0]!.label })}</span>
            </span>
            <Button onClick={() => go({ name: "agents" })}>{t("setUp")}</Button>
          </div>
        )}
        <label className={styles.row}>
          <span className={styles.label}>{t("to")}</span>
          <select className={styles.select} value={target ?? ""} onChange={(e) => setTo(e.target.value)}>
            {installed.map((a) => (
              <option key={a.agent} value={a.agent}>
                {label(a)}
              </option>
            ))}
          </select>
        </label>
        {running && (
          <fieldset className={styles.choice}>
            <legend className={styles.label}>{t("running", { agent: agentName(from ?? "claude_code") })}</legend>
            <label className={styles.radio}>
              <input type="radio" name="handoff-stop" checked={stop} onChange={() => setStop(true)} />
              {t("stopNow")}
            </label>
            <label className={styles.radio}>
              <input type="radio" name="handoff-stop" checked={!stop} onChange={() => setStop(false)} />
              {t("afterTurn")}
            </label>
          </fieldset>
        )}
        <div className={styles.noteHead}>
          <span className={styles.label}>{t("note")}</span>
          <span className={styles.grow} />
          {note && note.for === target && (
            <Button kind="ghost" onClick={() => setNote(null)}>
              {t("redraft")}
            </Button>
          )}
        </div>
        <textarea
          className={styles.note}
          aria-label={t("note")}
          rows={16}
          value={draft.isPending && !note ? "" : body}
          placeholder={draft.isPending ? t("drafting") : undefined}
          onChange={(e) => target && setNote({ for: target, text: e.target.value })}
          data-selectable
        />
        <p className={styles.hint}>{t("noteHint")}</p>
        {blocked && target && <Notice>{t("limitedTitle", { agent: agentName(target) })}</Notice>}
        {draft.error && <Notice>{draft.error.message}</Notice>}
        {send.error && <Notice>{send.error.message}</Notice>}
      </div>
    </ConfirmDialog>
  );
}

/** Opens the handoff dialog; `primary` when it is the way out of a plan limit. */
export function HandoffButton({ repo, feature, primary, kind = "ghost" }: { repo: string; feature: FeatureView; primary?: boolean; kind?: "ghost" | "secondary" }) {
  const t = useT(text);
  const agents = useInstalledAgents();
  const usage = useUsage();
  const [open, setOpen] = useState(false);
  const target = agents.data ? handoffTarget(feature, agents.data, limitedAgents(usage.data)) : null;
  const from = feature.last_run?.agent;
  const words = primary && target && target !== from ? t("handOffTo", { agent: agentName(target) }) : t("handOff");
  return (
    <>
      <Button kind={primary ? "primary" : kind} icon={<Icon name="reply" size={14} />} onClick={() => setOpen(true)}>
        {words}
      </Button>
      {open && <HandoffDialog repo={repo} feature={feature} initial={target ?? undefined} onClose={() => setOpen(false)} />}
    </>
  );
}
