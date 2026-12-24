import type { RepoInfo } from "@threadline/api-client";
import { Badge, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { useProjectDialog } from "../../shared/projectDialog";
import { repoLabel } from "../../shared/projects";
import { useRoute } from "../../shared/route";
import { Truncate } from "../../shared/ui";
import { BranchFrom } from "./BranchFrom";
import styles from "./RepoPicker.module.css";
import type { RepoChoice } from "./repoChoice";

const text: Dict<"title" | "count" | "help" | "home" | "include" | "offer"> = {
  en: {
    title: "Repositories",
    count: "{n} of {total}",
    help: "The agent works in every one that’s on. Each gets its own branch and pull request.",
    home: "Home",
    include: "Include {name}",
    offer: "Work with other repositories too…",
  },
  ko: {
    title: "저장소",
    count: "{total}개 중 {n}개",
    help: "켜 둔 저장소 모두에서 에이전트가 작업해요. 저장소마다 브랜치와 PR이 따로 생겨요.",
    home: "기준",
    include: "{name} 포함",
    offer: "다른 저장소와 함께 작업…",
  },
};

/** Shown while the repository is in no project, or alone in one. */
function GroupOffer({ repo, choice }: { repo: RepoInfo; choice: RepoChoice }) {
  const t = useT(text);
  const show = useProjectDialog((s) => s.show);
  if (!choice.projects) return null;
  return (
    <button type="button" className={styles.offer} onClick={() => show(choice.project ? { project: choice.project.id } : { from: repo.path })}>
      <Icon name="plus" size={12} />
      {t("offer")}
    </button>
  );
}

export function RepoPicker({ repo, choice, from, onFrom, disabled, inset = false }: { repo: RepoInfo; choice: RepoChoice; from: string; onFrom: (v: string) => void; disabled: boolean; /** Part of the composer's box rather than a card of its own. */ inset?: boolean }) {
  const t = useT(text);
  const opened = useRoute((s) => s.repos);
  if (choice.members.length === 0) return <GroupOffer repo={repo} choice={choice} />;
  const nameOf = (path: string) => opened.find((r) => r.path === path)?.name ?? repoLabel(path);
  return (
    <section className={inset ? styles.inset : styles.card} aria-label={t("title")}>
      <div className={styles.head}>
        <Icon name="folder" size={14} color="var(--tl-muted)" />
        <span className={styles.title}>{t("title")}</span>
        <Truncate className={styles.project}>{choice.project?.name}</Truncate>
        <span className={styles.count}>{t("count", { n: choice.picks.length + 1, total: choice.members.length + 1 })}</span>
      </div>
      <ul className={styles.rows}>
        <li className={styles.row}>
          <label className={styles.name}>
            <input type="checkbox" checked disabled aria-label={t("include", { name: repo.name })} />
            <Truncate>{repo.name}</Truncate>
            <Badge tone="neutral">{t("home")}</Badge>
          </label>
          <BranchFrom repo={repo.path} name={repo.name} value={from} onChange={onFrom} disabled={disabled} />
        </li>
        {choice.members.map((path) => {
          const on = !choice.off.includes(path);
          return (
            <li key={path} className={styles.row} data-off={!on || undefined}>
              <label className={styles.name}>
                <input type="checkbox" checked={on} disabled={disabled} aria-label={t("include", { name: nameOf(path) })} onChange={() => choice.toggle(path)} />
                <Truncate>{nameOf(path)}</Truncate>
              </label>
              <BranchFrom repo={path} name={nameOf(path)} value={choice.from[path] ?? ""} onChange={(v) => choice.start(path, v)} disabled={disabled || !on} stack={false} />
            </li>
          );
        })}
      </ul>
      <p className={styles.help}>{t("help")}</p>
    </section>
  );
}
