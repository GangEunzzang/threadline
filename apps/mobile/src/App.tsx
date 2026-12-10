import { MutationCache, QueryCache, QueryClient, QueryClientProvider, useQuery, useQueryClient } from "@tanstack/react-query";
import type { RepoInfo } from "@threadline/api-client";
import { Icon, type IconName } from "@threadline/ui";
import { useEffect, useState } from "react";
import { call, me, streamEvents, token, Unpaired } from "./api";
import { Agents } from "./Agents";
import { FeatureScreen } from "./Feature";
import { Features } from "./Features";
import { useT, type Dict } from "./i18n";
import { Inbox } from "./Inbox";
import { Pair } from "./Pair";
import { href, takePairCode, useRoute, type Tab } from "./route";
import { Settings } from "./Settings";
import styles from "./ui.module.css";

const text: Dict<"features" | "inbox" | "agents" | "settings" | "offline" | "noRepos" | "noReposMeta" | "loading"> = {
  en: {
    features: "Features",
    inbox: "Inbox",
    agents: "Agents",
    settings: "Settings",
    offline: "Can’t reach your Mac. Retrying…",
    noRepos: "No repositories yet",
    noReposMeta: "Open a repository in Threadline on your Mac first.",
    loading: "Loading…",
  },
  ko: {
    features: "기능",
    inbox: "받은 일",
    agents: "에이전트",
    settings: "설정",
    offline: "Mac에 연결할 수 없음. 다시 시도 중…",
    noRepos: "저장소 없음",
    noReposMeta: "먼저 Mac의 Threadline에서 저장소 열기",
    loading: "불러오는 중…",
  },
};

const REPO = "threadline.repo";

export function App() {
  const [paired, setPaired] = useState(() => token() !== null);
  const [code, setCode] = useState(takePairCode);
  useEffect(() => {
    const onHash = () => {
      const next = takePairCode();
      if (next) setCode(next);
    };
    addEventListener("hashchange", onHash);
    return () => removeEventListener("hashchange", onHash);
  }, []);
  const [client] = useState(() => {
    const onError = (e: Error) => {
      if (e instanceof Unpaired) setPaired(false);
    };
    return new QueryClient({
      queryCache: new QueryCache({ onError }),
      mutationCache: new MutationCache({ onError }),
      defaultOptions: { queries: { retry: (n, e) => !(e instanceof Unpaired) && n < 2, staleTime: 5_000 } },
    });
  });
  return (
    <QueryClientProvider client={client}>
      {paired && !code ? (
        <Main onUnpaired={() => setPaired(false)} />
      ) : (
        <Pair
          key={code ?? "none"}
          initial={code}
          onPaired={() => {
            client.clear();
            setCode(null);
            setPaired(true);
            location.hash = "#/";
          }}
        />
      )}
    </QueryClientProvider>
  );
}

function useRepo(): { repos: RepoInfo[] | undefined; repo: RepoInfo | null; pick: (path: string) => void; loading: boolean } {
  const repos = useQuery({ queryKey: ["repos"], queryFn: () => call("repo.recent") });
  const [chosen, setChosen] = useState(() => {
    try {
      return localStorage.getItem(REPO);
    } catch {
      return null;
    }
  });
  const list = repos.data;
  const repo = list?.find((r) => r.path === chosen) ?? list?.[0] ?? null;
  const pick = (path: string) => {
    try {
      localStorage.setItem(REPO, path);
    } catch {
      // Storage can be off in private browsing; the choice then lasts this visit.
    }
    setChosen(path);
  };
  return { repos: list, repo, pick, loading: repos.isLoading };
}

function Main({ onUnpaired }: { onUnpaired: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const route = useRoute();
  const [online, setOnline] = useState(true);
  const { repos, repo, pick, loading } = useRepo();
  const mac = useQuery({ queryKey: ["me"], queryFn: me, staleTime: 60_000 });

  useEffect(
    () =>
      streamEvents(
        (e) => {
          if (e.kind !== "thread") return;
          void client.invalidateQueries({ queryKey: ["features", e.repo] });
          void client.invalidateQueries({ queryKey: ["feature", e.repo, e.event.feature_id] });
          void client.invalidateQueries({ queryKey: ["thread", e.repo, e.event.feature_id] });
          if (e.event.kind.type === "run_finished" || e.event.kind.type === "run_started") void client.invalidateQueries({ queryKey: ["runs", e.repo] });
          if (e.event.kind.type === "screen_run_finished") void client.invalidateQueries({ queryKey: ["screens", e.repo, e.event.feature_id] });
        },
        (up) => {
          setOnline(up);
          if (up) void client.invalidateQueries();
        },
        onUnpaired,
      ),
    [client, onUnpaired],
  );

  if (route.name === "feature") {
    return (
      <div className={styles.app}>
        {!online && <div className={styles.offline}>{t("offline")}</div>}
        <FeatureScreen repo={route.repo} id={route.id} view={route.view} />
      </div>
    );
  }

  const tabs: [Tab, IconName][] = [
    ["features", "features"],
    ["inbox", "inbox"],
    ["agents", "agents"],
    ["settings", "settings"],
  ];
  const needsRepo = route.tab !== "settings";
  return (
    <div className={styles.app}>
      {!online && <div className={styles.offline}>{t("offline")}</div>}
      <main className={styles.main}>
        {needsRepo && loading && <p className={styles.empty}>{t("loading")}</p>}
        {needsRepo && !loading && !repo && (
          <div className={styles.emptyBox}>
            <span className={styles.emptyTitle}>{t("noRepos")}</span>
            <span className={styles.emptyMeta}>{t("noReposMeta")}</span>
          </div>
        )}
        {repo && route.tab === "features" && <Features repo={repo} repos={repos ?? []} pick={pick} mac={mac.data?.mac ?? ""} />}
        {repo && route.tab === "inbox" && <Inbox repo={repo} />}
        {repo && route.tab === "agents" && <Agents repo={repo} />}
        {route.tab === "settings" && <Settings mac={mac.data} onUnpaired={onUnpaired} />}
      </main>
      <nav className={styles.tabs} aria-label={t("features")}>
        {tabs.map(([tab, icon]) => (
          <a key={tab} href={href({ name: "tab", tab })} className={route.tab === tab ? styles.tabOn : styles.tab} aria-current={route.tab === tab ? "page" : undefined}>
            <Icon name={icon} size={22} />
            {t(tab)}
          </a>
        ))}
      </nav>
    </div>
  );
}
