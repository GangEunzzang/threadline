import type { FeatureView, PrStatus } from "@threadline/api-client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { usePrFeedback } from "./api";
import styles from "./Ship.module.css";

const LABEL = { pass: "Passed", fail: "Failed", pending: "Running", skipped: "Skipped" } as const;

export function PrPanel({ repo, feature, status, loading, error, onRefresh }: { repo: string; feature: FeatureView; status?: PrStatus; loading: boolean; error: Error | null; onRefresh: () => void }) {
  const feedback = usePrFeedback(repo, feature.id);
  const url = feature.shipped?.url;
  if (!url) return null;
  const failing = status?.checks.filter((c) => c.state === "fail") ?? [];
  const hasFeedback = failing.length > 0 || (status?.comments.length ?? 0) > 0;
  const running = !!feature.last_run?.running;
  return (
    <section className={styles.card} aria-label="Pull request">
      <div className={styles.cardHead}>
        <h3 className={styles.cardTitle}>Pull request{status ? ` · ${status.state.toLowerCase()}` : ""}</h3>
        <Button kind="ghost" onClick={onRefresh} disabled={loading}>
          {loading ? "Checking…" : "Refresh"}
        </Button>
        <Button onClick={() => void openUrl(url)}>Open on GitHub</Button>
      </div>
      {error && <Notice>{error.message}</Notice>}
      {status && status.checks.length > 0 && (
        <ul className={styles.prChecks}>
          {status.checks.map((c) => (
            <li key={c.name} className={styles.prCheck}>
              <span className={c.state === "pass" ? styles.ok : c.state === "fail" ? styles.bad : styles.muted}>{LABEL[c.state]}</span>
              <span className={styles.prCheckName}>{c.name}</span>
              {c.url && (
                <button className={styles.link} onClick={() => void openUrl(c.url!)}>
                  Logs
                </button>
              )}
            </li>
          ))}
        </ul>
      )}
      {status && status.checks.length === 0 && <p className={styles.help}>No CI checks reported for this pull request.</p>}
      {status && status.comments.length > 0 && (
        <ul className={styles.prComments}>
          {status.comments.map((c, i) => (
            <li key={i} className={styles.prComment}>
              <span className={styles.prCommentWho}>
                {c.author}
                {c.path ? ` · ${c.path}${c.line ? `:${c.line}` : ""}` : ""}
              </span>
              <span className={styles.prCommentBody}>{c.body}</span>
            </li>
          ))}
        </ul>
      )}
      {hasFeedback && (
        <div className={styles.prAction}>
          <span className={styles.help}>
            The agent gets {failing.length > 0 ? `${failing.length} failing check${failing.length === 1 ? "" : "s"}` : ""}
            {failing.length > 0 && status && status.comments.length > 0 ? " and " : ""}
            {status && status.comments.length > 0 ? `${status.comments.length} comment${status.comments.length === 1 ? "" : "s"}` : ""} in one message. Ship again afterwards to push the fixes.
          </span>
          <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={feedback.isPending || running} onClick={() => feedback.mutate()}>
            Send to the agent
          </Button>
        </div>
      )}
      {feedback.error && <Notice onDismiss={() => feedback.reset()}>{feedback.error.message}</Notice>}
    </section>
  );
}
