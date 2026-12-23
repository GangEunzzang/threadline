import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type RepoState } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useT, type Dict } from "./i18n";
import { useRoute } from "./route";
import { ScreenHeader, screenStyles } from "./ScreenHeader";
import { Path } from "./ui";
import styles from "./RepoUnavailable.module.css";

const text: Dict<
  "missingTitle" | "missingBody" | "notRepoTitle" | "notRepoBody" | "noCommitsTitle" | "noCommitsBody" | "locate" | "locateTitle" | "remove" | "retry" | "kept"
> = {
  en: {
    missingTitle: "The folder for {name} is gone",
    missingBody: "It was moved or deleted.",
    notRepoTitle: "{name} isn’t a git repository anymore",
    notRepoBody: "The folder is still there, but git can’t find a repository in it.",
    noCommitsTitle: "{name} has no commits yet",
    noCommitsBody: "Make a first commit, then try again.",
    kept: "Its features and history are kept, and come back when you locate the folder.",
    locate: "Locate folder…",
    locateTitle: "Where is {name} now?",
    remove: "Remove from sidebar",
    retry: "Try again",
  },
  ko: {
    missingTitle: "{name} 폴더를 찾을 수 없어요",
    missingBody: "폴더가 옮겨졌거나 지워졌어요.",
    notRepoTitle: "{name} 폴더가 git 저장소가 아니에요",
    notRepoBody: "폴더는 있지만 그 안에서 git 저장소를 찾지 못했어요.",
    noCommitsTitle: "{name} 저장소에 아직 커밋이 없어요",
    noCommitsBody: "첫 커밋을 만든 뒤 다시 시도해 주세요.",
    kept: "기능과 기록은 남아 있고, 폴더를 다시 찾으면 그대로 돌아와요.",
    locate: "폴더 찾기…",
    locateTitle: "{name} 폴더는 지금 어디에 있나요?",
    remove: "사이드바에서 빼기",
    retry: "다시 시도",
  },
};

const copy = { missing: ["missingTitle", "missingBody"], not_repo: ["notRepoTitle", "notRepoBody"], no_commits: ["noCommitsTitle", "noCommitsBody"] } as const;

/** A sidebar repository that can't be read: what happened, then re-point it or let it go. The card on its own pages, one row in a list of repositories. */
export function RepoUnavailable({ repo, state, size = "page" }: { repo: RepoInfo; state: Exclude<RepoState, "ready">; size?: "page" | "inline" | "row" }) {
  const t = useT(text);
  const replaceRepo = useRoute((s) => s.replaceRepo);
  const removeRepo = useRoute((s) => s.removeRepo);
  const queries = useQueryClient();
  const [title, body] = copy[state];
  const locate = useMutation({
    mutationFn: async () => {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const path = await open({ directory: true, title: t("locateTitle", { name: repo.name }) });
      return typeof path === "string" ? call("repo.relocate", { from: repo.path, to: path }) : null;
    },
    onSuccess: (info) => {
      if (!info) return;
      replaceRepo(repo.path, info);
      void queries.invalidateQueries();
    },
  });
  const retry = () => void queries.invalidateQueries({ queryKey: ["repo-health", repo.path] });
  if (size === "row") {
    const why = state === "no_commits" ? t(body) : `${t(body)} ${t("kept")}`;
    return (
      <div className={styles.row} role="alert">
        <span className={styles.rowIcon} data-tone={state === "no_commits" ? undefined : "bad"}>
          <Icon name={state === "missing" ? "folderGone" : "alert"} size={14} />
        </span>
        <h3 className={styles.rowTitle} title={why}>
          {t(title, { name: repo.name })}
        </h3>
        <span className={styles.rowPath}>
          <Path value={repo.path} />
        </span>
        {locate.error && (
          <span className={styles.rowError} title={locate.error.message}>
            {locate.error.message}
          </span>
        )}
        <span className={styles.rowActions}>
          {state === "no_commits" ? (
            <Button onClick={retry}>{t("retry")}</Button>
          ) : (
            <Button icon={<Icon name="folder" size={14} />} onClick={() => locate.mutate()} disabled={locate.isPending}>
              {t("locate")}
            </Button>
          )}
          <Button kind="ghost" onClick={() => removeRepo(repo.path)}>
            {t("remove")}
          </Button>
        </span>
      </div>
    );
  }
  return (
    <StateCard
      icon={state === "missing" ? "folderGone" : "alert"}
      tone={state === "no_commits" ? "neutral" : "bad"}
      title={t(title, { name: repo.name })}
      size={size}
      role="alert"
      actions={
        <>
          {state === "no_commits" ? (
            <Button kind={size === "page" ? "primary" : "secondary"} onClick={retry}>
              {t("retry")}
            </Button>
          ) : (
            <Button kind={size === "page" ? "primary" : "secondary"} icon={<Icon name="folder" size={14} />} onClick={() => locate.mutate()} disabled={locate.isPending}>
              {t("locate")}
            </Button>
          )}
          <Button kind="ghost" onClick={() => removeRepo(repo.path)}>
            {t("remove")}
          </Button>
        </>
      }
    >
      <p>
        {t(body)} {state !== "no_commits" && t("kept")}
      </p>
      <span className={styles.path}>
        <Path value={repo.path} />
      </span>
      {locate.error && (
        <span className={styles.error} role="alert">
          <Icon name="alert" size={12} />
          {locate.error.message}
        </span>
      )}
    </StateCard>
  );
}

export function RepoUnavailablePage({ repo, state }: { repo: RepoInfo; state: Exclude<RepoState, "ready"> }) {
  return (
    <>
      <ScreenHeader crumbs={[{ label: repo.name }]} />
      <div className={`${screenStyles.body} ${screenStyles.cardPage}`}>
        <RepoUnavailable repo={repo} state={state} />
      </div>
    </>
  );
}
