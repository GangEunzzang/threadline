import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useGuide } from "../shared/guide";
import { useT, type Dict } from "../shared/i18n";
import { useRoute } from "../shared/route";
import { RepoList } from "./RepoList";
import { UpdatePill } from "./UpdatePill";
import { ResourcePill } from "../features/resources";
import styles from "./Shell.module.css";
import { keys } from "../shared/queryKeys";
import { useMachine } from "../shared/machine";
import { showKeys, useBinding } from "../shared/keymap";
import { panelsOf, usePlugins } from "../entities/plugin";
import { rememberAgentNames } from "../shared/agentName";

const text: Dict<
  | "main" | "jump" | "features" | "waiting" | "designs" | "map" | "releases" | "automations" | "newFeature" | "guide" | "agents" | "settings" | "setup" | "shortcuts" | "docs" | "docsWaiting"
  | "starting" | "looking" | "ready" | "noAgent" | "awake" | "awakeTitle" | "sessions" | "plugins" | "pluginStopped"
> = {
  en: {
    main: "Main",
    jump: "Jump to…",
    features: "Features",
    waiting: "{n} waiting on you",
    designs: "Designs",
    map: "Map",
    docs: "Docs",
    docsWaiting: "{n} doc changes to review",
    releases: "Releases",
    automations: "Automations",
    sessions: "Sessions",
    newFeature: "New feature",
    guide: "Getting started",
    agents: "Agents",
    settings: "Settings",
    setup: "Repository setup",
    shortcuts: "Shortcuts",
    starting: "Starting background service…",
    looking: "Looking for agents…",
    ready: "{agents} ready",
    noAgent: "No agent found",
    awake: "Keeping the Mac awake",
    awakeTitle: "Change in Settings → This Mac",
    plugins: "Plugins",
    pluginStopped: "Stopped",
  },
  ko: {
    main: "메인",
    jump: "바로 가기…",
    features: "기능",
    waiting: "{n}개가 나를 기다려요",
    designs: "디자인",
    map: "지도",
    docs: "문서",
    docsWaiting: "검토할 문서 변경 {n}개",
    releases: "릴리스",
    automations: "자동화",
    sessions: "세션",
    newFeature: "새 기능",
    guide: "시작 가이드",
    agents: "에이전트",
    settings: "설정",
    setup: "저장소 설정",
    shortcuts: "단축키",
    starting: "백그라운드 서비스를 시작하는 중…",
    looking: "에이전트 찾는 중…",
    ready: "{agents} 준비됐어요",
    noAgent: "에이전트를 찾지 못했어요",
    awake: "잠자기 방지 중",
    plugins: "플러그인",
    pluginStopped: "멈춤",
    awakeTitle: "설정 → 이 Mac에서 바꿀 수 있어요",
  },
};

type Props = { connection: "connecting" | "connected" | "lost"; waiting: number; docChanges: number; onSetup: () => void; onShortcuts: () => void; onPalette: () => void };

export function Sidebar({ connection, waiting, docChanges, onSetup, onShortcuts, onPalette }: Props) {
  const t = useT(text);
  const paletteKeys = useBinding("palette");
  const shortcutKeys = useBinding("shortcuts");
  const guideOpen = useGuide((s) => s.open);
  const setGuide = useGuide((s) => s.setOpen);
  const view = useRoute((s) => s.view);
  const go = useRoute((s) => s.go);
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), enabled: connection === "connected", staleTime: 300_000 });
  const ready = agents.data?.filter((a) => a.installed).map((a) => a.label) ?? [];
  if (agents.data) rememberAgentNames(agents.data);
  const awake = useMachine(connection === "connected").data?.awake ?? false;
  const panels = panelsOf(usePlugins(connection === "connected").data);
  const onFeatures = view.name === "features" || view.name === "inbox" || view.name === "feature";

  return (
    <aside className={styles.sidebar} aria-label={t("main")}>
      <div className={styles.dragTop} data-tauri-drag-region />
      <RepoList connected={connection === "connected"} />
      <button className={styles.search} onClick={onPalette}>
        <Icon name="search" size={14} />
        <span className={styles.searchText}>{t("jump")}</span>
        <span className={styles.kbdHint}>{showKeys(paletteKeys)}</span>
      </button>
      <nav className={styles.nav}>
        <button className={`${styles.navItem} ${onFeatures ? styles.navActive : ""}`} onClick={() => go({ name: "features" })}>
          <Icon name="features" />
          {t("features")}
          {waiting > 0 && (
            <span className={styles.count} aria-label={t("waiting", { n: waiting })}>
              {waiting}
            </span>
          )}
        </button>
        <button className={`${styles.navItem} ${["designs", "design", "system", "system-start", "system-edit"].includes(view.name) ? styles.navActive : ""}`} onClick={() => go({ name: "designs" })}>
          <Icon name="image" />
          {t("designs")}
        </button>
        <button className={`${styles.navItem} ${view.name === "map" || view.name === "screen" ? styles.navActive : ""}`} onClick={() => go({ name: "map" })}>
          <Icon name="branch" />
          {t("map")}
        </button>
        <button className={`${styles.navItem} ${view.name === "docs" ? styles.navActive : ""}`} onClick={() => go({ name: "docs" })}>
          <Icon name="docs" />
          {t("docs")}
          {docChanges > 0 && (
            <span className={styles.count} aria-label={t("docsWaiting", { n: docChanges })}>
              {docChanges}
            </span>
          )}
        </button>
        <button className={`${styles.navItem} ${view.name === "releases" ? styles.navActive : ""}`} onClick={() => go({ name: "releases" })}>
          <Icon name="release" />
          {t("releases")}
        </button>
        <button className={`${styles.navItem} ${view.name === "automations" ? styles.navActive : ""}`} onClick={() => go({ name: "automations" })}>
          <Icon name="clock" />
          {t("automations")}
        </button>
        <button className={`${styles.navItem} ${view.name === "sessions" ? styles.navActive : ""}`} onClick={() => go({ name: "sessions" })}>
          <Icon name="stack" />
          {t("sessions")}
        </button>
        <button className={`${styles.navItem} ${view.name === "new" ? styles.navActive : ""}`} onClick={() => go({ name: "new" })}>
          <Icon name="plus" />
          {t("newFeature")}
        </button>
      </nav>
      {panels.length > 0 && (
        <nav className={styles.nav} aria-label={t("plugins")}>
          <span className={styles.navHeading}>{t("plugins")}</span>
          {panels.map((p) => (
            <button key={p.manifest.id} className={`${styles.navItem} ${view.name === "plugin" && view.id === p.manifest.id ? styles.navActive : ""}`} onClick={() => go({ name: "plugin", id: p.manifest.id })}>
              <Icon name="bookmark" />
              <span className={styles.navLabel}>{p.panel?.title ?? p.manifest.name}</span>
              {p.state === "failed" && <span className={styles.navDot} aria-label={t("pluginStopped")} />}
            </button>
          ))}
        </nav>
      )}
      <div className={styles.spacer} />
      <div className={styles.help}>
        <button className={`${styles.navItem} ${guideOpen ? styles.navActive : ""}`} onClick={() => setGuide(!guideOpen)} aria-pressed={guideOpen}>
          <Icon name="help" />
          {t("guide")}
        </button>
        <button className={`${styles.navItem} ${view.name === "agents" || view.name === "resources" ? styles.navActive : ""}`} onClick={() => go({ name: "agents" })}>
          <Icon name="agents" />
          {t("agents")}
        </button>
        <button className={`${styles.navItem} ${view.name === "settings" || view.name === "bots" ? styles.navActive : ""}`} onClick={() => go({ name: "settings" })}>
          <Icon name="settings" />
          {t("settings")}
        </button>
        <button className={styles.navItem} onClick={onSetup}>
          <Icon name="folder" />
          {t("setup")}
        </button>
        <button className={styles.navItem} onClick={onShortcuts}>
          <Icon name="keyboard" />
          {t("shortcuts")}
          <span className={styles.kbdHint}>{showKeys(shortcutKeys)}</span>
        </button>
      </div>
      <UpdatePill />
      <ResourcePill connected={connection === "connected"} />
      {awake && (
        <button className={styles.awake} title={t("awakeTitle")} onClick={() => go({ name: "settings" })}>
          <Icon name="sun" size={12} />
          <span role="status">{t("awake")}</span>
        </button>
      )}
      <div className={styles.footer}>
        <span className={`${styles.statusDot} ${connection !== "connected" || ready.length === 0 ? styles.statusDotOff : ""}`} />
        {connection !== "connected"
          ? t("starting")
          : agents.isPending
            ? t("looking")
            : ready.length > 0
            ? t("ready", { agents: ready.join(" · ") })
            : t("noAgent")}
      </div>
    </aside>
  );
}
