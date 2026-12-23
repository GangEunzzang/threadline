import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { useState } from "react";
import { runEndOf, runEndText } from "../../entities/feature";
import { agentName } from "../../shared/agentName";
import { withoutBlocks } from "../../shared/agentText";
import { Markdown } from "../../shared/Markdown";
import { Quote, Truncate } from "../../shared/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { hostOf, remoteOf, useHosts } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { relativeTime } from "../../shared/time";
import { useThread } from "./api";
import { useSessionPanel } from "./panel";
import { runSeq } from "./timeline";
import styles from "./Session.module.css";

const text: Dict<
  "runs" | "empty" | "emptyBody" | "loading" | "running" | "done" | "restore" | "checks" | "host" | "connect" | "connecting" | "said" | "all" | "less"
> = {
  en: {
    runs: "Runs", empty: "No runs yet", emptyBody: "Each time an agent works on this feature, the run shows up here with what it changed.", loading: "Loading runs…", running: "Running", done: "Finished",
    restore: "Restore files…", checks: "Open checks", host: "Remote host · {host}", connect: "Reconnect", connecting: "Connecting…", said: "{agent} said", all: "Show all", less: "Show less",
  },
  ko: {
    runs: "실행 기록", empty: "아직 실행 기록이 없어요", emptyBody: "에이전트가 이 기능에서 일할 때마다 무엇을 바꿨는지와 함께 여기에 쌓여요.", loading: "실행 기록 불러오는 중…", running: "실행 중", done: "완료",
    restore: "파일 복원…", checks: "점검 열기", host: "원격 호스트 · {host}", connect: "다시 연결", connecting: "연결 중…", said: "{agent}의 말", all: "전체 보기", less: "접기",
  },
};

/** What the agent said when the run ended: its words, so a quote; a long answer shows its first lines until opened. */
function RunSaid({ agent, text: said }: { agent: string; text: string }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const long = said.length > 280 || said.split("\n").length > 4;
  return (
    <Quote as="block" label={t("said", { agent })} className={styles.runSaid}>
      <div className={long && !open ? styles.runSaidClamp : undefined}>
        <Markdown text={said} />
      </div>
      {long && (
        <button className={styles.runSaidMore} aria-expanded={open} onClick={() => setOpen(!open)}>
          {t(open ? "less" : "all")}
        </button>
      )}
    </Quote>
  );
}

export function RunHistory({ repo, feature, onChecks }: { repo: string; feature: FeatureView; onChecks: () => void }) {
  const t = useT(text);
  const thread = useThread(repo, feature.id);
  const open = useSessionPanel((state) => state.open);
  const client = useQueryClient();
  const remote = remoteOf(repo);
  const hosts = useHosts(!!remote);
  const host = hostOf(hosts.data?.hosts, repo);
  const connect = useMutation({
    mutationFn: (alias: string) => call("remote.connect", { alias }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: keys.remoteHosts });
      void client.invalidateQueries({ queryKey: keys.feature(repo, feature.id) });
      void client.invalidateQueries({ queryKey: keys.thread(repo, feature.id) });
    },
  });

  const events = thread.data ?? [];
  const finished = new Map(events.flatMap((e) => e.kind.type === "run_finished" ? [[e.kind.run_id, e.kind] as const] : []));
  const checkpoints = new Map(events.flatMap((e) => e.kind.type === "files_snapshot" ? [[e.kind.run_id, e.kind.commit] as const] : []));
  const messages = new Map(events.flatMap((e) => e.kind.type === "message_sent" ? [[e.seq, e.kind.text] as const] : []));
  const runs = events.filter((e) => e.kind.type === "run_started").slice(-20).reverse();

  const head = (
    <>
      <div className={styles.cardHead}>
        <h2 className={styles.cardTitle}>{t("runs")}</h2>
        <Button kind="ghost" onClick={onChecks}>{t("checks")}</Button>
      </div>
      {remote && (
        <div className={styles.cardHead}>
          <span className={styles.panelMeta}>{t("host", { host: remote.host })}</span>
          {host?.state !== "connected" && (
            <Button disabled={connect.isPending} onClick={() => connect.mutate(remote.host)}>
              {t(connect.isPending ? "connecting" : "connect")}
            </Button>
          )}
        </div>
      )}
      {connect.error && <Notice>{connect.error.message}</Notice>}
      {thread.error && <Notice>{thread.error.message}</Notice>}
      {thread.isPending && <p className={styles.panelMeta}>{t("loading")}</p>}
    </>
  );

  return (
    <div className={styles.panel}>
      {runs.length === 0 && head}
      {thread.isSuccess && !runs.length && (
        <StateCard size="inline" icon="clock" title={t("empty")}>
          {t("emptyBody")}
        </StateCard>
      )}
      {runs.length > 0 && (
        <section className={styles.card} aria-label={t("runs")}>
          {head}
          <ul className={styles.runList}>
            {runs.map((event) => {
              const run = event.kind;
              if (run.type !== "run_started") return null;
              const result = finished.get(run.run_id);
              const end = runEndOf(result);
              const ended = end && end !== "finished" ? end : null;
              const checkpoint = checkpoints.get(run.run_id);
              const seq = runSeq(run.run_id);
              const message = seq === null ? undefined : messages.get(seq);
              return (
                <li key={event.seq} className={styles.runRow}>
                  <div>
                    <strong>{agentName(run.agent)}</strong> <Badge tone={result ? (ended === "failed" ? "bad" : ended ? "neutral" : "ok") : "accent"}>{!result ? t("running") : ended ? runEndText(ended, "badge") : t("done")}</Badge>
                    <p className={styles.runMeta}>
                      <span>{relativeTime(event.at_ms)}</span>
                      <Truncate middle className={styles.runBranch}>{run.branch}</Truncate>
                      {checkpoint && <code>{checkpoint.slice(0, 8)}</code>}
                    </p>
                    {result?.summary && withoutBlocks(result.summary) && <RunSaid agent={agentName(run.agent)} text={withoutBlocks(result.summary)} />}
                  </div>
                  {result && checkpoint && seq !== null && message !== undefined && (
                    <Button kind="ghost" icon={<Icon name="undo" size={13} />} disabled={!!feature.last_run?.running || !!feature.checks?.running}
                      onClick={() => open(feature.id, { kind: "rewind", seq, text: message, mode: "files" })}>{t("restore")}</Button>
                  )}
                </li>
              );
            })}
          </ul>
        </section>
      )}
    </div>
  );
}
