import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { call, type RepoInfo } from "@threadline/api-client";
import { Icon, Kbd } from "@threadline/ui";
import { useEffect } from "react";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./FirstRun.module.css";

export function FirstRunScreen({ connected }: { connected: boolean }) {
  const setRepo = useRoute((s) => s.setRepo);
  const client = useQueryClient();
  const recent = useQuery({ queryKey: keys.recent, queryFn: () => call("repo.recent"), enabled: connected, staleTime: 0, refetchOnMount: "always" });
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), enabled: connected, staleTime: 300_000 });

  const openRepo = useMutation({
    mutationFn: (path: string) => call("repo.open", { path }),
    onSuccess: (info: RepoInfo) => {
      void client.invalidateQueries({ queryKey: keys.recent });
      setRepo(info);
    },
  });

  const pick = async () => {
    const path = await open({ directory: true, title: "Open a git repository" });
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
              <svg width="26" height="26" viewBox="0 0 16 16" aria-hidden="true">
                <path d="M1.5 11c2.5 0 2.5-6 5-6s2.5 6 5 6 2-4 3-4" stroke="var(--tl-panel)" strokeWidth="1.6" fill="none" strokeLinecap="round" />
              </svg>
            </span>
            <h1 className={styles.title}>Welcome to Threadline</h1>
            <p className={styles.lead}>
              Write a spec, let an agent build it on its own branch, check it, and ship it — with every step linked in one thread.
            </p>
          </div>

          <button className={styles.option} onClick={() => void pick()} disabled={!connected || openRepo.isPending}>
            <span className={styles.optionIcon}>
              <Icon name="folder" />
            </span>
            <span className={styles.optionTitle}>{openRepo.isPending ? "Opening…" : "Open a local repository"}</span>
            <span className={styles.optionText}>Pick a git folder on this machine.</span>
            <Kbd>⌘O</Kbd>
          </button>

          {openRepo.error && <Notice onDismiss={() => openRepo.reset()}>{openRepo.error.message}</Notice>}

          {(recent.data?.length ?? 0) > 0 && (
            <section className={styles.section}>
              <h2 className={styles.label}>Recent</h2>
              {recent.data?.map((r) => (
                <button key={r.path} className={styles.recent} onClick={() => openRepo.mutate(r.path)} disabled={openRepo.isPending}>
                  <Icon name="folder" color="var(--tl-sub)" />
                  <span style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
                    <span className={styles.recentName}>{r.name}</span>
                    <span className={styles.recentPath}>{r.path}</span>
                  </span>
                  <span className={styles.agentState}>{r.branch}</span>
                </button>
              ))}
            </section>
          )}

          <section className={styles.machine} aria-busy={!agents.data}>
            <h2 className={styles.label}>This machine</h2>
            {!agents.data &&
              [0, 1].map((i) => (
                <div key={i} className={styles.agentRow}>
                  <span className={styles.skeleton} />
                  <span className={styles.skeleton} />
                  <span className={styles.skeleton} style={{ width: "40%" }} />
                </div>
              ))}
            {agents.data?.map((a) => (
              <div key={a.agent} className={styles.agentRow}>
                <span className={styles.check} style={{ background: a.installed ? "var(--tl-ok-soft)" : "var(--tl-soft)" }}>
                  <Icon name={a.installed ? "check" : "x"} size={10} color={a.installed ? "var(--tl-ok)" : "var(--tl-muted)"} />
                </span>
                <span className={styles.agentName}>{a.label}</span>
                <span className={styles.agentState}>{a.installed ? (a.version ? `Version ${a.version}` : "Installed") : "Not found on your PATH"}</span>
              </div>
            ))}
            <p className={styles.note}>
              Threadline runs the agents you already have, with your own sign-in. Your code and specs stay on this machine.
            </p>
          </section>
        </div>
      </div>
    </div>
  );
}
