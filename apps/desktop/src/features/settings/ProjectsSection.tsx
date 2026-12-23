import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type Project, type RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { remoteOf, repoLabel, useProjects } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  | "title" | "help" | "create" | "name" | "namePlaceholder" | "save" | "cancel" | "none" | "repos" | "reposOne" | "thisMac" | "ssh"
  | "addRepo" | "pick" | "remove" | "removeRepo" | "rename" | "delete" | "deleteTitle" | "noOthers" | "inProject"
> = {
  en: {
    title: "Projects",
    help: "Group repositories you build together, like a web app and its API. A feature can then span them: one folder per repository, one chat.",
    create: "New project",
    name: "Name",
    namePlaceholder: "Shop",
    save: "Save",
    cancel: "Cancel",
    none: "No projects yet.",
    repos: "{n} repos",
    reposOne: "{n} repo",
    thisMac: "This Mac",
    ssh: "{host} · SSH",
    addRepo: "Add a repo to {name}…",
    pick: "Pick a repository",
    remove: "Remove",
    removeRepo: "Remove {repo} from {name}",
    rename: "Rename",
    delete: "Delete project",
    deleteTitle: "Deletes the group only; repositories and features stay.",
    noOthers: "Open more repositories to add them here.",
    inProject: "in {name}",
  },
  ko: {
    title: "프로젝트",
    help: "웹 앱과 API처럼 함께 만드는 저장소를 묶어요. 기능 하나가 여러 저장소에 걸칠 수 있어요. 저장소마다 폴더 하나, 대화는 하나.",
    create: "새 프로젝트",
    name: "이름",
    namePlaceholder: "Shop",
    save: "저장",
    cancel: "취소",
    none: "아직 프로젝트가 없어요.",
    repos: "저장소 {n}개",
    reposOne: "저장소 {n}개",
    thisMac: "이 Mac",
    ssh: "{host} · SSH",
    addRepo: "{name}에 저장소 추가…",
    pick: "저장소 선택",
    remove: "빼기",
    removeRepo: "{name}에서 {repo} 빼기",
    rename: "이름 바꾸기",
    delete: "프로젝트 삭제",
    deleteTitle: "묶음만 지워요. 저장소와 기능은 그대로예요.",
    noOthers: "다른 저장소를 열면 여기에 추가할 수 있어요.",
    inProject: "{name}에 있음",
  },
};

function where(repo: string, t: (key: "ssh" | "thisMac", vars?: Record<string, string>) => string) {
  const remote = remoteOf(repo);
  if (remote) return `${remote.path} · ${t("ssh", { host: remote.host })}`;
  return `${repo} · ${t("thisMac")}`;
}

function ProjectCard({ project, known, projects }: { project: Project; known: RepoInfo[]; projects: Project[] }) {
  const t = useT(text);
  const client = useQueryClient();
  const [renaming, setRenaming] = useState(false);
  const [name, setName] = useState(project.name);
  const done = () => void client.invalidateQueries({ queryKey: keys.projects });
  const change = useMutation({
    mutationFn: (op: { kind: "add" | "remove"; repo: string } | { kind: "rename"; name: string } | { kind: "delete" }) => {
      switch (op.kind) {
        case "add":
          return call("projects.add_repo", { project: project.id, other: op.repo });
        case "remove":
          return call("projects.remove_repo", { project: project.id, other: op.repo });
        case "rename":
          return call("projects.rename", { project: project.id, name: op.name });
        case "delete":
          return call("projects.delete", { project: project.id });
      }
    },
    onSuccess: () => {
      setRenaming(false);
      done();
    },
  });
  const others = known.filter((r) => !project.repos.includes(r.path));
  const nameOf = (repo: string) => known.find((r) => r.path === repo)?.name ?? repoLabel(repo);
  const elsewhere = (repo: string) => projects.find((p) => p.id !== project.id && p.repos.includes(repo))?.name;
  return (
    <div className={styles.block}>
      <div className={styles.row}>
        {renaming ? (
          <input
            className={`${styles.input} ${styles.grow}`}
            value={name}
            aria-label={t("name")}
            autoFocus
            onChange={(e) => setName(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.nativeEvent.isComposing) change.mutate({ kind: "rename", name });
              if (e.key === "Escape") setRenaming(false);
            }}
          />
        ) : (
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{project.name}</span>
            <span className={styles.rowMeta}>
              {t.plural(project.repos.length, "reposOne", "repos")}
              {project.repos.length > 0 && ` · ${project.repos.map(nameOf).join(", ")}`}
            </span>
          </span>
        )}
        {renaming ? (
          <>
            <Button kind="ghost" onClick={() => setRenaming(false)}>
              {t("cancel")}
            </Button>
            <Button kind="primary" disabled={!name.trim() || change.isPending} onClick={() => change.mutate({ kind: "rename", name })}>
              {t("save")}
            </Button>
          </>
        ) : (
          <>
            <Button kind="ghost" onClick={() => setRenaming(true)}>
              {t("rename")}
            </Button>
            <span title={t("deleteTitle")}>
              <Button kind="ghost" disabled={change.isPending} onClick={() => change.mutate({ kind: "delete" })}>
                {t("delete")}
              </Button>
            </span>
          </>
        )}
      </div>
      {change.error && <Notice onDismiss={() => change.reset()}>{change.error.message}</Notice>}
      <ul className={styles.memberList}>
        {project.repos.map((repo) => (
          <li key={repo} className={styles.member}>
            <span className={styles.rowText}>
              <span className={styles.memberName}>{nameOf(repo)}</span>
              <span className={styles.rowMeta} title={repo}>
                {where(repo, t)}
              </span>
            </span>
            <Button kind="ghost" aria-label={t("removeRepo", { repo: nameOf(repo), name: project.name })} disabled={change.isPending} onClick={() => change.mutate({ kind: "remove", repo })}>
              {t("remove")}
            </Button>
          </li>
        ))}
      </ul>
      <div className={styles.memberAdd}>
        {others.length > 0 ? (
          <select
            className={styles.select}
            aria-label={t("addRepo", { name: project.name })}
            value=""
            disabled={change.isPending}
            onChange={(e) => e.target.value && change.mutate({ kind: "add", repo: e.target.value })}
          >
            <option value="">{t("addRepo", { name: project.name })}</option>
            {others.map((r) => {
              const other = elsewhere(r.path);
              return (
                <option key={r.path} value={r.path}>
                  {r.name}
                  {remoteOf(r.path) ? ` · ${remoteOf(r.path)?.host}` : ""}
                  {other ? ` (${t("inProject", { name: other })})` : ""}
                </option>
              );
            })}
          </select>
        ) : (
          <p className={styles.help}>{t("noOthers")}</p>
        )}
      </div>
    </div>
  );
}

export function ProjectsSection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const projects = useProjects();
  const opened = useRoute((s) => s.repos);
  const [creating, setCreating] = useState(false);
  const [name, setName] = useState("");
  const known = opened.some((r) => r.path === repo.path) ? opened : [...opened, repo];
  const create = useMutation({
    mutationFn: () => call("projects.create", { name, repos: [repo.path] }),
    onSuccess: () => {
      setCreating(false);
      setName("");
      void client.invalidateQueries({ queryKey: keys.projects });
    },
  });
  const list = projects.data ?? [];
  return (
    <section className={styles.section}>
      <div className={styles.sectionHead}>
        <SectionTitle>{t("title")}</SectionTitle>
        {!creating && <Button onClick={() => setCreating(true)}>{t("create")}</Button>}
      </div>
      <p className={styles.help}>{t("help")}</p>
      {projects.error && <Notice>{projects.error.message}</Notice>}
      <div className={styles.card}>
        {projects.isPending && <div className={styles.skeleton} aria-hidden />}
        {!projects.isPending && list.length === 0 && !creating && <p className={styles.none}>{t("none")}</p>}
        {list.map((p) => (
          <ProjectCard key={p.id} project={p} known={known} projects={list} />
        ))}
        {creating && (
          <div className={styles.form}>
            <label className={styles.field}>
              {t("name")}
              <input
                className={styles.input}
                value={name}
                placeholder={t("namePlaceholder")}
                autoFocus
                onChange={(e) => setName(e.target.value)}
                onKeyDown={(e) => e.key === "Enter" && !e.nativeEvent.isComposing && name.trim() && create.mutate()}
              />
            </label>
            {create.error && <Notice onDismiss={() => create.reset()}>{create.error.message}</Notice>}
            <div className={styles.formFoot}>
              <p className={styles.help}>{where(repo.path, t)}</p>
              <Button kind="ghost" onClick={() => setCreating(false)}>
                {t("cancel")}
              </Button>
              <Button kind="primary" disabled={!name.trim() || create.isPending} onClick={() => create.mutate()}>
                {t("create")}
              </Button>
            </div>
          </div>
        )}
      </div>
    </section>
  );
}
