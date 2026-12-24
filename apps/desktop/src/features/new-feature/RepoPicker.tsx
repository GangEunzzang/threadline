import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { projectOf, repoLabel, sameMachine } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { Truncate } from "../../shared/ui";
import { BranchFrom } from "./BranchFrom";
import styles from "./RepoPicker.module.css";
import type { RepoChoice } from "./repoChoice";

const text: Dict<"title" | "count" | "help" | "home" | "include" | "offer" | "offerHelp" | "name" | "group" | "grouping" | "cancel" | "pick"> = {
  en: {
    title: "Repositories",
    count: "{n} of {total}",
    help: "The agent works in every one that’s on. Each gets its own branch and pull request.",
    home: "Home",
    include: "Include {name}",
    offer: "Work with other repositories too…",
    offerHelp: "Pick the ones you build together, such as an API and its web app. New features then start with all of them on.",
    name: "Project name",
    group: "Group as a project",
    grouping: "Grouping…",
    cancel: "Cancel",
    pick: "Repositories to group with {name}",
  },
  ko: {
    title: "저장소",
    count: "{total}개 중 {n}개",
    help: "켜 둔 저장소 모두에서 에이전트가 작업해요. 저장소마다 브랜치와 PR이 따로 생겨요.",
    home: "기준",
    include: "{name} 포함",
    offer: "다른 저장소와 함께 작업…",
    offerHelp: "백엔드와 웹처럼 함께 만드는 저장소를 골라 주세요. 다음부터 새 기능은 모두 켜진 채로 시작해요.",
    name: "프로젝트 이름",
    group: "프로젝트로 묶기",
    grouping: "묶는 중…",
    cancel: "취소",
    pick: "{name}와(과) 묶을 저장소",
  },
};

/** Groups open repositories into a project from here, so the picker has something to show. */
function GroupOffer({ repo, choice, inset }: { repo: RepoInfo; choice: RepoChoice; inset: boolean }) {
  const t = useT(text);
  const client = useQueryClient();
  const opened = useRoute((s) => s.repos);
  const [open, setOpen] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);
  const [name, setName] = useState(repo.name);
  const others = sameMachine(repo.path, opened.map((r) => r.path)).filter((p) => !projectOf(choice.projects, p));
  const group = useMutation({
    mutationFn: async () => {
      if (!choice.project) return void (await call("projects.create", { name, repos: [repo.path, ...picked] }));
      for (const other of picked) await call("projects.add_repo", { project: choice.project.id, other });
    },
    onSettled: () => client.invalidateQueries({ queryKey: keys.projects }),
  });
  if (!choice.projects || others.length === 0) return null;
  if (!open) {
    return (
      <button type="button" className={styles.offer} onClick={() => setOpen(true)}>
        <Icon name="plus" size={12} />
        {t("offer")}
      </button>
    );
  }
  return (
    <section className={inset ? styles.inset : styles.card} aria-label={t("offer")}>
      <p className={styles.help}>{t("offerHelp")}</p>
      <ul className={styles.rows} aria-label={t("pick", { name: repo.name })}>
        {others.map((path) => (
          <li key={path} className={styles.row}>
            <label className={styles.name}>
              <input type="checkbox" checked={picked.includes(path)} disabled={group.isPending} onChange={() => setPicked((p) => (p.includes(path) ? p.filter((x) => x !== path) : [...p, path]))} />
              <Truncate>{opened.find((r) => r.path === path)?.name ?? repoLabel(path)}</Truncate>
            </label>
          </li>
        ))}
      </ul>
      {group.error && <Notice onDismiss={() => group.reset()}>{group.error.message}</Notice>}
      <div className={styles.foot}>
        {!choice.project && <input className={styles.nameInput} value={name} aria-label={t("name")} onChange={(e) => setName(e.target.value)} />}
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => setOpen(false)}>
          {t("cancel")}
        </Button>
        <Button disabled={picked.length === 0 || (!choice.project && !name.trim()) || group.isPending} onClick={() => group.mutate()}>
          {group.isPending ? t("grouping") : t("group")}
        </Button>
      </div>
    </section>
  );
}

export function RepoPicker({ repo, choice, from, onFrom, disabled, inset = false }: { repo: RepoInfo; choice: RepoChoice; from: string; onFrom: (v: string) => void; disabled: boolean; /** Part of the composer's box rather than a card of its own. */ inset?: boolean }) {
  const t = useT(text);
  const opened = useRoute((s) => s.repos);
  if (choice.members.length === 0) return <GroupOffer repo={repo} choice={choice} inset={inset} />;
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
