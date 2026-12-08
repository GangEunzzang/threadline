import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useGuide } from "../shared/guide";
import { useRoute } from "../shared/route";
import styles from "./Shell.module.css";
import { keys } from "../shared/queryKeys";

type Props = { connection: "connecting" | "connected" | "lost"; onSetup: () => void; onShortcuts: () => void };

export function Sidebar({ connection, onSetup, onShortcuts }: Props) {
  const guideOpen = useGuide((s) => s.open);
  const setGuide = useGuide((s) => s.setOpen);
  const repo = useRoute((s) => s.repo);
  const view = useRoute((s) => s.view);
  const go = useRoute((s) => s.go);
  const setRepo = useRoute((s) => s.setRepo);
  const features = useQuery({
    queryKey: keys.features(repo?.path ?? ""),
    queryFn: () => call("features.list", { repo: repo?.path ?? "" }),
    enabled: !!repo && connection === "connected",
  });
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), enabled: connection === "connected", staleTime: 300_000 });
  const needsYou = features.data?.filter((f) => f.group === "needs_you").length ?? 0;
  const ready = agents.data?.filter((a) => a.installed).map((a) => a.label) ?? [];
  const onFeatures = view.name === "features";

  return (
    <aside className={styles.sidebar} aria-label="Main">
      <div className={styles.dragTop} data-tauri-drag-region />
      <button className={styles.repo} onClick={() => setRepo(null)} title="Switch repository">
        <span className={styles.logo}>
          <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M1.5 11c2.5 0 2.5-6 5-6s2.5 6 5 6 2-4 3-4" stroke="var(--tl-panel)" strokeWidth="1.8" fill="none" strokeLinecap="round" />
          </svg>
        </span>
        <span className={styles.repoText}>
          <span className={styles.repoName}>{repo?.name}</span>
          <span className={styles.repoBranch}>{repo?.branch}</span>
        </span>
        <Icon name="down" size={14} color="var(--tl-muted)" />
      </button>
      <nav className={styles.nav}>
        <button className={`${styles.navItem} ${onFeatures ? styles.navActive : ""}`} onClick={() => go({ name: "features" })}>
          <Icon name="features" />
          Features
          {needsYou > 0 && (
            <span className={styles.count} aria-label={`${needsYou} need you`}>
              {needsYou}
            </span>
          )}
        </button>
        <button className={`${styles.navItem} ${["designs", "screen", "system", "system-start", "system-edit"].includes(view.name) ? styles.navActive : ""}`} onClick={() => go({ name: "designs" })}>
          <Icon name="image" />
          Designs
        </button>
        <button className={`${styles.navItem} ${view.name === "new" ? styles.navActive : ""}`} onClick={() => go({ name: "new" })}>
          <Icon name="plus" />
          New feature
        </button>
      </nav>
      <div className={styles.spacer} />
      <div className={styles.help}>
        <button className={`${styles.navItem} ${guideOpen ? styles.navActive : ""}`} onClick={() => setGuide(!guideOpen)} aria-pressed={guideOpen}>
          <Icon name="docs" />
          Getting started
        </button>
        <button className={styles.navItem} onClick={onSetup}>
          <Icon name="folder" />
          Repository setup
        </button>
        <button className={styles.navItem} onClick={onShortcuts}>
          <Icon name="agents" />
          Shortcuts
          <span className={styles.kbdHint}>⌘/</span>
        </button>
      </div>
      <div className={styles.footer}>
        <span className={`${styles.statusDot} ${connection !== "connected" || ready.length === 0 ? styles.statusDotOff : ""}`} />
        {connection !== "connected"
          ? "Starting background service…"
          : ready.length > 0
            ? `${ready.join(" · ")} ready`
            : "No agent found"}
      </div>
    </aside>
  );
}
