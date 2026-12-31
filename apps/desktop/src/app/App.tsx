import { useQuery, useQueryClient } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { call, type RepoInfo } from "@threadline/api-client";
import { useEffect, useRef, useState } from "react";
import { EditorScreen, StartScreen, SystemScreen } from "../features/design-system";
import { StartFromImage } from "../features/design";
import { DesignsScreen, ScreenDetail } from "../features/designs-library";
import { ScreenPage } from "../features/screens";
import { AgentsScreen } from "../features/agents";
import { ResourcesScreen } from "../features/resources";
import { PortsScreen } from "../features/ports";
import { AutomationsScreen } from "../features/automations";
import { FeatureListScreen } from "../features/feature-list";
import { BotsScreen } from "../features/bots";
import { AgentToolsScreen } from "../features/agent-tools";
import { DomainScreen, MapScreen } from "../features/feature-map";
import { DecisionsScreen } from "../features/decisions";
import { IssuesScreen } from "../features/issues";
import { DocsScreen, MarkdownField, MarkdownView, RulesScreen } from "../features/docs";
import { ReleasesScreen } from "../features/releases";
import { PluginPanelScreen } from "../features/plugins";
import { SessionsScreen } from "../features/session-history";
import { BriefScreen, DoneScreen, ReportScreen, ReviewScreen, useAnyFeature, useNeedsYouCount, useRepoNeedsYou, WorkScreen } from "../features/work";
import { furthest, GuidePanel } from "../features/guide";
import { ProjectDialog } from "../features/projects";
import { NewFeatureScreen } from "../features/new-feature";
import { WorkersScreen } from "../features/orchestration";
import { ThreadScreen } from "../features/threads";
import { FirstRunScreen, SetupScreen } from "../features/workspace-setup";
import { useGuide } from "../shared/guide";
import { useRepoHealth } from "../shared/repoHealth";
import { RepoUnavailablePage } from "../shared/RepoUnavailable";
import { keys } from "../shared/queryKeys";
import { rulesWaiting as waitingInRules } from "../shared/ruleCounts";
import { GLOBAL_VIEWS, useRoute, type View } from "../shared/route";
import { useSessionJump } from "../shared/sessionJump";
import { CommandPalette } from "./CommandPalette";
import { startCrashCapture } from "./crashCapture";
import { useLang, useT, type Dict } from "../shared/i18n";
import { useSetupDialog } from "../shared/setupDialog";
import { ErrorBoundary } from "./ErrorBoundary";
import { useCommands } from "./useCommands";
import { FeatureScreen } from "./FeatureScreen";
import { Providers } from "./providers";
import styles from "./Shell.module.css";
import { ShortcutsDialog } from "./ShortcutsDialog";
import { Sidebar } from "./Sidebar";
import { StarCard } from "./StarCard";
import { reread } from "./sync";
import { useConnection } from "./useConnection";
import { useLinks } from "./links";
import { useTray } from "./useTray";
import { useRestoreRepo } from "./useRestoreRepo";
import { useShortcuts } from "./useShortcuts";
import { keepCompanionInSync } from "../shared/companionSync";
import { useCommandHandlers, useKeymap, useKeymapListener } from "../shared/keymap";
import { SettingsScreen, ShortcutsScreen } from "../features/settings";

const text: Dict<"lost"> = {
  en: { lost: "The background service isn’t responding. Threadline keeps retrying; your work is saved." },
  ko: { lost: "백그라운드 서비스가 응답하지 않아요. 계속 다시 연결하고 있고, 작업은 저장돼 있어요." },
};

function Screens() {
  const t = useT(text);
  const repo = useRoute((s) => s.repo);
  const view = useRoute((s) => s.view);
  const connection = useConnection();
  const restored = useRestoreRepo(connection);
  const guideOpen = useGuide((s) => s.open);
  const showTab = useGuide((s) => s.show);
  const [shortcuts, setShortcuts] = useState(false);
  const [palette, setPalette] = useState<false | "all" | "features">(false);
  const setupOpen = useSetupDialog((s) => s.open);
  const skipped = useSetupDialog((s) => s.skipped);
  const skipSetup = useSetupDialog((s) => s.skip);
  const setSetupOpen = useSetupDialog((s) => s.setOpen);
  const connected = connection === "connected";
  const { health, checking, readable: ready } = useRepoHealth(repo?.path, connected);
  const setup = useQuery({
    queryKey: keys.setup(repo?.path ?? ""),
    queryFn: () => call("repo.setup", { repo: repo?.path ?? "" }),
    enabled: !!repo && connected && ready,
    staleTime: 60_000,
  });
  const featureId = view.name === "feature" ? view.id : null;
  const feature = useQuery({
    queryKey: keys.feature(repo?.path ?? "", featureId ?? ""),
    queryFn: () => call("feature.get", { repo: repo?.path ?? "", id: featureId ?? "" }),
    enabled: !!repo && !!featureId && connected && ready,
  });
  const lang = useLang((s) => s.lang);
  const queries = useQueryClient();
  useEffect(() => {
    // The service writes stage notes and errors in the language it last heard; answers fetched before that are refetched.
    if (connected) void call("settings.locale", { lang }).then(() => reread(queries), () => undefined);
  }, [lang, connected, queries]);
  useEffect(() => (connected ? keepCompanionInSync() : undefined), [connected]);
  useLinks(connected);
  useTray(connected);
  const features = useQuery({
    queryKey: keys.features(repo?.path ?? ""),
    queryFn: () => call("features.list", { repo: repo?.path ?? "" }),
    enabled: !!repo && connected && ready,
  });
  useKeymapListener();
  useShortcuts(features.data ?? []);
  const loadKeys = useKeymap((s) => s.load);
  useEffect(() => {
    if (connected) void loadKeys();
  }, [connected, loadKeys]);
  const waiting = useRepoNeedsYou(repo, features.data, connected);
  const docs = useQuery({
    queryKey: keys.docs(repo?.path ?? ""),
    queryFn: () => call("docs.get", { repo: repo?.path ?? "" }),
    enabled: !!repo && connected && ready,
  });
  const docChanges = (docs.data?.pending ?? []).filter((p) => !p.dismissed).length;
  const rules = useQuery({
    queryKey: keys.rules(repo?.path ?? ""),
    queryFn: () => call("rules.get", { repo: repo?.path ?? "" }),
    enabled: !!repo && connected && ready,
    staleTime: 30_000,
  });
  const rulesWaiting = waitingInRules(rules.data);
  const needsYou = useNeedsYouCount(connected);
  const anyFeature = useAnyFeature(connected);
  const setGuideAuto = useGuide((s) => s.setAuto);
  useEffect(() => {
    if (anyFeature === null || !health) return;
    setGuideAuto(!anyFeature && !health.history);
  }, [anyFeature, health, setGuideAuto]);
  useEffect(() => {
    void getCurrentWindow()
      .setBadgeCount(needsYou > 0 ? needsYou : undefined)
      .catch(() => undefined);
  }, [needsYou]);
  const commands = useCommands({ onSetup: () => setSetupOpen(true), onShortcuts: () => setShortcuts(true), features: features.data ?? [] });
  useCommandHandlers({
    shortcuts: () => setShortcuts((v) => !v),
    palette: () => setPalette((v) => (v ? false : "all")),
    jumpFeature: () => setPalette((v) => (v === "features" ? false : "features")),
  });

  // Setup opened on a repository that was already set up stays in the app's shell, and going anywhere else leaves it.
  const [setupMode, setSetupMode] = useState<"shell" | "window" | null>(null);
  if (!setupOpen && setupMode) setSetupMode(null);
  if (setupOpen && !setupMode && setup.data) setSetupMode(setup.data.configured ? "shell" : "window");
  const shown = useRef(view);
  useEffect(() => {
    if (shown.current !== view && useSetupDialog.getState().open) setSetupOpen(false);
    shown.current = view;
  }, [view, setSetupOpen]);

  if (!repo && !restored) return null;
  if (!repo) return <FirstRunScreen connected={connected} />;
  const firstSetup = !!setup.data && !setup.data.configured && !skipped.includes(repo.path);
  if (firstSetup || (setupOpen && setupMode !== "shell")) return <SetupScreen repo={repo} onClose={() => skipSetup(repo.path)} />;

  return (
    <div className={styles.shell}>
      <StartFromImage repo={repo.path} />
      <Sidebar connection={connection} waiting={waiting} needsYou={needsYou} docChanges={docChanges} rulesWaiting={rulesWaiting} onSetup={() => setSetupOpen(true)} onShortcuts={() => setShortcuts(true)} onPalette={() => setPalette("all")} />
      <main className={styles.panel}>
        {connection === "lost" && (
          <div className={styles.banner} role="alert">
            {t("lost")}
          </div>
        )}
        <div className={styles.content}>
          <div className={styles.screen}>
            {setupOpen && setupMode === "shell" && ready ? (
              <SetupScreen repo={repo} inShell onClose={() => skipSetup(repo.path)} />
            ) : !GLOBAL_VIEWS.has(view.name) && health && health.state !== "ready" ? (
              <RepoUnavailablePage repo={repo} state={health.state} />
            ) : checking && !GLOBAL_VIEWS.has(view.name) ? null : (
              <RepoScreens repo={repo} view={view} />
            )}
          </div>
          {guideOpen && <GuidePanel feature={view.name === "feature" ? (feature.data ?? null) : furthest(features.data ?? [])} onShow={view.name === "feature" ? showTab : undefined} onShortcuts={() => setShortcuts(true)} />}
        </div>
      </main>
      <ProjectDialog />
      <StarCard connected={connected} busy={view.name === "feature" || view.name === "new" || setupOpen} />
      {shortcuts && <ShortcutsDialog onClose={() => setShortcuts(false)} />}
      {palette && <CommandPalette commands={commands} only={palette === "features" ? "Features" : undefined} onClose={() => setPalette(false)} />}
    </div>
  );
}


const ISSUE_PARTS = { Editor: MarkdownField, Rendered: MarkdownView };

function RepoScreens({ repo, view }: { repo: RepoInfo; view: View }) {
  const sessionJumpAt = useSessionJump((s) => s.at);
  return (
    <>
      {view.name === "work" && <WorkScreen />}
      {view.name === "done" && <DoneScreen />}
      {view.name === "brief" && <BriefScreen />}
      {view.name === "review" && <ReviewScreen />}
      {view.name === "report" && <ReportScreen repo={repo} />}
    {(view.name === "features" || view.name === "inbox") && <FeatureListScreen repo={repo} />}
      {view.name === "new" && <NewFeatureScreen key={view.from ?? "write"} repo={repo} from={view.from} />}
      {view.name === "feature" && <FeatureScreen key={view.id} repo={repo} id={view.id} />}
      {view.name === "workers" && <WorkersScreen key={view.id} repo={repo} id={view.id} />}
      {view.name === "thread" && <ThreadScreen key={view.id} repo={repo} id={view.id} />}
      {view.name === "designs" && <DesignsScreen repo={repo} />}
      {view.name === "screen" && <ScreenPage key={view.screen} repo={repo} screen={view.screen} fallback={<ScreenDetail repo={repo} screen={view.screen} />} />}
      {view.name === "design" && <ScreenDetail key={view.screen} repo={repo} screen={view.screen} />}
      {view.name === "system" && <SystemScreen repo={repo} />}
      {view.name === "system-start" && <StartScreen repo={repo} />}
      {view.name === "system-edit" && <EditorScreen repo={repo} />}
      {view.name === "settings" && <SettingsScreen repo={repo} />}
      {view.name === "bots" && <BotsScreen repo={repo} />}
      {view.name === "agent-tools" && <AgentToolsScreen repo={repo} />}
      {view.name === "shortcuts" && <ShortcutsScreen />}
      {view.name === "agents" && <AgentsScreen repo={repo} />}
      {view.name === "resources" && <ResourcesScreen />}
      {view.name === "ports" && <PortsScreen />}
      {view.name === "map" && <MapScreen repo={repo} />}
      {view.name === "domain" && <DomainScreen key={`${view.domain} ${view.method ?? ""} ${view.path ?? ""} ${view.file ?? ""}`} repo={repo} id={view.domain} method={view.method} path={view.path} file={view.file} />}
      {view.name === "docs" && <DocsScreen repo={repo} path={view.path} anchor={view.anchor} view={view.view} q={view.q} db={view.db} />}
      {view.name === "rules" && <RulesScreen repo={repo} file={view.file} />}
      {view.name === "decisions" && <DecisionsScreen repo={repo} id={view.id} />}
      {view.name === "issues" && <IssuesScreen repo={repo} id={view.id} parts={ISSUE_PARTS} />}
      {view.name === "releases" && <ReleasesScreen repo={repo} />}
      {view.name === "plugin" && <PluginPanelScreen key={view.id} repo={repo} id={view.id} />}
      {view.name === "automations" && <AutomationsScreen repo={repo} />}
      {view.name === "sessions" && <SessionsScreen key={`${repo.path}:${sessionJumpAt}`} repo={repo} />}
    </>
  );
}

export function App() {
  useEffect(() => startCrashCapture(() => useRoute.getState().view.name), []);
  return (
    <Providers>
      <ErrorBoundary>
        <Screens />
      </ErrorBoundary>
    </Providers>
  );
}
