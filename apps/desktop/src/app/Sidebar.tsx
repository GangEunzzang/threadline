import { Icon } from "@threadline/ui";
import { useGuide } from "../shared/guide";
import { useT, type Dict } from "../shared/i18n";
import { useRoute } from "../shared/route";
import { RepoList } from "./RepoList";
import { useStar } from "./star";
import { StatusRow } from "./StatusRow";
import { UpdatePill } from "./UpdatePill";
import styles from "./Shell.module.css";
import { showKeys, useBinding } from "../shared/keymap";
import { panelsOf, usePlugins } from "../entities/plugin";
import { useUnreadDoneCount } from "../features/work";
import { usePopover } from "../shared/usePopover";
import { useRepoHealth } from "../shared/repoHealth";
import { useSetupDialog } from "../shared/setupDialog";

const text: Dict<
  | "main" | "more" | "jump" | "features" | "waiting" | "designs" | "map" | "releases" | "automations" | "newFeature" | "guide" | "star" | "agents" | "settings" | "setup" | "shortcuts" | "docs" | "docsWaiting" | "rules" | "rulesWaiting" | "decisions" | "issues"
  | "sessions" | "plugins" | "pluginStopped"
  | "everywhere" | "allWork" | "brief" | "needsYou" | "done" | "doneNew" | "work" | "knowledge" | "history" | "newFeatureTitle"
> = {
  en: {
    main: "Main",
    more: "Help and settings",
    jump: "Jump to…",
    features: "Features",
    waiting: "{n} waiting on you",
    designs: "Designs",
    map: "Map",
    docs: "Docs",
    docsWaiting: "{n} doc changes to review",
    rules: "Rules",
    decisions: "Decisions",
    issues: "Issues",
    rulesWaiting: "{n} to settle in rules",
    releases: "Releases",
    automations: "Automations",
    sessions: "Sessions",
    newFeature: "New feature",
    guide: "Getting started",
    star: "Star on GitHub",
    agents: "Agents",
    settings: "Settings",
    setup: "Repository setup",
    shortcuts: "Shortcuts",
    plugins: "Plugins",
    pluginStopped: "Stopped",
    everywhere: "Every repository",
    allWork: "All work",
    brief: "Brief",
    needsYou: "{n} waiting on you, every repository",
    done: "Done",
    doneNew: "{n} finished, not reviewed",
    work: "Work",
    knowledge: "Knowledge",
    history: "History",
    newFeatureTitle: "New feature ({keys})",
  },
  ko: {
    main: "메인",
    more: "도움말과 설정",
    jump: "바로 가기…",
    features: "기능",
    waiting: "{n}개가 나를 기다려요",
    designs: "디자인",
    map: "지도",
    docs: "문서",
    docsWaiting: "검토할 문서 변경 {n}개",
    rules: "규칙",
    decisions: "결정",
    issues: "이슈",
    rulesWaiting: "규칙에서 정리할 것 {n}개",
    releases: "릴리스",
    automations: "자동화",
    sessions: "세션",
    newFeature: "새 기능",
    guide: "시작 가이드",
    star: "GitHub에 별 주기",
    agents: "에이전트",
    settings: "설정",
    setup: "저장소 설정",
    shortcuts: "단축키",
    plugins: "플러그인",
    pluginStopped: "멈춤",
    everywhere: "모든 저장소",
    allWork: "전체 작업",
    brief: "브리핑",
    needsYou: "모든 저장소에서 {n}개가 나를 기다려요",
    done: "끝난 작업",
    doneNew: "확인 안 한 끝난 작업 {n}개",
    work: "작업",
    knowledge: "지식",
    history: "기록",
    newFeatureTitle: "새 기능 ({keys})",
  },
};

type Props = { connection: "connecting" | "connected" | "lost"; waiting: number; needsYou: number; docChanges: number; rulesWaiting: number; onSetup: () => void; onShortcuts: () => void; onPalette: () => void };

export function Sidebar({ connection, waiting, needsYou, docChanges, rulesWaiting, onSetup, onShortcuts, onPalette }: Props) {
  const t = useT(text);
  const paletteKeys = useBinding("palette");
  const shortcutKeys = useBinding("shortcuts");
  const newKeys = useBinding("newFeature");
  const { open: moreOpen, setOpen: setMoreOpen, root: moreRoot, button: moreButton } = usePopover<HTMLDivElement>();
  const guideOpen = useGuide((s) => s.open);
  const setGuide = useGuide((s) => s.setOpen);
  const openStar = useStar((s) => s.setOpen);
  const view = useRoute((s) => s.view);
  const go = useRoute((s) => s.go);
  const repoPath = useRoute((s) => s.repo?.path);
  const { health } = useRepoHealth(repoPath, connection === "connected");
  const repoGone = !!health && health.state !== "ready";
  const panels = panelsOf(usePlugins(connection === "connected").data);
  const inSetup = useSetupDialog((d) => d.open);
  const navItem = (current: boolean, on = current && !inSetup) => ({ className: on ? `${styles.navItem} ${styles.navActive}` : styles.navItem, "aria-current": on ? ("page" as const) : undefined });
  const onFeatures = view.name === "features" || view.name === "inbox" || view.name === "feature";
  const doneNew = useUnreadDoneCount(connection === "connected");
  const onDone = view.name === "done" || view.name === "review";
  const onMore = inSetup || ["agents", "resources", "settings", "bots", "agent-tools", "shortcuts"].includes(view.name);
  const pick = (fn: () => void) => () => {
    setMoreOpen(false);
    fn();
  };

  return (
    <aside className={styles.sidebar} aria-label={t("main")}>
      <div className={styles.dragTop} data-tauri-drag-region />
      <nav className={styles.nav} aria-label={t("everywhere")}>
        <button {...navItem(view.name === "brief")} onClick={() => go({ name: "brief" })}>
          <Icon name="sunrise" />
          {t("brief")}
        </button>
        <button {...navItem(view.name === "work" || view.name === "ports" || view.name === "report")} onClick={() => go({ name: "work" })}>
          <Icon name="gauge" />
          {t("allWork")}
          {needsYou > 0 && (
            <span className={styles.count} aria-label={t("needsYou", { n: needsYou })}>
              {needsYou}
            </span>
          )}
        </button>
        {(doneNew > 0 || onDone) && (
          <button {...navItem(onDone)} onClick={() => go({ name: "done" })}>
            <Icon name="inbox" />
            {t("done")}
            {doneNew > 0 && (
              <span className={styles.count} aria-label={t("doneNew", { n: doneNew })}>
                {doneNew}
              </span>
            )}
          </button>
        )}
      </nav>
      <button className={styles.search} onClick={onPalette}>
        <Icon name="search" size={14} />
        <span className={styles.searchText}>{t("jump")}</span>
        <span className={styles.kbdHint}>{showKeys(paletteKeys)}</span>
      </button>
      <RepoList connected={connection === "connected"} />
      {!repoGone && <div className={styles.groups}>
        <nav className={styles.nav} aria-label={t("work")}>
          <div className={styles.groupHead}>
            <span className={styles.groupTitle}>{t("work")}</span>
            <button className={styles.reposAdd} onClick={() => go({ name: "new" })} aria-label={t("newFeature")} aria-current={view.name === "new" ? "page" : undefined} title={t("newFeatureTitle", { keys: showKeys(newKeys) })}>
              <Icon name="plus" size={13} />
            </button>
          </div>
          <button {...navItem(onFeatures)} onClick={() => go({ name: "features" })}>
            <Icon name="features" />
            {t("features")}
            {waiting > 0 && (
              <span className={styles.count} aria-label={t("waiting", { n: waiting })}>
                {waiting}
              </span>
            )}
          </button>
          <button {...navItem(view.name === "issues")} onClick={() => go({ name: "issues" })}>
            <Icon name="issue" />
            {t("issues")}
          </button>
          <button {...navItem(["designs", "design", "system", "system-start", "system-edit"].includes(view.name))} onClick={() => go({ name: "designs" })}>
            <Icon name="image" />
            {t("designs")}
          </button>
          <button {...navItem(view.name === "releases")} onClick={() => go({ name: "releases" })}>
            <Icon name="release" />
            {t("releases")}
          </button>
        </nav>
        <nav className={styles.nav} aria-label={t("knowledge")}>
          <span className={styles.groupTitle}>{t("knowledge")}</span>
          <button {...navItem(view.name === "map" || view.name === "screen" || view.name === "domain")} onClick={() => go({ name: "map" })}>
            <Icon name="branch" />
            {t("map")}
          </button>
          <button {...navItem(view.name === "docs")} onClick={() => go({ name: "docs" })}>
            <Icon name="docs" />
            {t("docs")}
            {docChanges > 0 && (
              <span className={styles.count} aria-label={t("docsWaiting", { n: docChanges })}>
                {docChanges}
              </span>
            )}
          </button>
          <button {...navItem(view.name === "rules")} onClick={() => go({ name: "rules" })}>
            <Icon name="rules" />
            {t("rules")}
            {rulesWaiting > 0 && (
              <span className={styles.count} aria-label={t("rulesWaiting", { n: rulesWaiting })}>
                {rulesWaiting}
              </span>
            )}
          </button>
          <button {...navItem(view.name === "decisions")} onClick={() => go({ name: "decisions" })}>
            <Icon name="decision" />
            {t("decisions")}
          </button>
        </nav>
        <nav className={styles.nav} aria-label={t("history")}>
          <span className={styles.groupTitle}>{t("history")}</span>
          <button {...navItem(view.name === "sessions")} onClick={() => go({ name: "sessions" })}>
            <Icon name="stack" />
            {t("sessions")}
          </button>
          <button {...navItem(view.name === "automations")} onClick={() => go({ name: "automations" })}>
            <Icon name="clock" />
            {t("automations")}
          </button>
        </nav>
      </div>}
      {!repoGone && panels.length > 0 && (
        <nav className={styles.nav} aria-label={t("plugins")}>
          <span className={styles.groupTitle}>{t("plugins")}</span>
          {panels.map((p) => (
            <button key={p.manifest.id} {...navItem(view.name === "plugin" && view.id === p.manifest.id)} onClick={() => go({ name: "plugin", id: p.manifest.id })}>
              <Icon name="bookmark" />
              <span className={styles.navLabel}>{p.panel?.title ?? p.manifest.name}</span>
              {p.state === "failed" && <span className={styles.navDot} aria-label={t("pluginStopped")} />}
            </button>
          ))}
        </nav>
      )}
      <div className={styles.spacer} />
      <UpdatePill />
      <div className={styles.foot}>
        <StatusRow connection={connection} />
        <div className={styles.footMoreWrap} ref={moreRoot}>
          <button ref={moreButton} className={`${styles.footMore} ${onMore || guideOpen ? styles.footMoreOn : ""}`} aria-label={t("more")} title={t("more")} aria-haspopup="menu" aria-expanded={moreOpen} onClick={() => setMoreOpen(!moreOpen)}>
            <Icon name="settings" />
          </button>
          {moreOpen && (
            <div className={styles.footMenu} role="menu" aria-label={t("more")}>
              <button role="menuitem" className={styles.footItem} aria-current={!inSetup && ["settings", "bots", "agent-tools"].includes(view.name) ? "page" : undefined} onClick={pick(() => go({ name: "settings" }))}>
                <Icon name="settings" />
                <span className={styles.navLabel}>{t("settings")}</span>
              </button>
              <button role="menuitem" className={styles.footItem} aria-current={!inSetup && (view.name === "agents" || view.name === "resources") ? "page" : undefined} onClick={pick(() => go({ name: "agents" }))}>
                <Icon name="agents" />
                <span className={styles.navLabel}>{t("agents")}</span>
              </button>
              {!repoGone && <button role="menuitem" className={styles.footItem} aria-current={inSetup ? "page" : undefined} onClick={pick(onSetup)}>
                <Icon name="folder" />
                <span className={styles.navLabel}>{t("setup")}</span>
              </button>}
              <button role="menuitem" className={styles.footItem} onClick={pick(onShortcuts)}>
                <Icon name="keyboard" />
                <span className={styles.navLabel}>{t("shortcuts")}</span>
                <span className={styles.kbdHint}>{showKeys(shortcutKeys)}</span>
              </button>
              <button role="menuitemcheckbox" aria-checked={guideOpen} className={styles.footItem} onClick={pick(() => setGuide(!guideOpen))}>
                <Icon name="help" />
                <span className={styles.navLabel}>{t("guide")}</span>
                {guideOpen && <Icon name="check" size={12} />}
              </button>
              <button role="menuitem" className={styles.footItem} onClick={pick(() => openStar(true))}>
                <Icon name="star" />
                <span className={styles.navLabel}>{t("star")}</span>
              </button>
            </div>
          )}
        </div>
      </div>
    </aside>
  );
}
