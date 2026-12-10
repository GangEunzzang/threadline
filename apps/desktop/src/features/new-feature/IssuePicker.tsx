import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  call,
  type Issue,
  type IssueSource,
  type RepoInfo,
} from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { startParams } from "./BranchFrom";
import styles from "./NewFeature.module.css";

const LABEL: Record<IssueSource, string> = {
  github: "GitHub",
  linear: "Linear",
  jira: "Jira",
};

const text: Dict<
  "connect" | "openSettings" | "tracker" | "searchOpen" | "searchYours" | "search" | "loading" | "noneMatch" | "none" | "noneAssigned" | "start"
> = {
  en: {
    connect: "Connect GitHub, Linear or Jira to start features from issues.",
    openSettings: "Open Settings",
    tracker: "Issue tracker",
    searchOpen: "Search open issues",
    searchYours: "Search your open issues",
    search: "Search issues",
    loading: "Loading issues…",
    noneMatch: "No open issues match “{query}”.",
    none: "No open issues.",
    noneAssigned: "No open issues assigned to you.",
    start: "Start",
  },
  ko: {
    connect: "GitHub, Linear, Jira를 연결하면 이슈에서 기능을 시작할 수 있어요.",
    openSettings: "설정 열기",
    tracker: "이슈 트래커",
    searchOpen: "열린 이슈 검색",
    searchYours: "내 열린 이슈 검색",
    search: "이슈 검색",
    loading: "이슈를 불러오는 중…",
    noneMatch: "“{query}”와 맞는 열린 이슈가 없어요.",
    none: "열린 이슈가 없어요.",
    noneAssigned: "나에게 배정된 열린 이슈가 없어요.",
    start: "시작",
  },
};

export function IssuePicker({ repo, from }: { repo: RepoInfo; from: string }) {
  const t = useT(text);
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
      call("feature.from_issue", { repo: repo.path, issue, ...startParams(from) }),
    onSuccess: (f) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: f.id });
    },
  });

  if (trackers.isSuccess && connected.length === 0) {
    return (
      <div className={styles.issueEmpty}>
        <p>{t("connect")}</p>
        <Button onClick={() => go({ name: "settings" })}>{t("openSettings")}</Button>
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
            aria-label={t("tracker")}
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
                ? t("searchOpen")
                : t("searchYours")
            }
            aria-label={t("search")}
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
            <li className={styles.issueNone}>{t("loading")}</li>
          )}
          {issues.isSuccess && issues.data.length === 0 && (
            <li className={styles.issueNone}>
              {submitted
                ? t("noneMatch", { query: submitted })
                : source === "github"
                  ? t("none")
                  : t("noneAssigned")}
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
                <span className={styles.issueGo}>{t("start")}</span>
              </button>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
