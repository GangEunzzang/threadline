import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import styles from "./Agents.module.css";
import { spend } from "./summary";

const NAME: Record<string, string> = { claude_code: "Claude Code", codex: "Codex" };
const PURPOSE = { build: "Build", design: "Design", spec_review: "Spec review", verify: "Spec check" } as const;
const money = (n: number) => `$${n.toFixed(2)}`;
const secs = (ms: number | null) => (ms == null ? "" : ms < 60_000 ? `${Math.round(ms / 1000)}s` : `${Math.round(ms / 60_000)}m`);

export function AgentsScreen({ repo }: { repo: RepoInfo }) {
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const runs = useQuery({ queryKey: ["runs", repo.path], queryFn: () => call("runs.list", { repo: repo.path }), refetchInterval: 5000 });
  const agents = useQuery({ queryKey: ["agents"], queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const stop = useMutation({ mutationFn: (id: string) => call("run.stop", { repo: repo.path, id }), onSuccess: () => void client.invalidateQueries({ queryKey: ["runs", repo.path] }) });
  const list = runs.data ?? [];
  const now = runs.dataUpdatedAt;
  const running = list.filter((r) => r.ok === null && now - r.started_ms < 6 * 60 * 60 * 1000);
  const totals = spend(list, now);

  return (
    <>
      <ScreenHeader crumbs={[{ label: "Agents" }]} />
      <div className={styles.page}>
        <section className={styles.section}>
          <h1 className={styles.hero}>{running.length > 0 ? `${running.length} agent${running.length === 1 ? " is" : "s are"} working` : "No agents working right now"}</h1>
          {running.length > 0 && (
            <div className={styles.card}>
              {running.map((r) => (
                <div key={`${r.feature}-${r.started_ms}`} className={styles.row}>
                  <span className={styles.pulse} aria-hidden />
                  <button className={styles.rowText} onClick={() => go({ name: "feature", id: r.feature })}>
                    <span className={styles.rowTitle}>
                      {r.feature} · {r.title}
                    </span>
                    <span className={styles.rowMeta}>
                      {NAME[r.agent] ?? r.agent} · {PURPOSE[r.purpose]} · started {relativeTime(r.started_ms)}
                    </span>
                  </button>
                  <Button icon={<Icon name="stop" size={12} />} onClick={() => stop.mutate(r.feature)} disabled={stop.isPending}>
                    Stop
                  </Button>
                </div>
              ))}
            </div>
          )}
          {stop.error && <Notice onDismiss={() => stop.reset()}>{stop.error.message}</Notice>}
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>Spend in {repo.name}</h2>
          <div className={styles.spend}>
            {(agents.data ?? []).map((a) => {
              const s = totals.find((t) => t.agent === a.agent);
              return (
                <div key={a.agent} className={styles.spendCard}>
                  <span className={styles.rowTitle}>{a.label}</span>
                  <span className={styles.rowMeta}>{a.installed ? (a.version ? `Version ${a.version}` : "Installed") : "Not installed"}</span>
                  <dl className={styles.figures}>
                    <dt>Today</dt>
                    <dd>{money(s?.today ?? 0)}</dd>
                    <dt>7 days</dt>
                    <dd>{money(s?.week ?? 0)}</dd>
                    <dt>Runs</dt>
                    <dd>{s?.runs ?? 0}</dd>
                  </dl>
                </div>
              );
            })}
          </div>
          <p className={styles.help}>Costs are what each agent reports for its runs here. Plan limits and reset times stay in each agent’s own account, since the CLIs don’t report them.</p>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>Recent runs</h2>
          <div className={styles.card}>
            {list.length === 0 && <p className={styles.none}>No runs yet.</p>}
            {list.slice(0, 50).map((r) => (
              <div key={`${r.feature}-${r.started_ms}`} className={styles.row}>
                <button className={styles.rowText} onClick={() => go({ name: "feature", id: r.feature })}>
                  <span className={styles.rowTitle}>
                    {r.feature} · {r.title}
                  </span>
                  <span className={styles.rowMeta}>
                    {NAME[r.agent] ?? r.agent} · {PURPOSE[r.purpose]} · {relativeTime(r.started_ms)}
                  </span>
                </button>
                <span className={styles.num}>{secs(r.duration_ms)}</span>
                <span className={styles.num}>{r.cost_usd != null ? money(r.cost_usd) : ""}</span>
                <span className={r.ok === null ? styles.stateRun : r.ok ? styles.stateOk : styles.stateBad}>{r.ok === null ? "Running" : r.ok ? "Done" : "Failed"}</span>
              </div>
            ))}
          </div>
        </section>
      </div>
    </>
  );
}
