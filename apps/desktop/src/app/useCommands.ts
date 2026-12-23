import type { FeatureView } from "@threadline/api-client";
import { needOf, usePins } from "../entities/feature";
import { useRunAllRequest } from "../features/feature-map";
import { panelsOf, usePlugins, useRunPluginCommand } from "../entities/plugin";
import { useGuide } from "../shared/guide";
import { APP_LABELS, useOpenApps, useOpenIn } from "../shared/openIn";
import { SETTINGS_SECTIONS } from "../features/settings";
import { useLang, useT, type Dict } from "../shared/i18n";
import { useRoute } from "../shared/route";
import { usePromptInsert, useRepoPrompts } from "../shared/savedPrompts";
import { useQuickCommands, useQuickRun } from "../shared/quickCommands";
import { useTheme } from "../shared/theme";
import { useTrySample } from "../shared/useTrySample";
import { bindingOf, runCommand, showKeys, useKeymap, type CommandId } from "../shared/keymap";
import { commandText } from "../shared/keymapText";
import type { Command } from "./palette";

const text: Dict<
  | "work" | "workHint" | "done" | "doneHint" | "brief" | "briefHint" | "review" | "reviewHint" | "report" | "reportHint" | "askDocs" | "askDocsHint" | "features" | "newFeature" | "designs" | "system" | "map" | "mapHint" | "releases" | "releasesHint" | "automations" | "automationsHint" | "sessions" | "sessionsHint" | "agents" | "agentsHint" | "resources" | "resourcesHint" | "ports" | "portsHint" | "settings" | "settingsHint" | "agentTools" | "agentToolsHint" | "docs" | "docsHint" | "rules" | "rulesHint" | "decisions" | "decisionsHint" | "issues" | "issuesHint"
  | "setup" | "setupHint" | "switchTo" | "addRepo" | "hideGuide" | "showGuide" | "shortcuts" | "sample" | "themeSystem" | "themeLight" | "themeDark"
  | "runAll" | "runFailing" | "runStale" | "runHint"
  | "runCommand" | "runCommandHint"
  | "pin" | "unpin" | "pinned" | "nextStep" | "shippedHint" | "insertPrompt" | "openIn" | "openInHint" | "editShortcuts" | "themeSolarizedLight" | "themeSolarizedDark" | "themeContrast" | "pluginHint"
> = {
  en: {
    work: "All work",
    workHint: "Every repository · needs you, running, in review",
    done: "Done",
    doneHint: "Builds, checks and pull requests that ended, every repository",
    setupHint: "Commands, environments, agents",
    brief: "Brief",
    briefHint: "What changed, what is blocked and what needs you",
    review: "Review one by one",
    reviewHint: "Approve or send back finished features, one at a time",
    report: "Write a report",
    reportHint: "Done, in progress, next",
    features: "Features",
    newFeature: "New feature",
    designs: "Designs",
    system: "Design system",
    map: "Map",
    mapHint: "Screens, journeys and health",
    runAll: "Run all screens",
    runFailing: "Run failing screens",
    runStale: "Run out-of-date screens",
    runHint: "Map · one after another",
    docs: "Docs",
    docsHint: "README and docs/, changes to review",
    askDocs: "Ask the docs…",
    askDocsHint: "A question answered from docs and code, with sources",
    rules: "Rules",
    rulesHint: "CLAUDE.md, AGENTS.md, skills and what they point to",
    decisions: "Decisions",
    decisionsHint: "Decision records, and decisions caught in your work",
    issues: "Issues",
    issuesHint: "Your team's Linear issues: list, board and keyboard",
    releases: "Releases",
    releasesHint: "Environments, pipeline, history",
    automations: "Automations",
    automationsHint: "Scheduled prompts",
    sessions: "Session history",
    sessionsHint: "Agent chats from Threadline, the terminal or your editor",
    agents: "Agents",
    agentsHint: "Running, spend, history",
    resources: "Resources",
    resourcesHint: "CPU, memory, hibernate idle features",
    ports: "Ports",
    portsHint: "Servers your features are running",
    settings: "Settings",
    agentTools: "Tools for agents",
    agentToolsHint: "MCP servers and skills",
    settingsHint: "Theme, notifications, folders",
    setup: "Repository setup",
    switchTo: "Switch to {name}",
    addRepo: "Add a repository",
    hideGuide: "Hide getting started",
    showGuide: "Show getting started",
    shortcuts: "Keyboard shortcuts",
    sample: "Try a sample project",
    themeSystem: "Theme: match the system",
    themeLight: "Theme: light",
    themeDark: "Theme: dark",
    pin: "Pin {id} to the sidebar",
    unpin: "Unpin {id} from the sidebar",
    pinned: "Pinned",
    nextStep: "Next step: {action}",
    shippedHint: "Shipped",
    insertPrompt: "Insert prompt: {name}",
    runCommand: "Run in terminal: {name}",
    runCommandHint: "Terminal · {command}",
    openIn: "Open {id} in {app}",
    openInHint: "Feature folder",
    themeSolarizedLight: "Theme: Solarized light",
    themeSolarizedDark: "Theme: Solarized dark",
    themeContrast: "Theme: high contrast",
    pluginHint: "Plugin · {name}",
    editShortcuts: "Change keyboard shortcuts",
  },
  ko: {
    work: "전체 작업",
    workHint: "모든 저장소 · 내 차례, 실행 중, 리뷰 중",
    done: "끝난 작업",
    doneHint: "모든 저장소에서 끝난 빌드, 점검, PR",
    setupHint: "명령, 환경, 에이전트",
    brief: "브리핑",
    briefHint: "바뀐 것, 막힌 일, 내 차례",
    review: "하나씩 검토",
    reviewHint: "끝난 기능을 하나씩 승인하거나 돌려보내기",
    report: "보고서 쓰기",
    reportHint: "한 일, 진행 중, 할 일",
    features: "기능",
    newFeature: "새 기능",
    designs: "디자인",
    system: "디자인 시스템",
    map: "지도",
    mapHint: "화면, 사용 흐름, 상태",
    runAll: "전체 화면 실행",
    runFailing: "실패한 화면만 실행",
    runStale: "바뀐 화면만 실행",
    runHint: "지도 · 하나씩 차례로",
    docs: "문서",
    docsHint: "README와 docs/, 검토할 변경",
    askDocs: "문서에 묻기…",
    askDocsHint: "문서와 코드에서 근거와 함께 답해요",
    rules: "규칙",
    rulesHint: "CLAUDE.md, AGENTS.md, 스킬과 가리키는 문서",
    decisions: "결정",
    decisionsHint: "결정 기록과 작업 중에 나온 결정",
    issues: "이슈",
    issuesHint: "팀의 Linear 이슈: 목록, 보드, 키보드",
    releases: "릴리스",
    releasesHint: "환경, 배포 단계, 기록",
    automations: "자동화",
    automationsHint: "예약 프롬프트",
    sessions: "세션 기록",
    sessionsHint: "Threadline, 터미널, 에디터의 에이전트 대화",
    agents: "에이전트",
    agentsHint: "실행 중, 사용량, 기록",
    resources: "리소스",
    resourcesHint: "CPU, 메모리, 쉬는 기능 절전",
    ports: "포트",
    portsHint: "기능이 실행 중인 서버",
    settings: "설정",
    agentTools: "에이전트 도구",
    agentToolsHint: "MCP 서버·스킬",
    settingsHint: "테마, 알림, 폴더",
    setup: "저장소 설정",
    switchTo: "{name} 저장소로 전환",
    addRepo: "저장소 추가",
    hideGuide: "시작 가이드 숨기기",
    showGuide: "시작 가이드 보기",
    shortcuts: "키보드 단축키",
    sample: "샘플 프로젝트로 해 보기",
    themeSystem: "테마: 시스템 설정 따르기",
    themeLight: "테마: 밝게",
    themeDark: "테마: 어둡게",
    pin: "{id} 사이드바에 고정",
    unpin: "{id} 사이드바 고정 해제",
    pinned: "고정됨",
    nextStep: "다음 할 일: {action}",
    shippedHint: "출시됨",
    insertPrompt: "프롬프트 넣기: {name}",
    runCommand: "터미널에서 실행: {name}",
    runCommandHint: "터미널 · {command}",
    openIn: "{id} {app}에서 열기",
    openInHint: "기능 폴더",
    themeSolarizedLight: "테마: Solarized 밝게",
    themeSolarizedDark: "테마: Solarized 어둡게",
    themeContrast: "테마: 고대비",
    pluginHint: "플러그인 · {name}",
    editShortcuts: "키보드 단축키 바꾸기",
  },
};

type Options = { onSetup: () => void; onShortcuts: () => void; features: FeatureView[] };

export function useCommands({ onSetup, onShortcuts, features }: Options): Command[] {
  const t = useT(text);
  const lang = useLang((s) => s.lang);
  const c = useT(commandText);
  const overrides = useKeymap((s) => s.overrides);
  const keys = (id: CommandId) => showKeys(bindingOf(id, overrides)) || undefined;
  const action = (id: CommandId): Command => ({ id: `k-${id}`, label: c(id), keys: keys(id), group: "Actions", run: () => runCommand(id) });
  const go = useRoute((s) => s.go);
  const setRepo = useRoute((s) => s.setRepo);
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const setTheme = useTheme((s) => s.setTheme);
  const guide = useGuide();
  const sample = useTrySample();
  const view = useRoute((s) => s.view);
  const pins = usePins(current?.path);
  const here = view.name === "feature" ? view.id : null;
  const prompts = useRepoPrompts(current?.path).list;
  const insertPrompt = usePromptInsert((s) => s.insert);
  const quick = useQuickCommands(current?.path, here, !!here).view.items;
  const runQuick = useQuickRun((s) => s.run);
  const hereFeature = here ? features.find((f) => f.id === here) : undefined;
  const need = hereFeature ? needOf(hereFeature) : null;
  const nextStep: Command[] = here && need ? [{ id: "a-next-step", label: t("nextStep", { action: need.action }), hint: need.text, keys: keys("nextStep"), group: "Next", run: () => runCommand("nextStep") }] : [];
  const apps = useOpenApps();
  const openIn = useOpenIn(current?.path ?? "", here ?? "");
  const plugins = usePlugins().data;
  const requestRunAll = useRunAllRequest((s) => s.request);
  const runAll = (scope: "all" | "failing" | "stale") => {
    requestRunAll(scope);
    go({ name: "map" });
  };
  const runPlugin = useRunPluginCommand();
  const pluginCommands: Command[] = (plugins ?? [])
    .filter((p) => p.enabled && p.state === "running")
    .flatMap((p) => p.manifest.commands.map((c) => ({ id: `plugin-${p.manifest.id}-${c.id}`, label: c.title, hint: t("pluginHint", { name: p.manifest.name }), group: "Actions" as const, run: () => runPlugin.mutate({ id: p.manifest.id, command: c.id, repo: current?.path, feature: here ?? undefined }) })));
  const pluginPanels: Command[] = panelsOf(plugins).map((p) => ({ id: `go-plugin-${p.manifest.id}`, label: p.panel?.title ?? p.manifest.name, hint: t("pluginHint", { name: p.manifest.name }), group: "Go to" as const, run: () => go({ name: "plugin", id: p.manifest.id }) }));
  const ordered = [...features].sort((a, b) => Number(pins.isPinned(b.id)) - Number(pins.isPinned(a.id)));
  const status = (f: FeatureView) => f.status_line || (f.group === "shipped" ? t("shippedHint") : "");
  return [
    ...nextStep,
    ...ordered.map((f) => ({ id: `f-${f.id}`, label: `${f.id} · ${f.title}`, hint: pins.isPinned(f.id) ? `${t("pinned")} · ${status(f)}` : status(f) || undefined, group: "Features" as const, run: () => go({ name: "feature", id: f.id }) })),
    ...(here ? prompts.map((p) => ({ id: `prompt-${p.id}`, label: t("insertPrompt", { name: p.name }), hint: p.text.length > p.name.length ? p.text.slice(0, 80) : undefined, group: "Actions" as const, run: () => insertPrompt(here, p.text) })) : []),
    ...(here ? quick.map((c) => ({ id: `quick-${c.id}`, label: t("runCommand", { name: c.name }), hint: t("runCommandHint", { command: c.run.length > 60 ? `${c.run.slice(0, 60)}…` : c.run }), group: "Actions" as const, run: () => runQuick(here, c.run) })) : []),
    ...(here ? [{ id: "a-pin", label: t(pins.isPinned(here) ? "unpin" : "pin", { id: here }), group: "Actions" as const, run: () => pins.toggle(here) }] : []),
    ...(here && current ? (apps.data ?? []).map((app) => ({ id: `a-open-${app}`, label: t("openIn", { id: here, app: APP_LABELS[app] }), hint: t("openInHint"), group: "Actions" as const, run: () => openIn.mutate(app) })) : []),
    { id: "go-work", label: t("work"), hint: t("workHint"), keys: keys("allWork"), group: "Go to", run: () => go({ name: "work" }) },
    { id: "go-done", label: t("done"), hint: t("doneHint"), group: "Go to", run: () => go({ name: "done" }) },
    { id: "go-brief", label: t("brief"), hint: t("briefHint"), group: "Go to", run: () => go({ name: "brief" }) },
    { id: "go-review", label: t("review"), hint: t("reviewHint"), group: "Go to", run: () => go({ name: "review" }) },
    { id: "go-report", label: t("report"), hint: t("reportHint"), group: "Go to", run: () => go({ name: "report" }) },
    { id: "go-features", label: t("features"), keys: keys("allFeatures"), group: "Go to", run: () => go({ name: "features" }) },
    { id: "go-new", label: t("newFeature"), keys: keys("newFeature"), group: "Go to", run: () => go({ name: "new" }) },
    { id: "go-designs", label: t("designs"), group: "Go to", run: () => go({ name: "designs" }) },
    { id: "go-system", label: t("system"), group: "Go to", run: () => go({ name: "system" }) },
    { id: "go-map", label: t("map"), hint: t("mapHint"), group: "Go to", run: () => go({ name: "map" }) },
    ...(current ? ([
      { id: "a-run-all", label: t("runAll"), hint: t("runHint"), group: "Actions", run: () => runAll("all") },
      { id: "a-run-failing", label: t("runFailing"), hint: t("runHint"), group: "Actions", run: () => runAll("failing") },
      { id: "a-run-stale", label: t("runStale"), hint: t("runHint"), group: "Actions", run: () => runAll("stale") },
    ] as Command[]) : []),
    { id: "go-docs", label: t("docs"), hint: t("docsHint"), group: "Go to", run: () => go({ name: "docs" }) },
    { id: "ask-docs-open", label: t("askDocs"), hint: t("askDocsHint"), group: "Go to", run: () => go({ name: "docs", view: "ask" }) },
    { id: "go-rules", label: t("rules"), hint: t("rulesHint"), group: "Go to", run: () => go({ name: "rules" }) },
    { id: "go-decisions", label: t("decisions"), hint: t("decisionsHint"), group: "Go to", run: () => go({ name: "decisions" }) },
    { id: "go-issues", label: t("issues"), hint: t("issuesHint"), group: "Go to", run: () => go({ name: "issues" }) },
    { id: "go-releases", label: t("releases"), hint: t("releasesHint"), group: "Go to", run: () => go({ name: "releases" }) },
    { id: "go-automations", label: t("automations"), hint: t("automationsHint"), group: "Go to", run: () => go({ name: "automations" }) },
    { id: "go-sessions", label: t("sessions"), hint: t("sessionsHint"), group: "Go to", run: () => go({ name: "sessions" }) },
    { id: "go-agents", label: t("agents"), hint: t("agentsHint"), group: "Go to", run: () => go({ name: "agents" }) },
    { id: "go-resources", label: t("resources"), hint: t("resourcesHint"), group: "Go to", run: () => go({ name: "resources" }) },
    { id: "go-agent-tools", label: t("agentTools"), hint: t("agentToolsHint"), keys: keys("agentTools"), group: "Go to", run: () => go({ name: "agent-tools" }) },
    { id: "go-ports", label: t("ports"), hint: t("portsHint"), keys: keys("ports"), group: "Go to", run: () => go({ name: "ports" }) },
    { id: "go-settings", label: t("settings"), hint: t("settingsHint"), keys: keys("settings"), group: "Go to", run: () => go({ name: "settings" }) },
    ...SETTINGS_SECTIONS.map((sec) => ({ id: `go-settings-${sec.id}`, label: `${t("settings")}: ${sec.title[lang]}`, hint: sec.settings[lang].slice(0, 3).join(", "), group: "Go to" as const, quiet: true, run: () => go({ name: "settings", at: sec.id }) })),
    { id: "go-setup", label: t("setup"), hint: t("setupHint"), group: "Go to", run: onSetup },
    ...repos.filter((r) => r.path !== current?.path).map((r) => ({ id: `repo-${r.path}`, label: t("switchTo", { name: r.name }), hint: r.branch && r.branch !== "HEAD" ? r.branch : undefined, group: "Go to" as const, run: () => setRepo(r) })),
    { id: "a-switch", label: t("addRepo"), group: "Actions", run: () => setRepo(null) },
    { id: "a-guide", label: guide.open ? t("hideGuide") : t("showGuide"), group: "Actions", run: () => guide.setOpen(!guide.open) },
    { id: "a-shortcuts", label: t("shortcuts"), keys: keys("shortcuts"), group: "Actions", run: onShortcuts },
    { id: "a-edit-shortcuts", label: t("editShortcuts"), group: "Actions", run: () => go({ name: "shortcuts" }) },
    action("nextNeedsYou"),
    ...(here ? (["nextTab", "prevTab", "toggleTerminal", "chatTerminal", "chatFocus", "annotate", "ports"] as const).map(action) : []),
    { id: "a-sample", label: t("sample"), group: "Actions", run: () => sample.mutate() },
    { id: "t-system", label: t("themeSystem"), group: "Actions", run: () => setTheme("system") },
    { id: "t-light", label: t("themeLight"), group: "Actions", run: () => setTheme("light") },
    { id: "t-dark", label: t("themeDark"), group: "Actions", run: () => setTheme("dark") },
    { id: "t-solarized-light", label: t("themeSolarizedLight"), group: "Actions", run: () => setTheme("solarized-light") },
    { id: "t-solarized-dark", label: t("themeSolarizedDark"), group: "Actions", run: () => setTheme("solarized-dark") },
    { id: "t-contrast", label: t("themeContrast"), group: "Actions", run: () => setTheme("contrast") },
    ...pluginPanels,
    ...pluginCommands,
  ];
}
