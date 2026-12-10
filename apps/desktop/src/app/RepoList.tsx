import { useQuery } from "@tanstack/react-query";
import { call, type HostView, type RepoInfo } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { Fragment } from "react";
import { needOf } from "../entities/feature";
import { useT, type Dict } from "../shared/i18n";
import { groupRepos, hostOf, hostTone, useHosts, useProjects } from "../shared/projects";
import { keys } from "../shared/queryKeys";
import { useRoute } from "../shared/route";
import { PinnedList } from "./PinnedList";
import styles from "./Shell.module.css";

const text: Dict<"working" | "waiting" | "remove" | "removeTitle" | "repos" | "add" | "reposCount" | "reposOne" | "hostState" | "connected" | "connecting" | "installing" | "reconnecting" | "offline" | "failed"> = {
  en: {
    reposCount: "{n} repos",
    reposOne: "{n} repo",
    hostState: "{host}: {state}",
    connected: "connected",
    connecting: "connecting",
    installing: "installing helper",
    reconnecting: "reconnecting",
    offline: "disconnected",
    failed: "can't connect",
    working: "Agent working…",
    waiting: "{n} waiting on you",
    remove: "Remove {name} from the sidebar",
    removeTitle: "Remove from the sidebar (nothing is deleted)",
    repos: "Repositories",
    add: "Add a repository",
  },
  ko: {
    reposCount: "저장소 {n}개",
    reposOne: "저장소 {n}개",
    hostState: "{host}: {state}",
    connected: "연결됨",
    connecting: "연결 중",
    installing: "도우미 설치 중",
    reconnecting: "다시 연결 중",
    offline: "연결 끊김",
    failed: "연결 실패",
    working: "에이전트 작업 중…",
    waiting: "{n}개가 나를 기다려요",
    remove: "사이드바에서 {name} 빼기",
    removeTitle: "사이드바에서 빼기 (아무것도 지우지 않아요)",
    repos: "저장소",
    add: "저장소 추가",
  },
};

function HostDot({ host }: { host: HostView }) {
  const t = useT(text);
  const label = t("hostState", { host: host.alias, state: t(host.state) }) + (host.state === "connected" && host.latency_ms != null ? ` · ${host.latency_ms} ms` : "");
  return <span className={`${styles.hostDot} ${styles[`host_${hostTone(host.state)}`] ?? ""}`} role="img" aria-label={label} title={label} />;
}

function RepoRow({ repo, active, connected, host }: { repo: RepoInfo; active: boolean; connected: boolean; host: HostView | null }) {
  const t = useT(text);
  const setRepo = useRoute((s) => s.setRepo);
  const removeRepo = useRoute((s) => s.removeRepo);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }), enabled: connected, refetchInterval: active ? false : 30_000 });
  const waiting = (features.data ?? []).filter((f) => needOf(f) !== null).length;
  const working = (features.data ?? []).some((f) => f.last_run?.running);
  return (
    <li className={styles.repoItem}>
      <button className={active ? styles.repoRowOn : styles.repoRow} onClick={() => !active && setRepo(repo)} aria-current={active ? "true" : undefined} title={repo.path}>
        <span className={styles.repoText}>
          <span className={styles.repoName}>{repo.name}</span>
          <span className={styles.repoBranch}>
            {host && <HostDot host={host} />}
            {host ? `${host.alias} · ` : ""}
            {working ? t("working") : repo.branch}
          </span>
        </span>
        {waiting > 0 && (
          <span className={styles.count} aria-label={t("waiting", { n: waiting })}>
            {waiting}
          </span>
        )}
      </button>
      <button className={styles.repoRemove} onClick={() => removeRepo(repo.path)} aria-label={t("remove", { name: repo.name })} title={t("removeTitle")}>
        <Icon name="x" size={11} />
      </button>
    </li>
  );
}

export function RepoList({ connected }: { connected: boolean }) {
  const t = useT(text);
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  const projects = useProjects(connected);
  const hosts = useHosts(connected && repos.some((r) => r.path.startsWith("ssh://")));
  const groups = groupRepos(repos, projects.data ?? []);
  return (
    <section className={styles.repos} aria-label={t("repos")}>
      <div className={styles.reposHead}>
        <span className={styles.reposTitle}>{t("repos")}</span>
        <button className={styles.reposAdd} onClick={() => setRepo(null)} aria-label={t("add")} title={t("add")}>
          <Icon name="plus" size={13} />
        </button>
      </div>
      <ul className={styles.repoList}>
        {groups.map((g, i) => (
          <Fragment key={g.project?.id ?? `loose-${i}`}>
            {g.project && (
              <li className={styles.projectHead} title={g.project.name}>
                <span className={styles.projectName}>{g.project.name}</span>
                <span className={styles.projectCount}>{t.plural(g.project.repos.length, "reposOne", "reposCount")}</span>
              </li>
            )}
            {g.repos.map((r) => (
              <Fragment key={r.path}>
                <RepoRow repo={r} active={r.path === current?.path} connected={connected} host={hostOf(hosts.data?.hosts, r.path)} />
                {r.path === current?.path && <PinnedList repo={r.path} connected={connected} />}
              </Fragment>
            ))}
          </Fragment>
        ))}
      </ul>
    </section>
  );
}
