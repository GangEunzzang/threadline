import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  call,
  type Issue,
  type IssueSource,
  type RepoInfo,
  type RepoPick,
} from "@threadline/api-client";
import { useState } from "react";
import { defaultTracker } from "./tracker";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { TrackerRows } from "../../shared/connect/Trackers";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { startParams } from "./BranchFrom";
import { Segmented, Truncate } from "../../shared/ui";
import styles from "./NewFeature.module.css";

const LABEL: Record<IssueSource, string> = {
  github: "GitHub",
  linear: "Linear",
  jira: "Jira",
};

const text: Dict<
  "connect" | "tracker" | "searchOpen" | "searchYours" | "search" | "loading" | "noneMatch" | "none" | "others" | "noneAssigned" | "start"
> = {
  en: {
    connect: "Connect GitHub, Linear or Jira to start features from issues.",
    tracker: "Issue tracker",
    searchOpen: "Search open issues",
    searchYours: "Search your open issues",
    search: "Search issues",
    loading: "Loading issues…",
    noneMatch: "No open issues match “{query}”.",
    none: "This repository has no open issues on GitHub.",
    others: "If the issues live somewhere else, connect it.",
    noneAssigned: "No open issues assigned to you.",
    start: "Start",
  },
  ko: {
    connect: "GitHub, Linear, Jira를 연결하면 이슈에서 기능을 시작할 수 있어요.",
    tracker: "이슈 트래커",
    searchOpen: "열린 이슈 검색",
    searchYours: "내 열린 이슈 검색",
    search: "이슈 검색",
    loading: "이슈를 불러오는 중…",
    noneMatch: "“{query}”와(과) 맞는 열린 이슈가 없어요.",
    none: "이 저장소의 GitHub에 열린 이슈가 없어요.",
    others: "이슈를 다른 곳에서 관리한다면 연결해 주세요.",
    noneAssigned: "나에게 배정된 열린 이슈가 없어요.",
    start: "시작",
  },
};

export function IssuePicker({ repo, from, repos }: { repo: RepoInfo; from: string; repos: RepoPick[] }) {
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
  const source = picked ?? defaultTracker(connected);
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
      call("feature.from_issue", { repo: repo.path, issue, ...startParams(from), ...(repos.length ? { repos } : {}) }),
    onSuccess: (f) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: f.id });
    },
  });

  if (trackers.isSuccess && connected.length === 0) {
    return (
      <div className={styles.issueEmpty}>
        <p>{t("connect")}</p>
        <div className={styles.trackers}>
          <TrackerRows repo={repo.path} />
        </div>
      </div>
    );
  }
  return (
    <div className={styles.issues}>
      <div className={styles.issueBar}>
        {connected.length > 1 && (
          <Segmented mode="radio" label={t("tracker")} value={source ?? ""} onChange={(v) => setPicked(v as IssueSource)} options={connected.map((c) => ({ value: c.source, label: LABEL[c.source] }))} />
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
                  <Truncate className={styles.issueTitle}>{i.title}</Truncate>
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
      {issues.isSuccess && issues.data.length === 0 && !submitted && source === "github" && connected.length === 1 && (
        <div className={styles.issueEmpty}>
          <p>{t("others")}</p>
          <div className={styles.trackers}>
            <TrackerRows repo={repo.path} />
          </div>
        </div>
      )}
    </div>
  );
}
