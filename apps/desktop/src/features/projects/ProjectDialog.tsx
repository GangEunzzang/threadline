import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type Project, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { homeRelative } from "../../shared/pathText";
import { useProjectDialog } from "../../shared/projectDialog";
import { remoteOf, repoLabel, useProjects } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { useRepoHealths } from "../../shared/repoHealth";
import { useRoute } from "../../shared/route";
import { Dialog, Truncate } from "../../shared/ui";
import { candidates, narrow } from "./candidates";
import styles from "./ProjectDialog.module.css";

const text: Dict<"create" | "edit" | "help" | "name" | "repos" | "find" | "none" | "folder" | "chooseFolder" | "elsewhere" | "looking" | "group" | "grouping" | "save" | "saving" | "cancel" | "ungroup" | "ungroupHelp" | "needTwo" | "picked"> = {
  en: {
    create: "Group repositories into a project",
    edit: "Edit project",
    help: "Pick the repositories you build together, such as an API, its web app and its mobile app. A new feature then starts with all of them on.",
    name: "Project name",
    repos: "Repositories in this project",
    find: "Find a repository",
    none: "No repository matches.",
    folder: "Choose a folder…",
    chooseFolder: "Choose repositories",
    elsewhere: "Moves here from {name}",
    looking: "Looking for repositories nearby…",
    group: "Group as a project",
    grouping: "Grouping…",
    save: "Save",
    saving: "Saving…",
    cancel: "Cancel",
    ungroup: "Ungroup",
    ungroupHelp: "Removes the group only. Repositories and features stay.",
    needTwo: "Pick at least two",
    picked: "{n} picked",
  },
  ko: {
    create: "저장소를 프로젝트로 묶기",
    edit: "프로젝트 편집",
    help: "백엔드, 웹, 모바일처럼 함께 만드는 저장소를 골라 주세요. 새 기능을 만들 때 모두 켜진 채로 시작해요.",
    name: "프로젝트 이름",
    repos: "이 프로젝트의 저장소",
    find: "저장소 찾기",
    none: "맞는 저장소가 없어요.",
    folder: "폴더 선택…",
    chooseFolder: "저장소 선택",
    elsewhere: "{name}에서 옮겨 와요",
    looking: "가까운 폴더에서 저장소를 찾는 중…",
    group: "프로젝트로 묶기",
    grouping: "묶는 중…",
    save: "저장",
    saving: "저장 중…",
    cancel: "취소",
    ungroup: "묶음 풀기",
    ungroupHelp: "묶음만 풀어요. 저장소와 기능은 그대로예요.",
    needTwo: "두 개 이상 골라 주세요",
    picked: "{n}개 선택",
  },
};

function Form({ project, projects, from, onClose }: { project: Project | null; projects: Project[]; from: RepoInfo; onClose: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const opened = useRoute((s) => s.repos);
  const addRepos = useRoute((s) => s.addRepos);
  const nearby = useQuery({ queryKey: keys.nearby(from.path), queryFn: () => call("repo.nearby", { path: from.path }), enabled: !remoteOf(from.path), staleTime: 0 });
  const recent = useQuery({ queryKey: keys.recent, queryFn: () => call("repo.recent") });
  const health = useRepoHealths(opened, true);
  const [chosen, setChosen] = useState<RepoInfo[]>([]);
  const [name, setName] = useState(project?.name ?? from.name);
  const [picked, setPicked] = useState<string[]>(project?.repos ?? [from.path]);
  const [query, setQuery] = useState("");

  const gone = new Set([...health].flatMap(([path, h]) => (h && h.state !== "ready" ? [path] : [])));
  const all = candidates({ from: from.path, project, projects, opened, found: [...chosen, ...(recent.data ?? []), ...(nearby.data ?? [])], gone });
  const shown = narrow(all, query, picked);
  const toggle = (path: string) => setPicked((p) => (p.includes(path) ? p.filter((x) => x !== path) : [...p, path]));

  const choose = useMutation({
    mutationFn: async () => {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const paths = await open({ directory: true, multiple: true, title: t("chooseFolder") });
      const infos: RepoInfo[] = [];
      for (const path of paths ?? []) infos.push(await openNamed(path, repoLabel(path)));
      return infos;
    },
    onSuccess: (infos) => {
      setChosen((c) => [...infos, ...c]);
      setPicked((p) => [...new Set([...p, ...infos.map((r) => r.path)])]);
    },
  });
  const save = useMutation({
    mutationFn: async () => {
      const infos: RepoInfo[] = [];
      for (const path of picked) if (!opened.some((r) => r.path === path)) infos.push(await openNamed(path, repoLabel(path)));
      if (!project) await call("projects.create", { name, repos: picked });
      else {
        if (name.trim() !== project.name) await call("projects.rename", { project: project.id, name });
        for (const other of picked.filter((p) => !project.repos.includes(p))) await call("projects.add_repo", { project: project.id, other });
        for (const other of project.repos.filter((p) => !picked.includes(p))) await call("projects.remove_repo", { project: project.id, other });
      }
      return infos;
    },
    onSuccess: (infos) => {
      addRepos(infos);
      onClose();
    },
    onSettled: () => client.invalidateQueries({ queryKey: keys.projects }),
  });
  const ungroup = useMutation({
    mutationFn: () => call("projects.delete", { project: project?.id ?? "" }),
    onSuccess: onClose,
    onSettled: () => client.invalidateQueries({ queryKey: keys.projects }),
  });
  const busy = save.isPending || ungroup.isPending || choose.isPending;
  const error = save.error ?? ungroup.error ?? choose.error;
  const few = picked.length < 2;

  return (
    <Dialog
      title={t(project ? "edit" : "create")}
      onClose={onClose}
      note={
        project ? (
          <span title={t("ungroupHelp")}>
            <Button kind="ghost" disabled={busy} onClick={() => ungroup.mutate()}>
              {t("ungroup")}
            </Button>
          </span>
        ) : few ? (
          t("needTwo")
        ) : (
          t("picked", { n: picked.length })
        )
      }
      footer={
        <>
          <Button kind="ghost" onClick={onClose}>
            {t("cancel")}
          </Button>
          <Button kind="primary" disabled={few || !name.trim() || busy} onClick={() => save.mutate()}>
            {project ? t(save.isPending ? "saving" : "save") : t(save.isPending ? "grouping" : "group")}
          </Button>
        </>
      }
    >
      <div className={styles.form}>
        {!project && <p className={styles.help}>{t("help")}</p>}
        <label className={styles.field}>
          {t("name")}
          <input className={styles.input} value={name} spellCheck={false} onChange={(e) => setName(e.target.value)} />
        </label>
        <div className={styles.bar}>
          <input className={styles.input} type="search" value={query} placeholder={t("find")} aria-label={t("find")} spellCheck={false} onChange={(e) => setQuery(e.target.value)} />
          <Button disabled={busy} onClick={() => choose.mutate()}>
            <Icon name="folder" size={13} />
            {t("folder")}
          </Button>
        </div>
        <ul className={styles.rows} aria-label={t("repos")}>
          {shown.map((r) => (
            <li key={r.path}>
              <label className={styles.row}>
                <input type="checkbox" checked={picked.includes(r.path)} disabled={busy} aria-label={r.name} onChange={() => toggle(r.path)} />
                <span className={styles.text}>
                  <Truncate className={styles.name}>{r.name}</Truncate>
                  <Truncate className={styles.path}>{r.elsewhere ? t("elsewhere", { name: r.elsewhere }) : homeRelative(r.path)}</Truncate>
                </span>
              </label>
            </li>
          ))}
          {shown.length === 0 && <li className={styles.empty}>{t("none")}</li>}
          {nearby.isLoading && <li className={styles.empty}>{t("looking")}</li>}
        </ul>
        {error && (
          <Notice
            onDismiss={() => {
              save.reset();
              ungroup.reset();
              choose.reset();
            }}
          >
            {error.message}
          </Notice>
        )}
      </div>
    </Dialog>
  );
}

/** Opens one of several repositories; which one failed is not in the service's own message. */
async function openNamed(path: string, name: string) {
  try {
    return await call("repo.open", { path });
  } catch (e) {
    throw new Error(`${name}: ${e instanceof Error ? e.message : String(e)}`, { cause: e });
  }
}

/** Groups repositories into a project, or changes one: found on disk next to the current one, so they needn't be opened first. */
export function ProjectDialog() {
  const open = useProjectDialog((s) => s.open);
  const close = useProjectDialog((s) => s.close);
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const projects = useProjects(!!open);
  if (!open || !projects.data) return null;
  const project = projects.data.find((p) => p.id === open.project) ?? null;
  const from = repos.find((r) => (project ? project.repos.includes(r.path) : r.path === open.from)) ?? current;
  if (!from) return null;
  return <Form project={project} projects={projects.data} from={from} onClose={close} />;
}
