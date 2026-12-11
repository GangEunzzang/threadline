import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { call, type RepoInfo } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useTrySample } from "../../shared/useTrySample";
import styles from "./FirstRun.module.css";

const text: Dict<
  | "chooseParent" | "openDialog" | "back" | "addRepo" | "welcome" | "lead" | "opening" | "openLocal" | "openLocalText"
  | "clone" | "clonePlaceholder" | "cloning" | "cloneGo" | "cloneText" | "settingUp" | "trySample" | "sampleText"
  | "recent" | "machine" | "version" | "installed" | "notFound" | "missing" | "note" | "init" | "initing" | "initText"
> = {
  en: {
    chooseParent: "Choose where to put the repository",
    openDialog: "Open a git repository",
    back: "← Back to {name}",
    addRepo: "Add a repository",
    welcome: "Welcome to Threadline",
    lead: "Write a spec, let an agent build it on its own branch, check it, and ship it — with every step linked in one thread.",
    opening: "Opening…",
    openLocal: "Open a local repository",
    openLocalText: "Pick a git folder on this machine.",
    clone: "Clone from GitHub",
    clonePlaceholder: "owner/repo or https://github.com/owner/repo",
    cloning: "Cloning…",
    cloneGo: "Choose folder and clone",
    cloneText: "Copy a repository to this machine with git, then open it.",
    settingUp: "Setting up the sample…",
    trySample: "Try it with a sample project",
    sampleText: "A tiny todo app to try spec to ship, away from your own code.",
    recent: "Recent",
    machine: "This machine",
    version: "Version {v}",
    installed: "Installed",
    notFound: "Not found on your PATH",
    missing: "Not found on your PATH: {names}",
    init: "Make it a git repository",
    initing: "Setting it up…",
    initText: "Runs git init if needed and commits what’s in the folder as the first commit.",
    note: "Threadline runs the agents you already have, with your own sign-in. Your code and specs stay on this machine.",
  },
  ko: {
    chooseParent: "저장소를 둘 폴더를 골라요",
    openDialog: "git 저장소 열기",
    back: "← {name} 저장소로 돌아가기",
    addRepo: "저장소 추가",
    welcome: "Threadline에 오신 걸 환영해요",
    lead: "스펙을 쓰면 에이전트가 자기 브랜치에서 만들고, 점검하고, 출시해요. 모든 단계가 한 흐름으로 이어져요.",
    opening: "여는 중…",
    openLocal: "로컬 저장소 열기",
    openLocalText: "이 컴퓨터에 있는 git 폴더를 골라요.",
    clone: "GitHub에서 클론",
    clonePlaceholder: "owner/repo 또는 https://github.com/owner/repo",
    cloning: "클론하는 중…",
    cloneGo: "폴더 고르고 클론",
    cloneText: "git으로 저장소를 이 컴퓨터에 복사한 뒤 열어요.",
    settingUp: "샘플을 준비하는 중…",
    trySample: "샘플 프로젝트로 해 보기",
    sampleText: "작은 할 일 앱으로 스펙부터 출시까지 체험 · 내 코드는 그대로",
    recent: "최근",
    machine: "이 컴퓨터",
    version: "버전 {v}",
    installed: "설치됨",
    notFound: "PATH에서 찾지 못했어요",
    missing: "PATH에 없음: {names}",
    init: "git 저장소로 만들기",
    initing: "준비 중…",
    initText: "필요하면 git init 후 폴더 내용을 첫 커밋으로",
    note: "Threadline은 이미 설치한 에이전트를 내 로그인으로 실행해요. 코드와 스펙은 이 컴퓨터에만 있어요.",
  },
};

export function FirstRunScreen({ connected }: { connected: boolean }) {
  const t = useT(text);
  const setRepo = useRoute((s) => s.setRepo);
  const kept = useRoute((s) => s.repos);
  const client = useQueryClient();
  const sample = useTrySample();
  const recent = useQuery({ queryKey: keys.recent, queryFn: () => call("repo.recent"), enabled: connected, staleTime: 0, refetchOnMount: "always" });
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), enabled: connected, staleTime: 300_000 });

  const opened = (info: RepoInfo) => {
    void client.invalidateQueries({ queryKey: keys.recent });
    setRepo(info);
  };
  const [tried, setTried] = useState<string | null>(null);
  const openRepo = useMutation({
    mutationFn: (path: string) => {
      setTried(path);
      return call("repo.open", { path });
    },
    onSuccess: opened,
  });
  const initRepo = useMutation({ mutationFn: (path: string) => call("repo.init", { path }), onSuccess: opened });
  const fixable = !!tried && !!openRepo.error && /git|커밋|commit/i.test(openRepo.error.message);

  const [cloneUrl, setCloneUrl] = useState("");
  const [cloning, setCloning] = useState(false);
  const clone = useMutation({
    mutationFn: async (url: string) => {
      const parent = await open({ directory: true, title: t("chooseParent") });
      if (typeof parent !== "string") return null;
      return call("repo.clone", { url, parent });
    },
    onSuccess: (repo) => {
      if (!repo) return;
      void client.invalidateQueries({ queryKey: keys.recent });
      setRepo(repo);
    },
  });
  const pick = async () => {
    const path = await open({ directory: true, title: t("openDialog") });
    if (typeof path === "string") openRepo.mutate(path);
  };

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "o") {
        e.preventDefault();
        void pick();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  return (
    <div className={styles.screen}>
      <div className={styles.drag} data-tauri-drag-region />
      <div className={styles.panel}>
        <div className={styles.column}>
          <div className={styles.intro}>
            <span className={styles.logo}>
              <svg width="24" height="24" viewBox="0 0 16 16" aria-hidden="true">
                <path d="M1.5 11c2.5 0 2.5-6 5-6s2.5 6 5 6 2-4 3-4" stroke="currentColor" strokeWidth="1.6" fill="none" strokeLinecap="round" />
              </svg>
            </span>
            {kept.length > 0 && (
              <button className={styles.back} onClick={() => setRepo(kept[kept.length - 1]!)}>
                {t("back", { name: kept[kept.length - 1]!.name })}
              </button>
            )}
            <h1 className={styles.title}>{kept.length > 0 ? t("addRepo") : t("welcome")}</h1>
            <p className={styles.lead}>
              {t("lead")}
            </p>
          </div>

          <button className={styles.option} onClick={() => void pick()} disabled={!connected || openRepo.isPending}>
            <span className={styles.optionIcon}>
              <Icon name="folder" />
            </span>
            <span className={styles.optionBody}>
              <span className={styles.optionTitle}>{openRepo.isPending ? t("opening") : t("openLocal")}</span>
              <span className={styles.optionText}>{t("openLocalText")}</span>
            </span>
            <Kbd>⌘O</Kbd>
          </button>

          {cloning ? (
            <form
              className={styles.clone}
              onSubmit={(e) => {
                e.preventDefault();
                if (cloneUrl.trim()) clone.mutate(cloneUrl.trim());
              }}
            >
              <label className={styles.cloneLabel} htmlFor="clone-url">
                {t("clone")}
              </label>
              <span className={styles.cloneRow}>
                <input id="clone-url" className={styles.cloneInput} autoFocus value={cloneUrl} onChange={(e) => setCloneUrl(e.target.value)} placeholder={t("clonePlaceholder")} spellCheck={false} />
                <Button type="submit" kind="primary" disabled={!cloneUrl.trim() || clone.isPending}>
                  {clone.isPending ? t("cloning") : t("cloneGo")}
                </Button>
              </span>
              {clone.error && <Notice onDismiss={() => clone.reset()}>{clone.error.message}</Notice>}
            </form>
          ) : (
            <button className={`${styles.option} ${styles.optionQuiet}`} onClick={() => setCloning(true)} disabled={!connected}>
              <span className={styles.optionIcon}>
                <Icon name="branch" />
              </span>
              <span className={styles.optionBody}>
                <span className={styles.optionTitle}>{t("clone")}</span>
                <span className={styles.optionText}>{t("cloneText")}</span>
              </span>
            </button>
          )}

          <button className={`${styles.option} ${styles.optionQuiet}`} onClick={() => sample.mutate()} disabled={!connected || sample.isPending}>
            <span className={styles.optionIcon}>
              <Icon name="agents" />
            </span>
            <span className={styles.optionBody}>
              <span className={styles.optionTitle}>{sample.isPending ? t("settingUp") : t("trySample")}</span>
              <span className={styles.optionText}>{t("sampleText")}</span>
            </span>
          </button>

          {openRepo.error && <Notice onDismiss={() => openRepo.reset()}>{openRepo.error.message}</Notice>}
          {fixable && (
            <div className={styles.fix}>
              <span className={styles.fixText}>{t("initText")}</span>
              <Button kind="primary" disabled={initRepo.isPending} onClick={() => tried && initRepo.mutate(tried)}>
                {initRepo.isPending ? t("initing") : t("init")}
              </Button>
            </div>
          )}
          {initRepo.error && <Notice onDismiss={() => initRepo.reset()}>{initRepo.error.message}</Notice>}
          {sample.error && <Notice onDismiss={() => sample.reset()}>{sample.error.message}</Notice>}

          {(recent.data?.length ?? 0) > 0 && (
            <section className={styles.section}>
              <h2 className={styles.label}>{t("recent")}</h2>
              {recent.data?.map((r) => (
                <button key={r.path} className={styles.recent} onClick={() => openRepo.mutate(r.path)} disabled={openRepo.isPending}>
                  <Icon name="folder" color="var(--tl-sub)" />
                  <span className={styles.recentText}>
                    <span className={styles.recentName}>{r.name}</span>
                    <span className={styles.recentPath}>{r.path}</span>
                  </span>
                  <span className={styles.agentState}>{r.branch}</span>
                </button>
              ))}
            </section>
          )}

          <section className={styles.machine} aria-busy={!agents.data}>
            <h2 className={styles.label}>{t("machine")}</h2>
            {!agents.data &&
              [0, 1].map((i) => (
                <div key={i} className={styles.agentRow}>
                  <span className={styles.skeleton} />
                  <span className={styles.skeleton} />
                  <span className={`${styles.skeleton} ${styles.skeletonShort}`} />
                </div>
              ))}
            {agents.data?.filter((a) => a.installed || !agents.data.some((b) => b.installed)).map((a) => (
              <div key={a.agent} className={styles.agentRow}>
                <span className={`${styles.check} ${a.installed ? styles.checkOk : ""}`}>
                  <Icon name={a.installed ? "check" : "x"} size={10} color={a.installed ? "var(--tl-ok)" : "var(--tl-muted)"} />
                </span>
                <span className={styles.agentName}>{a.label}</span>
                <span className={styles.agentState}>{a.installed ? (a.version ? t("version", { v: a.version }) : t("installed")) : t("notFound")}</span>
              </div>
            ))}
            {agents.data?.some((a) => a.installed) && agents.data.some((a) => !a.installed) && (
              <p className={styles.missing}>{t("missing", { names: agents.data.filter((a) => !a.installed).map((a) => a.label).join(", ") })}</p>
            )}
            <p className={styles.note}>
              {t("note")}
            </p>
          </section>
        </div>
      </div>
    </div>
  );
}
