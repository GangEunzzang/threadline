import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { agentName } from "../../shared/agentName";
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
  "runs" | "empty" | "loading" | "running" | "done" | "failed" | "restore" | "checks" | "host" | "connect" | "connecting"
> = {
  en: {
    runs: "Runs", empty: "No runs for this feature yet.", loading: "Loading runs…", running: "Running", done: "Finished", failed: "Failed",
    restore: "Restore files…", checks: "Open checks", host: "Remote host · {host}", connect: "Reconnect", connecting: "Connecting…",
  },
  ko: {
    runs: "실행 기록", empty: "이 기능의 실행 기록이 아직 없어요.", loading: "실행 기록 불러오는 중…", running: "실행 중", done: "완료", failed: "실패",
    restore: "파일 복원…", checks: "점검 열기", host: "원격 호스트 · {host}", connect: "다시 연결", connecting: "연결 중…",
  },
};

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

  return (
    <div className={styles.panel}>
      <section className={styles.card} aria-label={t("runs")}>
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
        {thread.isSuccess && !runs.length && <p className={styles.panelMeta}>{t("empty")}</p>}
        <ul className={styles.runList}>
          {runs.map((event) => {
            const run = event.kind;
            if (run.type !== "run_started") return null;
            const result = finished.get(run.run_id);
            const checkpoint = checkpoints.get(run.run_id);
            const seq = runSeq(run.run_id);
            const message = seq === null ? undefined : messages.get(seq);
            return (
              <li key={event.seq} className={styles.runRow}>
                <div>
                  <strong>{agentName(run.agent)} · {t(result ? result.ok ? "done" : "failed" : "running")}</strong>
                  <p className={styles.panelMeta}>{relativeTime(event.at_ms)} · <code>{run.branch}</code>{checkpoint && <> · {checkpoint.slice(0, 8)}</>}</p>
                  {result?.summary && <p className={styles.cardText}>{result.summary}</p>}
                </div>
                {result && checkpoint && seq !== null && message !== undefined && (
                  <Button kind="ghost" icon={<Icon name="back" size={13} />} disabled={!!feature.last_run?.running || !!feature.checks?.running}
                    onClick={() => open(feature.id, { kind: "rewind", seq, text: message, mode: "files" })}>{t("restore")}</Button>
                )}
              </li>
            );
          })}
        </ul>
      </section>
    </div>
  );
}
