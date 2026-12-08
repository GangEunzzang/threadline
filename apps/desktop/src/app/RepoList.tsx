import { useQuery } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { needOf } from "../entities/feature";
import { keys } from "../shared/queryKeys";
import { useRoute } from "../shared/route";
import styles from "./Shell.module.css";

function RepoRow({ repo, active, connected }: { repo: RepoInfo; active: boolean; connected: boolean }) {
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
          <span className={styles.repoBranch}>{working ? "Agent working…" : repo.branch}</span>
        </span>
        {waiting > 0 && (
          <span className={styles.count} aria-label={`${waiting} waiting on you`}>
            {waiting}
          </span>
        )}
      </button>
      <button className={styles.repoRemove} onClick={() => removeRepo(repo.path)} aria-label={`Remove ${repo.name} from the sidebar`} title="Remove from the sidebar (nothing is deleted)">
        <Icon name="x" size={11} />
      </button>
    </li>
  );
}

export function RepoList({ connected }: { connected: boolean }) {
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  return (
    <section className={styles.repos} aria-label="Repositories">
      <div className={styles.reposHead}>
        <span className={styles.reposTitle}>Repositories</span>
        <button className={styles.reposAdd} onClick={() => setRepo(null)} aria-label="Add a repository" title="Add a repository">
          <Icon name="plus" size={13} />
        </button>
      </div>
      <ul className={styles.repoList}>
        {repos.map((r) => (
          <RepoRow key={r.path} repo={r} active={r.path === current?.path} connected={connected} />
        ))}
      </ul>
    </section>
  );
}
