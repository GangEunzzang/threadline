import { useQuery } from "@tanstack/react-query";
import { call, type HostView, type RepoInfo } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { Fragment } from "react";
import { needOf } from "../entities/feature";
import { useT, type Dict } from "../shared/i18n";
import { useProjectDialog } from "../shared/projectDialog";
import { groupRepos, hostOf, hostTone, useHosts, useProjects } from "../shared/projects";
import { keys } from "../shared/queryKeys";
import { headOf, useRepoHealth } from "../shared/repoHealth";
import { GLOBAL_VIEWS, useRoute } from "../shared/route";
import { PinnedList } from "./PinnedList";
import styles from "./Shell.module.css";

const text: Dict<"working" | "waiting" | "remove" | "removeTitle" | "repos" | "add" | "reposCount" | "reposOne" | "hostState" | "connected" | "connecting" | "installing" | "reconnecting" | "offline" | "failed" | "missing" | "not_repo" | "no_commits" | "newIn" | "group" | "edit"> = {
  en: {
    missing: "Folder not found",
    not_repo: "Not a git repository",
    no_commits: "No commits yet",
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
    newIn: "New feature in {name}",
    group: "Group into a project…",
    edit: "Edit {name}",
  },
  ko: {
    missing: "폴더 없음",
    not_repo: "git 저장소 아님",
    no_commits: "커밋 없음",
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
    newIn: "{name}에 새 기능",
    group: "프로젝트로 묶기…",
    edit: "{name} 편집",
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
  const elsewhere = useRoute((s) => GLOBAL_VIEWS.has(s.view.name));
  const go = useRoute((s) => s.go);
  const removeRepo = useRoute((s) => s.removeRepo);
  const { health, readable: ready } = useRepoHealth(repo.path, connected);
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }), enabled: ready, refetchInterval: active ? false : 30_000 });
  const waiting = ready ? (features.data ?? []).filter((f) => needOf(f) !== null).length : 0;
  const working = ready && (features.data ?? []).some((f) => f.last_run?.running);
  const gone = health && health.state !== "ready" ? health.state : null;
  const sub = gone ? t(gone) : working ? t("working") : headOf(repo, health);
  return (
    <li className={styles.repoItem}>
      <button className={`${active ? (elsewhere ? styles.repoRowCurrent : styles.repoRowOn) : styles.repoRow} ${gone ? styles.repoGone : ""}`} onClick={() => (!active ? setRepo(repo) : elsewhere && go({ name: "features" }))} aria-current={active && !elsewhere ? "true" : undefined} title={gone ? `${repo.path} · ${t(gone)}` : repo.path}>
        <span className={styles.repoText}>
          <span className={styles.repoName}>
            <span className={styles.repoNameText}>{repo.name}</span>
            {gone && <Icon name={gone === "missing" ? "folderGone" : "alert"} size={12} />}
          </span>
          {(sub || host) && (
            <span className={gone ? styles.repoBranchGone : styles.repoBranch}>
              {host && <HostDot host={host} />}
              {host ? `${host.alias}${sub ? " · " : ""}` : ""}
              {sub}
            </span>
          )}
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
  const go = useRoute((s) => s.go);
  const showProject = useProjectDialog((s) => s.show);
  const startIn = (members: RepoInfo[]) => {
    const home = members.find((r) => r.path === current?.path) ?? members[0];
    if (!home) return;
    if (home.path !== current?.path) setRepo(home);
    go({ name: "new" });
  };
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
                <button className={styles.projectEdit} onClick={() => showProject({ project: g.project?.id })} aria-label={t("edit", { name: g.project.name })} title={t("edit", { name: g.project.name })}>
                  <Icon name="edit" size={12} />
                </button>
                <button className={styles.projectNew} onClick={() => startIn(g.repos)} aria-label={t("newIn", { name: g.project.name })} title={t("newIn", { name: g.project.name })}>
                  <Icon name="plus" size={12} />
                </button>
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
      {repos.length > 0 && (
        <button className={styles.repoGroup} onClick={() => showProject({ from: current?.path })} disabled={!connected}>
          <Icon name="group" size={13} />
          {t("group")}
        </button>
      )}
    </section>
  );
}
