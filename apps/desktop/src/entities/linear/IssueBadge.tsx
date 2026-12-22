import type { ReactNode } from "react";
import { useRoute } from "../../shared/route";
import { useLinearView } from "./api";
import styles from "./Linear.module.css";
import { progressOf, StateIcon } from "./marks";
import { issueByKey, stateOf } from "./model";

/** A Linear issue where Threadline's work shows it: its status as Linear has it now, and a way to its page. `fallback` shows when the issue isn't one Threadline has read. */
export function IssueBadge({ repo, issueKey, title, fallback = null }: { repo: string; issueKey: string; title?: string; fallback?: ReactNode }) {
  const go = useRoute((s) => s.go);
  const view = useLinearView(repo).data;
  const issue = issueByKey(view, issueKey);
  if (!view || !issue) return fallback;
  const state = stateOf(view, issue);
  const all = view.teams.find((x) => x.id === issue.team)?.states ?? [];
  return (
    <button type="button" className={styles.badge} title={title ?? issue.title} data-issue-badge={issue.key} onClick={() => go({ name: "issues", id: issue.key })}>
      <StateIcon kind={state?.kind ?? "backlog"} color={state?.color} progress={state ? progressOf(state, all) : 0} />
      <span className={styles.badgeKey}>{issue.key}</span>
      <span className={styles.badgeState}>{state?.name ?? ""}</span>
    </button>
  );
}
