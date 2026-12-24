import { AttemptsPanel, StartAttempts, useOpenAttempts, WorkersScreen } from "../features/orchestration";
import { RunHistory } from "../features/session";
import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { IssueBadge } from "../entities/linear";
import { GateCard, isDesignDraft, needOf, useInbox, usePins } from "../entities/feature";
import { BehindBar, ChangesPanel, ChatColumn, type BuildView, HandoffButton, HandoffDialog, SessionSide, useFeature, useSessionPanel, useSessionSide } from "../features/session";
import { DocMarkdown } from "../features/docs";
import { featureKey, FilesPanel, useFiles, type MarkdownRenderer } from "../features/files";
import { DesignPanel } from "../features/design";
import { ChecksPanel, useRunChecks, useSuggestedChecks } from "../features/qa";
import { ShipPanel } from "../features/ship";
import { flushSpec, SpecPanel, useApproveSpec } from "../features/spec";
import { useGuide } from "../shared/guide";
import { usePromptInsert } from "../shared/savedPrompts";
import { useQuickRun } from "../shared/quickCommands";
import { useCommandHandlers } from "../shared/keymap";
import { useT, type Dict } from "../shared/i18n";
import { Notice } from "../shared/Notice";
import { keys } from "../shared/queryKeys";
import { ScreenHeader } from "../shared/ScreenHeader";
import { Truncate } from "../shared/ui";
import { useRoute } from "../shared/route";
import { OpenInButton } from "../features/open-in";
import { LinkedRepos, RepoStrip } from "../features/projects";
import { LinksPanel, linksOf } from "../entities/link";
import { muteKey, useNotifyPrefs } from "../shared/notifyPrefs";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useSetupDialog } from "../shared/setupDialog";
import { PreviewPanel } from "../features/tools";
import { AgentBrowserPanel, useAgentBrowser, useBrowserRun } from "../features/agent-browser";
import { useAnnotate } from "../entities/app-note";
import { DevicePanel, useDeviceDriven } from "../features/device";
import { isLocalUrl, TerminalPanel } from "../features/terminal";
import { PortsPanel } from "../features/ports";
import { usePorts } from "../entities/ports";
import { CloudBar, CloudPanel } from "../features/cloud";
import styles from "./FeatureScreen.module.css";
import { ChatDivider } from "./ChatDivider";
import { useChatSplit } from "./chatSplit";
import { agentName } from "../shared/agentName";

type Tab = "spec" | "design" | "changes" | "checks" | "ship";
type Tool = "preview" | "browser" | "device" | "terminal" | "ports" | "files" | "cloud" | "runs" | "workers";

const text: Dict<
  | Tab | "shipped" | "working" | "subChat" | "subBelow" | "subDone" | "subWorking" | "nextStep" | "done" | "inProgress" | "loading"
  | "features" | "mutedTitle" | "muteTitle" | "muted" | "mute" | "preview" | "browser" | "browserTitle" | "agentDriving" | "device" | "deviceTitle" | "agentOnDevice" | "terminal" | "chat" | "locked" | "openSpec" | "details"
  | "stages" | "waiting" | "limitHit" | "subLimit" | "pickAttempt" | "tryMany" | "tryManyTitle" | "handOff" | "handOffTitle" | "buildMessage" | "writeInChat" | "newFeature" | "pin" | "pinned" | "pinTitle" | "pinnedTitle" | "pinFailed" | "workers" | "workersTitle" | "lead" | "leadTitle" | "files" | "filesTitle" | "runs" | "cloud" | "cloudTitle" | "more" | "collected" | "collectedTitle" | "ports" | "portsTitle" | "stage" | "stageTitle" | "panes" | "links" | "linksTitle" | "previewTitle" | "terminalTitle" | "runsTitle"
> = {
  en: {
    spec: "Spec",
    design: "Design",
    changes: "Build",
    checks: "Checks",
    ship: "Ship",
    shipped: "Shipped",
    working: "{agent} is working",
    subChat: "Type in the chat on the left. The agent works on its own branch.",
    subBelow: "Pick one below.",
    subDone: "This feature is done.",
    subWorking: "You can keep chatting. You'll get a notification when it finishes.",
    nextStep: "Next step",
    done: "Done",
    inProgress: "In progress",
    loading: "Loading…",
    features: "Features",
    mutedTitle: "Notifications for this feature are off",
    muteTitle: "Mute notifications for this feature",
    muted: "Muted",
    mute: "Mute",
    preview: "Preview",
    browser: "Browser",
    browserTitle: "The browser agents drive, live",
    agentDriving: "An agent is driving the browser",
    device: "Device",
    deviceTitle: "A simulator, emulator or Android device you and agents drive",
    agentOnDevice: "An agent is driving the device",
    terminal: "Terminal",
    chat: "Chat with the agent",
    locked: "The agent builds once the spec is approved. Until then, ask it about the spec here.",
    openSpec: "Open the spec",
    details: "Feature details",
    stages: "Stages",
    waiting: "Waiting",
    limitHit: "Hit the rate limit",
    subLimit: "It goes on by itself when the limit resets, or hand it to another agent now.",
    pickAttempt: "Compare the attempts and keep one",
    tryMany: "Try several ways",
    tryManyTitle: "Run the same task on 2–4 agents or models at once, then keep the best",
    handOff: "Hand off…",
    handOffTitle: "Give this work to another agent, or a fresh session, with a written note",
    buildMessage: "Build it as the spec says.",
    writeInChat: "Write in chat",
    newFeature: "New feature",
    pin: "Pin",
    more: "More",
    collected: "Collected history",
    collectedTitle: "The sessions, commits and pull requests this feature was started from",
    pinned: "Pinned",
    pinTitle: "Pin to the sidebar",
    pinnedTitle: "Pinned to the sidebar",
    pinFailed: "Couldn’t save pins. Try again.",
    workers: "Workers",
    runs: "Runs",
    workersTitle: "Worker features started for this one",
    lead: "Lead {id}",
    leadTitle: "This feature is a worker of {id}",
    files: "Files",
    filesTitle: "Browse and edit the feature’s files (⌘P)",
    cloud: "Cloud",
    cloudTitle: "Run this feature on a cloud machine",
    ports: "Ports",
    portsTitle: "Servers this feature is running, and their ports",
    stage: "Stage",
    stageTitle: "Spec, design, build, checks and ship",
    panes: "What the right side shows",
    links: "Links",
    linksTitle: "Pull requests, issues and pages tied to this feature",
    previewTitle: "The feature running in a preview",
    terminalTitle: "A terminal in the feature folder",
    runsTitle: "Every agent run of this feature, with time and cost",
  },
  ko: {
    spec: "스펙",
    design: "디자인",
    changes: "빌드",
    checks: "점검",
    ship: "출시",
    shipped: "출시됨",
    working: "{agent}이(가) 작업하고 있어요",
    subChat: "왼쪽 채팅에 적어 주세요. 에이전트는 자기 브랜치에서 작업해요.",
    subBelow: "아래에서 하나를 골라 주세요.",
    subDone: "이 기능은 끝났어요.",
    subWorking: "계속 채팅해도 돼요. 끝나면 알림을 보내 드려요.",
    nextStep: "다음 할 일",
    done: "완료",
    inProgress: "진행 중",
    loading: "불러오는 중…",
    features: "기능",
    mutedTitle: "이 기능의 알림이 꺼져 있어요",
    muteTitle: "이 기능의 알림 끄기",
    muted: "알림 꺼짐",
    mute: "알림 끄기",
    preview: "미리보기",
    browser: "브라우저",
    browserTitle: "에이전트가 모는 브라우저를 실시간으로",
    agentDriving: "에이전트가 브라우저를 조작 중",
    device: "기기",
    deviceTitle: "나와 에이전트가 조작하는 시뮬레이터·에뮬레이터·Android 기기",
    agentOnDevice: "에이전트가 기기를 조작 중",
    terminal: "터미널",
    chat: "에이전트와 채팅",
    locked: "스펙 승인 후 에이전트가 빌드 · 그전엔 스펙 질문만",
    openSpec: "스펙 열기",
    details: "기능 상세",
    stages: "단계",
    waiting: "대기 중",
    limitHit: "사용 한도 도달",
    subLimit: "한도가 초기화되면 저절로 이어서 해요. 지금 다른 에이전트에게 넘길 수도 있어요.",
    pickAttempt: "시도를 비교하고 하나를 남겨요",
    tryMany: "여러 방법으로 시도",
    tryManyTitle: "같은 일을 에이전트나 모델 2~4개로 동시에 시도하고 가장 나은 걸 남겨요",
    handOff: "넘기기…",
    handOffTitle: "메모와 함께 다른 에이전트나 새 세션에 이 작업을 넘겨요",
    buildMessage: "스펙대로 만들어 주세요.",
    writeInChat: "채팅에 쓰기",
    newFeature: "새 기능",
    pin: "고정",
    more: "더 보기",
    collected: "수집된 기록",
    collectedTitle: "이 기능의 바탕이 된 세션, 커밋, PR",
    pinned: "고정됨",
    pinTitle: "사이드바에 고정",
    pinnedTitle: "사이드바에 고정됨",
    pinFailed: "고정 목록을 저장하지 못했어요.",
    workers: "워커",
    runs: "실행 기록",
    workersTitle: "이 기능에서 시작한 워커 기능",
    lead: "리드 {id}",
    leadTitle: "{id}의 워커 기능",
    files: "파일",
    filesTitle: "기능 파일 보기·편집 (⌘P)",
    cloud: "클라우드",
    cloudTitle: "이 기능을 클라우드 머신에서 실행",
    ports: "포트",
    portsTitle: "이 기능이 실행 중인 서버와 포트",
    stage: "단계",
    stageTitle: "스펙, 디자인, 빌드, 점검, 출시",
    panes: "오른쪽 창에 보이는 것",
    links: "링크",
    linksTitle: "이 기능에 연결된 PR, 이슈, 페이지",
    previewTitle: "기능을 실행한 미리보기",
    terminalTitle: "기능 폴더의 터미널",
    runsTitle: "이 기능의 에이전트 실행 기록, 시간과 비용",
  },
};

type PaneTitle = "previewTitle" | "browserTitle" | "deviceTitle" | "terminalTitle" | "filesTitle" | "runsTitle" | "workersTitle" | "portsTitle" | "cloudTitle";
type PaneIcon = "globe" | "pointer" | "phone" | "terminal" | "files" | "clock" | "agents" | "ports" | "cloud";

const PANES: { id: Tool; icon: PaneIcon; title: PaneTitle }[] = [
  { id: "preview", icon: "globe", title: "previewTitle" },
  { id: "browser", icon: "pointer", title: "browserTitle" },
  { id: "device", icon: "phone", title: "deviceTitle" },
  { id: "terminal", icon: "terminal", title: "terminalTitle" },
  { id: "files", icon: "files", title: "filesTitle" },
];

const MORE_PANES: { id: Tool; icon: PaneIcon; title: PaneTitle }[] = [
  { id: "runs", icon: "clock", title: "runsTitle" },
  { id: "workers", icon: "agents", title: "workersTitle" },
  { id: "ports", icon: "ports", title: "portsTitle" },
  { id: "cloud", icon: "cloud", title: "cloudTitle" },
];

const TABS: { id: Tab; stage: string }[] = [
  { id: "spec", stage: "spec" },
  { id: "design", stage: "design" },
  { id: "changes", stage: "build" },
  { id: "checks", stage: "qa" },
  { id: "ship", stage: "ship" },
];

/** Does the feature's next step: on the card, from ⌘⇧Enter and from ⌘K, also while a tool panel is open. */
function useNextStep(repo: string, f: FeatureView, onOpen: (t: Tab) => void) {
  const t = useT(text);
  const need = needOf(f);
  const sendFromChat = usePromptInsert((s) => s.send);
  const runsChecks = need?.tab === "checks" && need.kind === "decide";
  const suggested = useSuggestedChecks(repo, f.id);
  const runChecks = useRunChecks(repo, f.id);
  const approve = useApproveSpec(repo, f.id);
  const act = () => {
    if (!need) return;
    if (f.gate) {
      document.querySelector<HTMLElement>(`[data-gate="${f.id}"] button, [data-gate="${f.id}"] input`)?.focus();
      return;
    }
    onOpen(need.tab);
    if (need.approve) {
      if (!approve.isPending) void flushSpec(f.id).then(() => approve.mutate(), () => undefined);
    } else if (need.start) sendFromChat(f.id, t("buildMessage"));
    else if (need.chat) document.getElementById("composer")?.focus();
    else if (runsChecks && suggested.data && !runChecks.isPending) runChecks.mutate(suggested.data);
  };
  useCommandHandlers({ nextStep: act });
  return { act, busy: runChecks.isPending || approve.isPending, error: approve.error };
}

/** `line`: the same step as one compact line, for a view whose content takes the whole stage. */
function NextStep({ repo, f, active, next, attempts, line }: { repo: string; f: FeatureView; active: Tab; next: ReturnType<typeof useNextStep>; attempts: boolean; line?: boolean }) {
  const t = useT(text);
  const need = needOf(f);
  const go = useRoute((s) => s.go);
  const act = next.act;
  const working = f.last_run?.running || f.checks?.running || f.reviewing;
  const shipped = f.stages.find((s) => s.id === "ship")?.status === "done";
  const limited = !!f.paused && !working;
  const picking = attempts && !working && !limited;
  if (f.gate) return line ? null : <div className={styles.nextGate}><GateCard repo={repo} id={f.id} gate={f.gate} /></div>;
  if (!need && !working && !shipped && !limited && !picking) return null;
  const limitNote = f.stages.find((s) => s.id === "build")?.note || t("limitHit");
  const tone = limited || (need && !picking) ? (need?.kind === "failed" ? styles.nextBad : styles.nextYou) : picking ? styles.nextYou : shipped ? styles.nextOk : styles.nextWork;
  const title = limited ? (need?.text ?? limitNote) : picking ? t("pickAttempt") : need ? (need.step ?? need.text) : shipped ? t("shipped") : t("working", { agent: agentName(f.last_run?.agent ?? "claude_code") });
  const onTab = !!need && !need.chat && need.tab === active;
  const sub = limited
    ? t("subLimit")
    : picking
      ? active === "changes"
        ? t("subBelow")
        : null
      : need
        ? need.chat
          ? t("subChat")
          : null
        : shipped
          ? t("subDone")
          : t("subWorking");
  const kicker = need || limited || picking ? t("nextStep") : shipped ? t("done") : t("inProgress");
  return (
    <div className={`${line ? styles.nextLine : styles.next} ${tone}`} role="status">
      {line ? (
        <span className={styles.nextLineText} title={`${kicker} · ${title}`}>
          <span className={styles.nextKicker} aria-label={kicker} />
          <Truncate className={styles.nextLineTitle}>{title}</Truncate>
        </span>
      ) : (
        <span className={styles.nextText}>
          <span className={styles.nextKicker}>{kicker}</span>
          <span className={styles.nextTitle}>{title}</span>
          {sub && <span className={styles.nextSub}>{sub}</span>}
        </span>
      )}
      {!line && (limited || (need?.start && !picking)) && (
        <Button kind="ghost" onClick={() => document.getElementById("composer")?.focus()}>
          {t("writeInChat")}
        </Button>
      )}
      {limited && <HandoffButton repo={repo} feature={f} primary />}
      {need && !onTab && !limited && !picking && (
        <Button kind="primary" disabled={next.busy} onClick={act}>
          {need.action}
        </Button>
      )}
      {!need && shipped && !working && (
        <Button icon={<Icon name="plus" size={14} />} onClick={() => go({ name: "new" })}>
          {t("newFeature")}
        </Button>
      )}
    </div>
  );
}

const renderMarkdown: MarkdownRenderer = ({ source, path, open, image, scope }) => (
  <DocMarkdown
    source={source}
    ctx={{
      repo: scope,
      path,
      openDoc: (p) => open(p),
      scrollTo: (id) => document.getElementById(id)?.scrollIntoView({ block: "start" }),
      files: { image, open },
    }}
  />
);

function defaultTab(f: FeatureView): Tab {
  if (!f.spec_approved) return "spec";
  const status = (id: string) => f.stages.find((s) => s.id === id)?.status;
  const design = status("design");
  if (design === "needs_you" || design === "active" || design === "failed") return "design";
  const ship = status("ship");
  if (ship === "done" || ship === "needs_you") return "ship";
  const qa = status("qa");
  if (qa === "needs_you" || qa === "failed" || qa === "active") return "checks";
  return "changes";
}

/**
 * The tab a feature opens on. The one you last picked holds while the feature still waits on the same thing as then
 * (`*` holds always); once something new needs you, it opens there.
 */
function openingTab(f: FeatureView, stored: Tab | null, storedNeed: string | null): Tab {
  if (stored && (storedNeed === "*" || storedNeed === needMark(f))) return stored;
  return needOf(f)?.tab ?? stored ?? defaultTab(f);
}

/** What the feature waits on, as a mark that is the same in every language. */
function needMark(f: FeatureView): string {
  const need = needOf(f);
  return need ? `${need.kind}:${need.tab}:${f.asked?.at_ms ?? ""}` : "";
}

export function FeatureScreen({ repo, id }: { repo: RepoInfo; id: FeatureId }) {
  const t = useT(text);
  const feature = useFeature(repo.path, id);
  if (feature.error)
    return (
      <div className={styles.error}>
        <Notice>{feature.error.message}</Notice>
      </div>
    );
  if (!feature.data)
    return (
      <div className={styles.loading} role="status" aria-label={t("loading")}>
        <div className={styles.loadingChat}>
          <span className={styles.bone} />
          <span className={styles.bone} />
          <span className={styles.bone} />
        </div>
        <div className={styles.loadingStage}>
          <span className={styles.bone} />
          <span className={styles.bone} />
        </div>
      </div>
    );
  return <Workspace repo={repo} f={feature.data} />;
}

function Workspace({ repo, f }: { repo: RepoInfo; f: FeatureView }) {
  const built = f.files.filter((c) => !isDesignDraft(c.path)).length;
  const t = useT(text);
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const tabKey = `threadline.tab.${repo.path}.${f.id}`;
  const tabNeedKey = `threadline.tabNeed.${repo.path}.${f.id}`;
  const [active, setActiveState] = useState<Tab>(() => openingTab(f, localStorage.getItem(tabKey) as Tab | null, localStorage.getItem(tabNeedKey)));
  const setActive = (t: Tab) => {
    localStorage.setItem(tabKey, t);
    localStorage.setItem(tabNeedKey, needMark(f));
    setActiveState(t);
  };
  const [buildView, setBuildView] = useState<BuildView>("progress");
  const [tool, setToolState] = useState<Tool | null>(null);
  const side = useSessionSide(f.id);
  const closeSide = useSessionPanel((s) => s.close);
  const focus = useChatSplit((s) => s.focus);
  const setFocusState = useChatSplit((s) => s.setFocus);
  const setTool = (next: Tool | null) => {
    closeSide(f.id);
    setToolState(next);
    setFocusState(false);
  };
  const setTab = (t: Tab) => {
    setTool(null);
    setActive(t);
  };
  const shown = side ? null : tool;
  const agentBrowser = useAgentBrowser(repo.path, f.id).data;
  const driving = agentBrowser?.agent_active ?? false;
  const browserOpen = agentBrowser?.open ?? false;
  const onDevice = useDeviceDriven(repo.path, f.id).data ?? false;
  const openPorts = usePorts({ repo: repo.path, id: f.id }).data?.items.length ?? 0;
  const [wide, setWide] = useState(false);
  const browse = useBrowserRun(repo.path, f.id);
  const insertInChat = usePromptInsert((s) => s.insert);
  const openFromTerminal = {
    onOpenFile: (path: string, line: number | null) => {
      useFiles.getState().open(featureKey(repo.path, f.id), path, line ?? undefined);
      setTool("files");
    },
    onOpenUrl: (url: string) => {
      if (!isLocalUrl(url)) {
        void openUrl(url).catch(() => undefined);
        return;
      }
      browse.mutate({ cmd: "open", url });
      setTool("browser");
    },
    onToChat: (picked: string) => {
      const fence = picked.includes("```") ? "~~~~" : "```";
      insertInChat(f.id, `${fence}\n${picked.replace(/\s+$/, "")}\n${fence}\n`);
      setWide(false);
      requestAnimationFrame(() => document.getElementById("composer")?.focus());
    },
  };
  const [designEditing, setDesignEditing] = useState(false);
  const setFocus = (on: boolean) => {
    setFocusState(on);
    if (on) setWide(false);
  };
  const chatRef = useRef<HTMLElement>(null);
  const toolRef = useRef<HTMLDivElement>(null);
  const focusTerminal = () =>
    requestAnimationFrame(() =>
      requestAnimationFrame(() => {
        const box = toolRef.current;
        (box?.querySelector<HTMLElement>("textarea, input, [contenteditable='true']") ?? box)?.focus();
      }),
    );
  const cycle = (step: number) => {
    const at = TABS.findIndex((tab) => tab.id === active);
    setTab(TABS[(at + step + TABS.length) % TABS.length]!.id);
  };
  const next = useNextStep(repo.path, f, setTab);
  useEffect(
    () =>
      useQuickRun.subscribe((s) => {
        if (s.pending?.feature !== f.id) return;
        closeSide(f.id);
        setToolState("terminal");
        setFocusState(false);
      }),
    [f.id, closeSide, setFocusState],
  );
  useCommandHandlers({
    quickOpen: () => {
      setTool("files");
      useFiles.getState().showQuickOpen(featureKey(repo.path, f.id));
    },
    annotate: () => {
      const notes = useAnnotate.getState();
      if (shown === "preview" || shown === "browser") notes.toggle(f.id);
      else {
        setTool(browserOpen ? "browser" : "preview");
        notes.set(f.id, true);
      }
    },
    chatFocus: () => setFocus(!focus),
    ports: () => setTool(tool === "ports" ? null : "ports"),
    nextTab: () => cycle(1),
    prevTab: () => cycle(-1),
    toggleTerminal: () => {
      const open = tool !== "terminal";
      setTool(open ? "terminal" : null);
      if (open) focusTerminal();
    },
    chatTerminal: () => {
      if (chatRef.current?.contains(document.activeElement)) {
        setTool("terminal");
        focusTerminal();
      } else {
        setWide(false);
        requestAnimationFrame(() => document.getElementById("composer")?.focus());
      }
    },
  });
  const sideOpen = !!side;
  useLayoutEffect(() => {
    toolRef.current?.scrollTo(0, 0);
  }, [active, shown, sideOpen]);
  const reviewing = !shown && !side && active === "changes";
  const editingDesign = designEditing && !shown && !side && active === "design";
  const chatHidden = wide && (reviewing || (!shown && !side && (active === "spec" || active === "design")));
  const openSetup = useSetupDialog((s) => s.setOpen);
  const muted = useNotifyPrefs((s) => s.muted.includes(muteKey(repo.path, f.id)));
  const toggleMute = useNotifyPrefs((s) => s.toggleMute);
  const pins = usePins(repo.path);
  const pinned = pins.isPinned(f.id);
  const markRead = useInbox((s) => s.markRead);
  const go = useRoute((s) => s.go);
  const lead = f.parent;
  const need = needOf(f);
  const needText = need?.text;
  useEffect(() => {
    if (need) markRead(repo.path, f, need);
    // eslint-disable-next-line react-hooks/exhaustive-deps -- need is rebuilt each render; its text and ask time say when it changed
  }, [repo.path, f.id, needText, f.asked?.at_ms]);
  const [moreOpen, setMoreOpen] = useState(false);
  const [linksOpen, setLinksOpen] = useState(false);
  const moreButton = useRef<HTMLButtonElement>(null);
  const closeLinks = useCallback(() => {
    setLinksOpen(false);
    moreButton.current?.focus();
  }, []);
  const links = linksOf(f).length;
  const [tryMany, setTryMany] = useState(false);
  const [handingOff, setHandingOff] = useState(false);
  const attemptsOpen = useOpenAttempts(repo.path, f.id);
  const canTryMany = f.spec_approved && !f.parent && !f.last_run?.running;
  const moreRef = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!moreOpen) return;
    const away = (e: MouseEvent) => {
      if (!moreRef.current?.contains(e.target as Node)) setMoreOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMoreOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [moreOpen]);
  const requested = useGuide((s) => s.tab);
  const [seen, setSeen] = useState(requested?.at ?? 0);
  if (requested && requested.at !== seen) {
    setSeen(requested.at);
    setTab(requested.name);
  }

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("features"), to: { name: "features" } }, { label: `${f.id} · ${f.title}` }]}
        right={
          <span className={styles.tools}>
            {f.issue && (
              <IssueBadge
                repo={repo.path}
                issueKey={f.issue.key}
                fallback={
                  <Button kind="ghost" title={f.issue.title} onClick={() => void openUrl(f.issue!.url)}>
                    {f.issue.key}
                  </Button>
                }
              />
            )}
            {lead && (
              <Button kind="ghost" title={t("leadTitle", { id: lead })} icon={<Icon name="branch" size={14} />} onClick={() => go({ name: "workers", id: lead })}>
                {t("lead", { id: lead })}
              </Button>
            )}
            {!f.parent && (f.workers.length > 0 || shown === "workers") && (
              <button className={styles.chip} title={t("workersTitle")} aria-pressed={shown === "workers"} onClick={() => setTool(shown === "workers" ? null : "workers")}>
                <Icon name="agents" size={12} />
                {t("workers")}
                {f.workers.length > 0 && <span className={styles.chipCount}>{f.workers.length}</span>}
              </button>
            )}
            {(openPorts > 0 || shown === "ports") && (
              <button className={styles.chip} title={t("portsTitle")} aria-pressed={shown === "ports"} onClick={() => setTool(shown === "ports" ? null : "ports")}>
                <Icon name="ports" size={12} />
                {t("ports")}
                {openPorts > 0 && <span className={styles.chipCount}>{openPorts}</span>}
              </button>
            )}
            <span className={styles.panes} role="group" aria-label={t("panes")}>
              <button className={styles.pane} aria-pressed={!shown && !side} title={t("stageTitle")} onClick={() => setTool(null)}>
                <Icon name="features" size={14} />
                <span className={styles.paneLabel}>{t("stage")}</span>
              </button>
              {PANES.map((p) => {
                const busy = p.id === "browser" ? driving : p.id === "device" ? onDevice : false;
                const busyLabel = p.id === "browser" ? t("agentDriving") : t("agentOnDevice");
                return (
                  <button key={p.id} className={styles.pane} aria-pressed={shown === p.id} title={busy ? busyLabel : t(p.title)} onClick={() => setTool(shown === p.id ? null : p.id)}>
                    <Icon name={p.icon} size={14} />
                    <span className={styles.paneLabel}>{t(p.id)}</span>
                    {busy && <span className={styles.driving} aria-label={busyLabel} />}
                  </button>
                );
              })}
            </span>
            <OpenInButton repo={repo.path} id={f.id} labelClassName={styles.openLabel} />
            <span className={styles.more} ref={moreRef}>
              <Button ref={moreButton} kind="ghost" className={styles.moreButton} aria-label={t("more")} title={t("more")} aria-haspopup="menu" aria-expanded={moreOpen} icon={<Icon name="more" size={14} />} onClick={() => (setLinksOpen(false), setMoreOpen(!moreOpen))} />
              {linksOpen && <LinksPanel repo={repo.path} feature={f} onClose={closeLinks} />}
              {moreOpen && (
                <span className={styles.moreMenu} role="menu" aria-label={t("more")}>
                  <button
                    role="menuitem"
                    className={styles.moreItem}
                    title={t("linksTitle")}
                    onClick={() => {
                      setMoreOpen(false);
                      setLinksOpen(true);
                    }}
                  >
                    <Icon name="bookmark" size={14} />
                    <span className={styles.moreLabel}>{t("links")}</span>
                    {links > 0 && <span className={styles.moreCount}>{links}</span>}
                  </button>
                  {MORE_PANES.filter((p) => p.id !== "workers" || !f.parent).map((p) => {
                    const n = p.id === "workers" ? f.workers.length : p.id === "ports" ? openPorts : 0;
                    return (
                      <button
                        key={p.id}
                        role="menuitemcheckbox"
                        aria-checked={shown === p.id}
                        className={styles.moreItem}
                        title={t(p.title)}
                        onClick={() => {
                          setTool(shown === p.id ? null : p.id);
                          setMoreOpen(false);
                        }}
                      >
                        <Icon name={p.icon} size={14} />
                        <span className={styles.moreLabel}>{t(p.id)}</span>
                        {n > 0 && <span className={styles.moreCount}>{n}</span>}
                        {shown === p.id && <Icon name="check" size={12} />}
                      </button>
                    );
                  })}
                  <span className={styles.moreRule} role="separator" />
                  {f.spec_approved && (
                    <button
                      role="menuitem"
                      className={styles.moreItem}
                      title={t("handOffTitle")}
                      onClick={() => {
                        setHandingOff(true);
                        setMoreOpen(false);
                      }}
                    >
                      <Icon name="reply" size={14} />
                      <span className={styles.moreLabel}>{t("handOff")}</span>
                    </button>
                  )}
                  {canTryMany && (
                    <button
                      role="menuitem"
                      className={styles.moreItem}
                      title={t("tryManyTitle")}
                      onClick={() => {
                        setTryMany(true);
                        setMoreOpen(false);
                      }}
                    >
                      <Icon name="stack" size={14} />
                      <span className={styles.moreLabel}>{t("tryMany")}</span>
                    </button>
                  )}
                  {f.adopted_thread && (
                    <button
                      role="menuitem"
                      className={styles.moreItem}
                      title={t("collectedTitle")}
                      onClick={() => {
                        setMoreOpen(false);
                        if (f.adopted_thread) go({ name: "thread", id: f.adopted_thread });
                      }}
                    >
                      <Icon name="stack" size={14} />
                      <span className={styles.moreLabel}>{t("collected")}</span>
                    </button>
                  )}
                  {(f.spec_approved || canTryMany || f.adopted_thread) && <span className={styles.moreRule} role="separator" />}
                  <button
                    role="menuitemcheckbox"
                    aria-checked={pinned}
                    className={styles.moreItem}
                    title={pinned ? t("pinnedTitle") : t("pinTitle")}
                    onClick={() => {
                      pins.toggle(f.id);
                      setMoreOpen(false);
                    }}
                  >
                    <Icon name="pin" size={14} />
                    <span className={styles.moreLabel}>{pinned ? t("pinned") : t("pin")}</span>
                    {pinned && <Icon name="check" size={12} />}
                  </button>
                  <button
                    role="menuitemcheckbox"
                    aria-checked={muted}
                    className={styles.moreItem}
                    title={muted ? t("mutedTitle") : t("muteTitle")}
                    onClick={() => {
                      toggleMute(muteKey(repo.path, f.id));
                      setMoreOpen(false);
                    }}
                  >
                    <Icon name={muted ? "bellOff" : "bell"} size={14} />
                    <span className={styles.moreLabel}>{muted ? t("muted") : t("mute")}</span>
                    {muted && <Icon name="check" size={12} />}
                  </button>
                </span>
              )}
            </span>
          </span>
        }
      />
      {tryMany && <StartAttempts repo={repo.path} lead={f.id} onClose={() => setTryMany(false)} onStarted={() => setTab("changes")} />}
      {handingOff && <HandoffDialog repo={repo.path} feature={f} onClose={() => setHandingOff(false)} />}
      {pins.error && (
        <div className={styles.pinError}>
          <Notice onDismiss={() => pins.reset()}>{t("pinFailed")}</Notice>
        </div>
      )}
      <div className={styles.body} data-focus={focus && !chatHidden ? "" : undefined}>
        <section ref={chatRef} id="feature-chat" className={chatHidden ? styles.chatHidden : styles.chat} aria-label={t("chat")}>
          <ChatColumn
            repo={repo.path}
            feature={f}
            agents={agents.data ?? []}
            openSpec={active === "spec" && !shown ? undefined : () => setTab("spec")}
            locked={
              <>
                <span>{t("locked")}</span>
                {active !== "spec" && (
                  <span>
                    <Button onClick={() => setTab("spec")}>{t("openSpec")}</Button>
                  </span>
                )}
              </>
            }
          />
        </section>
        {!chatHidden && <ChatDivider chatId="feature-chat" onFocus={setFocus} />}
        <section className={styles.side} aria-label={t("details")}>
          {!shown && (
            <div
              className={styles.steps}
              role="tablist"
              aria-label={t("stages")}
              onKeyDown={(e) => {
                const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
                if (!step) return;
                e.preventDefault();
                const at = TABS.findIndex((tab) => tab.id === active);
                const to = TABS[(at + step + TABS.length) % TABS.length]!.id;
                setTab(to);
                e.currentTarget.querySelector<HTMLElement>(`[data-tab="${to}"]`)?.focus();
              }}
            >
              {TABS.map((tab, i) => {
                const stage = f.stages.find((s) => s.id === tab.stage);
                const status = stage?.status ?? "waiting";
                const on = !side && active === tab.id;
                return (
                  <button key={tab.id} role="tab" data-tab={tab.id} aria-selected={on} tabIndex={active === tab.id ? 0 : -1} title={`${t(tab.id)} · ${stage?.note || t("waiting")}`} className={`${styles.step} ${on ? styles.stepOn : ""}`} onClick={() => setTab(tab.id)}>
                    <span className={`${styles.stepMark} ${styles[`mark_${status}`] ?? ""}`}>
                      {status === "done" ? <Icon name="check" size={12} /> : status === "failed" ? <Icon name="x" size={12} /> : status === "skipped" ? "–" : i + 1}
                    </span>
                    <span className={styles.stepText}>
                      <span className={styles.stepLabel}>
                        <span className={styles.stepName}>{t(tab.id)}</span>
                        {tab.id === "changes" && built > 0 && <span className={styles.count}>{built}</span>}
                      </span>
                      <span className={styles.stepNote}>{stage?.note || t("waiting")}</span>
                    </span>
                  </button>
                );
              })}
            </div>
          )}
          {(() => {
            const diffing = reviewing && !attemptsOpen && buildView === "review" && !!f.last_run && f.build_started && f.files.length > 0 && !f.gate;
            const fill = diffing || editingDesign;
            const head = (
              <div className={styles.sideHead}>
                {shown !== "cloud" && !side && !editingDesign && <CloudBar repo={repo.path} feature={f} />}
                {!shown && !side && !editingDesign && <NextStep repo={repo.path} f={f} active={active} next={next} attempts={attemptsOpen} />}
                {next.error && <Notice>{next.error.message}</Notice>}
                {!shown && !side && !editingDesign && <BehindBar repo={repo.path} feature={f} />}
              </div>
            );
            return (
              <>
                <div ref={toolRef} tabIndex={-1} className={fill ? styles.sideBodyFill : styles.sideBody} role="tabpanel">
                  {!diffing && head}
            {side && <SessionSide repo={repo.path} feature={f} />}
            {shown === "preview" && <PreviewPanel repo={repo.path} feature={f} onSetup={() => openSetup(true)} />}
            {shown === "browser" && <AgentBrowserPanel repo={repo.path} feature={f} onSetup={() => openSetup(true)} />}
            {shown === "device" && <DevicePanel repo={repo.path} feature={f} />}
            {shown === "terminal" && <TerminalPanel repo={repo.path} feature={f} {...openFromTerminal} />}
            {shown === "ports" && <PortsPanel repo={repo.path} feature={f} onBrowser={() => setTool("browser")} />}
            {shown === "cloud" && <CloudPanel repo={repo.path} feature={f} onClose={() => setTool(null)} />}
            {shown === "workers" && <WorkersScreen repo={repo} id={f.id} embedded />}
            {shown === "runs" && <RunHistory repo={repo.path} feature={f} onChecks={() => setTab("checks")} />}
            {shown === "files" && <FilesPanel repo={repo.path} repoName={repo.name} feature={f} renderMarkdown={renderMarkdown} />}
            {!shown && !side && active === "spec" && <RepoStrip repoName={repo.name} feature={f} />}
            {!shown && !side && active === "spec" && <SpecPanel key={`${f.id}-${f.spec_approved}`} repo={repo.path} feature={f} wide={wide} onWide={setWide} />}
            {!shown && !side && active === "design" && <DesignPanel repo={repo.path} feature={f} wide={wide} onWide={setWide} onEditing={setDesignEditing} />}
            {reviewing && !diffing && (
              <div className={styles.linkedSlot}>
                <LinkedRepos repo={repo.path} repoName={repo.name} feature={f} />
              </div>
            )}
            {reviewing && attemptsOpen && (
              <div className={styles.attemptsSlot}>
                <AttemptsPanel repo={repo.path} lead={f.id} />
              </div>
            )}
            {reviewing && !attemptsOpen && (
              <ChangesPanel
                repo={repo.path}
                feature={f}
                wide={wide}
                onWide={setWide}
                view={buildView}
                onView={setBuildView}
                fill={diffing}
                next={diffing ? <NextStep repo={repo.path} f={f} active={active} next={next} attempts={attemptsOpen} line /> : undefined}
                extra={
                  canTryMany ? (
                    <Button kind={f.last_run ? "ghost" : "secondary"} title={t("tryManyTitle")} icon={<Icon name="stack" size={14} />} onClick={() => setTryMany(true)}>
                      {t("tryMany")}
                    </Button>
                  ) : undefined
                }
              />
            )}
            {!shown && !side && active === "checks" && <ChecksPanel key={f.id} repo={repo.path} feature={f} />}
            {!shown && !side && active === "ship" && <LinkedRepos repo={repo.path} repoName={repo.name} feature={f} ship />}
            {!shown && !side && active === "ship" && <ShipPanel repo={repo.path} feature={f} />}
                </div>
              </>
            );
          })()}
        </section>
      </div>
    </>
  );
}
