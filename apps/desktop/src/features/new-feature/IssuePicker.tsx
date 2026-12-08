import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  call,
  type Issue,
  type IssueSource,
  type RepoInfo,
} from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./NewFeature.module.css";

const LABEL: Record<IssueSource, string> = {
  github: "GitHub",
  linear: "Linear",
  jira: "Jira",
};

export function IssuePicker({ repo }: { repo: RepoInfo }) {
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const trackers = useQuery({
    queryKey: ["trackers", repo.path],
    queryFn: () => call("issues.trackers", { repo: repo.path }),
    staleTime: 60_000,
  });
  const connected = (trackers.data ?? []).filter((t) => t.connected);
  const [picked, setPicked] = useState<IssueSource | null>(null);
  const source = picked ?? connected[0]?.source ?? null;
  const [query, setQuery] = useState("");
  const [submitted, setSubmitted] = useState("");
  const issues = useQuery({
    queryKey: ["issues", repo.path, source, submitted],
    queryFn: () =>
      call("issues.list", {
        repo: repo.path,
        source: source!,
        query: submitted,
      }),
    enabled: !!source,
    staleTime: 60_000,
  });
  const start = useMutation({
    mutationFn: (issue: Issue) =>
      call("feature.from_issue", { repo: repo.path, issue }),
    onSuccess: (f) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: f.id });
    },
  });

  if (trackers.isSuccess && connected.length === 0) {
    return (
      <div className={styles.issueEmpty}>
        <p>Connect GitHub, Linear or Jira to start features from issues.</p>
        <Button onClick={() => go({ name: "settings" })}>Open Settings</Button>
      </div>
    );
  }
  return (
    <div className={styles.issues}>
      <div className={styles.issueBar}>
        {connected.length > 1 && (
          <span
            className={styles.sources}
            role="radiogroup"
            aria-label="Issue tracker"
          >
            {connected.map((t) => (
              <button
                key={t.source}
                role="radio"
                aria-checked={source === t.source}
                className={
                  source === t.source ? styles.sourceOn : styles.source
                }
                onClick={() => setPicked(t.source)}
              >
                {LABEL[t.source]}
              </button>
            ))}
          </span>
        )}
        <form
          className={styles.search}
          onSubmit={(e) => {
            e.preventDefault();
            setSubmitted(query);
          }}
        >
          <input
            className={styles.searchInput}
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={
              source === "github"
                ? "Search open issues"
                : "Search your open issues"
            }
            aria-label="Search issues"
          />
        </form>
      </div>
      {issues.error && <Notice>{issues.error.message}</Notice>}
      {start.error && (
        <Notice onDismiss={() => start.reset()}>{start.error.message}</Notice>
      )}
      {!issues.error && (
        <ul className={styles.issueList}>
          {issues.isPending && source && (
            <li className={styles.issueNone}>Loading issues…</li>
          )}
          {issues.isSuccess && issues.data.length === 0 && (
            <li className={styles.issueNone}>
              No open issues
              {submitted
                ? ` match “${submitted}”`
                : source === "github"
                  ? ""
                  : " assigned to you"}
              .
            </li>
          )}
          {issues.data?.map((i) => (
            <li key={i.url}>
              <button
                className={styles.issue}
                disabled={start.isPending}
                onClick={() => start.mutate(i)}
              >
                <span className={styles.issueKey}>{i.key}</span>
                <span className={styles.issueText}>
                  <span className={styles.issueTitle}>{i.title}</span>
                  {i.labels.length > 0 && (
                    <span className={styles.issueLabels}>
                      {i.labels.join(" · ")}
                    </span>
                  )}
                </span>
                <span className={styles.issueGo}>Start</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
