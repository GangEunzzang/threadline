import { useQuery } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { Fragment } from "react";
import { needOf } from "../entities/feature";
import { useT, type Dict } from "../shared/i18n";
import { keys } from "../shared/queryKeys";
import { useRoute } from "../shared/route";
import { PinnedList } from "./PinnedList";
import styles from "./Shell.module.css";

const text: Dict<"working" | "waiting" | "remove" | "removeTitle" | "repos" | "add"> = {
  en: {
    working: "Agent working…",
    waiting: "{n} waiting on you",
    remove: "Remove {name} from the sidebar",
    removeTitle: "Remove from the sidebar (nothing is deleted)",
    repos: "Repositories",
    add: "Add a repository",
  },
  ko: {
    working: "에이전트 작업 중…",
    waiting: "{n}개가 나를 기다려요",
    remove: "사이드바에서 {name} 빼기",
    removeTitle: "사이드바에서 빼기 (아무것도 지우지 않아요)",
    repos: "저장소",
    add: "저장소 추가",
  },
};

function RepoRow({ repo, active, connected }: { repo: RepoInfo; active: boolean; connected: boolean }) {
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
          <span className={styles.repoBranch}>{working ? t("working") : repo.branch}</span>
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
  return (
    <section className={styles.repos} aria-label={t("repos")}>
      <div className={styles.reposHead}>
        <span className={styles.reposTitle}>{t("repos")}</span>
        <button className={styles.reposAdd} onClick={() => setRepo(null)} aria-label={t("add")} title={t("add")}>
          <Icon name="plus" size={13} />
        </button>
      </div>
      <ul className={styles.repoList}>
        {repos.map((r) => (
          <Fragment key={r.path}>
            <RepoRow repo={r} active={r.path === current?.path} connected={connected} />
            {r.path === current?.path && <PinnedList repo={r.path} connected={connected} />}
          </Fragment>
        ))}
      </ul>
    </section>
  );
}
