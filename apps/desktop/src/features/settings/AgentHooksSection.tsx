import type { AgentHook } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { planAgentHooks, useAgentHooks, useHookConsent, useHookTrust, useSetAgentHooks } from "../../entities/term-agent";
import type { ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Settings.module.css";

const text: Dict<"title" | "help" | "on" | "turnOn" | "remove" | "notFound" | "at" | "missing" | "loadFailed" | "retry" | "untrusted" | "outdated" | "update" | "why"> = {
  en: {
    title: "Agent hooks",
    help: "When you run Claude Code or Codex yourself in one of Threadline’s terminals, a small hook tells Threadline whether it’s working, waiting for you or done, so the tab, All work and notifications show it. Outside Threadline’s terminals it only reports for repositories where collecting work done outside Threadline is on (below), and other tools’ hooks stay as they are.",
    on: "On",
    turnOn: "Turn on",
    remove: "Remove",
    notFound: "Not on this Mac",
    at: "Hooks in {path}",
    missing: "This copy of Threadline has no command-line tool for the hooks to call. Build it with cargo build -p tl-cli, or use a released app.",
    loadFailed: "Couldn’t check the agents’ hooks.",
    retry: "Try again",
    untrusted: "Codex won’t run these until it trusts them, so nothing reports yet. Trust them here, or start codex and choose “Trust all and continue”.",
    outdated: "One newer hook is missing: it tells Threadline the moment the agent asks for permission.",
    update: "Update",
    why: "The hooks tell Threadline whether the agent is working, waiting for you or done. This is what goes into its settings:",
  },
  ko: {
    title: "에이전트 훅",
    help: "Threadline 터미널에서 Claude Code나 Codex를 직접 실행하면 작은 훅이 작업 중·나를 기다림·완료를 알려 줘요. 탭, 전체 작업, 알림에 보여요. Threadline 터미널 밖에서는 ‘밖에서 한 작업 모으기’를 켠 저장소에서만 보고하고(아래), 다른 도구의 훅은 그대로 둬요.",
    on: "켜짐",
    turnOn: "켜기",
    remove: "빼기",
    notFound: "이 Mac에 없음",
    at: "{path}의 훅",
    missing: "이 Threadline에는 훅이 부를 명령줄 도구가 없어요. cargo build -p tl-cli로 만들거나 배포된 앱을 써 주세요.",
    loadFailed: "에이전트 훅을 확인하지 못했어요.",
    retry: "다시 시도",
    untrusted: "Codex가 이 훅을 신뢰하기 전에는 실행하지 않아서 아직 아무것도 보고되지 않아요. 여기서 신뢰하거나, codex를 실행해 “Trust all and continue”를 골라 주세요.",
    outdated: "새로 생긴 훅 하나가 빠져 있어요. 에이전트가 권한을 물어보는 바로 그때 알려 주는 훅이에요.",
    update: "업데이트",
    why: "훅은 에이전트가 작업 중인지, 나를 기다리는지, 끝났는지 Threadline에 알려 줘요. 설정에 들어가는 내용은 이래요.",
  },
};

export function AgentHooksSection() {
  const t = useT(text);
  const hooks = useAgentHooks();
  const set = useSetAgentHooks();
  const consent = useHookConsent();
  const trust = useHookTrust();
  const v = hooks.data;
  const change = (agent: string, on: boolean) =>
    on ? void consent.ask({ plan: () => planAgentHooks([agent]), why: t("why"), run: (given) => set.mutateAsync({ on: true, agents: [agent], consent: given }) }) : set.mutate({ on: false, agents: [agent] });
  const error = set.error ?? consent.error ?? trust.error;
  return (
    <section className={styles.section} aria-labelledby="agent-hooks-title">
      <h2 id="agent-hooks-title" className={styles.sectionTitle}>
        {t("title")}
      </h2>
      <p className={styles.help}>{t("help")}</p>
      {error && <Notice onDismiss={() => (set.reset(), consent.reset(), trust.reset())}>{error.message}</Notice>}
      {v && !v.ready && <Notice>{t("missing")}</Notice>}
      <div className={styles.card}>
        {hooks.isPending && (
          <>
            <div className={styles.skeleton} aria-hidden />
            <div className={styles.skeleton} aria-hidden />
          </>
        )}
        {hooks.error && (
          <div className={styles.row}>
            <span className={`${styles.rowText} ${styles.rowBad}`}>{t("loadFailed")}</span>
            <Button onClick={() => void hooks.refetch()}>{t("retry")}</Button>
          </div>
        )}
        {v?.agents.map((a) => (
          <Row key={a.agent} hook={a} ready={v.ready} busy={consent.busy || (set.isPending && set.variables?.agents?.[0] === a.agent)} trust={trust.button} onChange={(on) => change(a.agent, on)} />
        ))}
      </div>
      {consent.dialog}
    </section>
  );
}

function Row({ hook, ready, busy, trust, onChange }: { hook: AgentHook; ready: boolean; busy: boolean; trust: ReactNode; onChange: (on: boolean) => void }) {
  const t = useT(text);
  return (
    <div className={styles.row}>
      <span className={styles.rowText}>
        <span className={styles.inline}>
          <span className={styles.rowTitle}>{hook.name}</span>
          {hook.installed && !hook.untrusted && <Badge tone="ok">{t("on")}</Badge>}
        </span>
        {hook.error ? (
          <span className={`${styles.rowMetaWrap} ${styles.rowBad}`}>{hook.error}</span>
        ) : !hook.found && !hook.installed ? (
          <span className={styles.rowMeta}>{t("notFound")}</span>
        ) : (
          <span className={styles.rowMeta} title={hook.config}>
            {t("at", { path: hook.config })}
          </span>
        )}
        {hook.untrusted && !hook.error && <span className={`${styles.rowMetaWrap} ${styles.rowBad}`}>{t("untrusted")}</span>}
        {hook.outdated && !hook.error && <span className={styles.rowMetaWrap}>{t("outdated")}</span>}
      </span>
      {hook.untrusted && !hook.error && trust}
      {hook.outdated && !hook.error && (
        <Button kind="primary" disabled={busy || !ready} onClick={() => onChange(true)}>
          {t("update")}
        </Button>
      )}
      {hook.installed ? (
        <Button disabled={busy} onClick={() => onChange(false)}>
          {t("remove")}
        </Button>
      ) : (
        hook.found && (
          <Button kind="primary" disabled={busy || !ready || !!hook.error} onClick={() => onChange(true)}>
            {t("turnOn")}
          </Button>
        )
      )}
    </div>
  );
}
