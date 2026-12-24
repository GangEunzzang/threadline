import type { Dict } from "./i18n";
import type { Blocker } from "./update";

const REPO = "https://github.com/GangEunzzang/threadline";

export const releaseUrl = (version: string) => `${REPO}/releases/tag/v${version}`;
export const compareUrl = (from: string) => `${REPO}/compare/${from}...main`;

export const updateText: Dict<
  | "updates" | "pillAvailable" | "pillSource" | "pillWaitingOne" | "pillWaiting" | "pillDownloading" | "pillBuilding" | "pillRestarting" | "pillReady" | "pillError"
  | "readyTitle" | "now" | "stable" | "beta" | "sourceTitle" | "sourceNow" | "later" | "restartToUpdate" | "buildRestart"
  | "waitTitleOne" | "waitTitle" | "waitMeta" | "notThisTime" | "downloadTitle" | "buildTitle" | "buildMeta"
  | "restartTitle" | "restartMeta" | "restart" | "restarting"
  | "errorTitle" | "errorMeta" | "dirtyTitle" | "dirtyMeta" | "branchTitle" | "branchMeta" | "buildFailTitle" | "buildFailMeta" | "close" | "retry"
  | "upToDate" | "sourceUpToDate" | "current" | "checked" | "neverChecked" | "whatsNew" | "changes" | "checkNow" | "checking"
  | "mode" | "modeMeta" | "auto" | "ask" | "off" | "channel" | "channelMeta" | "sourceRow" | "sourceRowMeta" | "sourceBuildOne" | "sourceBuild"
> = {
  en: {
    updates: "Updates",
    pillAvailable: "Update {version}",
    pillSource: "{n} new commits on main",
    pillWaitingOne: "Updating after {n} job",
    pillWaiting: "Updating after {n} jobs",
    pillDownloading: "Downloading",
    pillBuilding: "Building update",
    pillRestarting: "Restarting…",
    pillReady: "Restart to update",
    pillError: "Update failed · Details",
    readyTitle: "{version} is ready",
    now: "You're on {version} · {channel}",
    stable: "Stable",
    beta: "Beta",
    sourceTitle: "{n} new commits on main",
    sourceNow: "Built from {sha}",
    later: "Later",
    restartToUpdate: "Restart to update",
    buildRestart: "Build and restart",
    waitTitleOne: "Updating after {n} job finishes",
    waitTitle: "Updating after {n} jobs finish",
    waitMeta: "Your work won't be cut off.",
    notThisTime: "Not this time",
    downloadTitle: "Downloading {version} · {percent}%",
    buildTitle: "Building the new version",
    buildMeta: "This takes a few minutes, then Threadline restarts.",
    restartTitle: "Restart to finish updating",
    restartMeta: "{version} · Threadline reopens where you left off.",
    restart: "Restart",
    restarting: "Restarting with the new version…",
    errorTitle: "Couldn't download the update",
    errorMeta: "Check your connection. You're still on the current version.",
    dirtyTitle: "The source folder has uncommitted changes",
    dirtyMeta: "So it wasn't updated. Commit or stash them, then try again.",
    branchTitle: "The source folder isn't on main",
    branchMeta: "Other branches are left alone. Switch to main, then try again.",
    buildFailTitle: "The new version didn't build",
    buildFailMeta: "You're still on the current version.",
    close: "Close",
    retry: "Try again",
    upToDate: "You're up to date · {version}",
    sourceUpToDate: "Up to date with main · {version}",
    current: "Threadline {version}",
    checked: "Checked {when}",
    neverChecked: "Not checked yet",
    whatsNew: "What's new",
    changes: "See changes",
    checkNow: "Check now",
    checking: "Checking…",
    mode: "Install updates",
    modeMeta: "Even on Automatic, it waits for running work to finish.",
    auto: "Automatically",
    ask: "Ask first",
    off: "Off",
    channel: "Version track",
    channelMeta: "Beta gets new features before Stable.",
    sourceRow: "Built from source",
    sourceBuildOne: "Threadline {version} + {n} commit",
    sourceBuild: "Threadline {version} + {n} commits",
    sourceRowMeta: "Follows main in this folder instead of releases. Uncommitted changes are never touched.",
  },
  ko: {
    updates: "업데이트",
    pillAvailable: "업데이트 {version}",
    pillSource: "main 새 커밋 {n}개",
    pillWaitingOne: "작업 {n}개 끝나면 업데이트",
    pillWaiting: "작업 {n}개 끝나면 업데이트",
    pillDownloading: "받는 중",
    pillBuilding: "새 버전 만드는 중",
    pillRestarting: "다시 시작하는 중…",
    pillReady: "다시 시작해서 업데이트",
    pillError: "업데이트 실패 · 자세히",
    readyTitle: "{version} 업데이트가 준비됐어요",
    now: "지금 {version} · {channel}",
    stable: "안정판",
    beta: "베타",
    sourceTitle: "main에 새 커밋 {n}개가 있어요",
    sourceNow: "지금 빌드 {sha}",
    later: "나중에",
    restartToUpdate: "다시 시작해서 업데이트",
    buildRestart: "빌드하고 다시 시작",
    waitTitleOne: "작업 {n}개가 끝나면 업데이트해요",
    waitTitle: "작업 {n}개가 끝나면 업데이트해요",
    waitMeta: "하던 일은 끊기지 않아요.",
    notThisTime: "이번엔 안 함",
    downloadTitle: "{version} 받는 중 · {percent}%",
    buildTitle: "새 버전을 만드는 중이에요",
    buildMeta: "몇 분 걸려요. 끝나면 다시 시작해요.",
    restartTitle: "다시 시작하면 새 버전이 적용돼요",
    restartMeta: "{version} · 보던 화면으로 다시 열려요.",
    restart: "다시 시작",
    restarting: "새 버전으로 다시 여는 중이에요…",
    errorTitle: "업데이트를 받지 못했어요",
    errorMeta: "인터넷 연결을 확인해 주세요. 지금 버전은 그대로 써요.",
    dirtyTitle: "소스 폴더에 저장 안 한 변경이 있어요",
    dirtyMeta: "그래서 업데이트하지 않았어요. 커밋하거나 치운 뒤 다시 시도해 주세요.",
    branchTitle: "소스 폴더가 main이 아니에요",
    branchMeta: "다른 브랜치는 건드리지 않아요. main으로 바꾼 뒤 다시 시도해 주세요.",
    buildFailTitle: "새 버전을 만들지 못했어요",
    buildFailMeta: "지금 버전은 그대로 써요.",
    close: "닫기",
    retry: "다시 시도",
    upToDate: "최신 버전이에요 · {version}",
    sourceUpToDate: "main과 같아요 · {version}",
    current: "Threadline {version}",
    checked: "{when} 확인",
    neverChecked: "아직 확인 안 함",
    whatsNew: "새 기능 보기",
    changes: "바뀐 것 보기",
    checkNow: "지금 확인",
    checking: "확인하는 중…",
    mode: "설치 방법",
    modeMeta: "자동이어도 돌고 있는 작업이 끝날 때까지 기다려요.",
    auto: "자동",
    ask: "먼저 묻기",
    off: "끄기",
    channel: "받을 버전",
    channelMeta: "베타는 새 기능을 안정판보다 먼저 받아요.",
    sourceRow: "소스에서 빌드한 앱",
    sourceBuildOne: "Threadline {version} + 커밋 {n}개",
    sourceBuild: "Threadline {version} + 커밋 {n}개",
    sourceRowMeta: "릴리스 대신 이 폴더의 main을 따라가요. 저장 안 한 변경이 있으면 건드리지 않아요.",
  },
};

type Key = keyof (typeof updateText)["en"];

/** The title and explanation for a failed update; `other` errors read as a download problem. */
export function errorKeys(blocker: Blocker | null): [Key, Key] {
  switch (blocker?.kind) {
    case "dirty":
      return ["dirtyTitle", "dirtyMeta"];
    case "branch":
      return ["branchTitle", "branchMeta"];
    case "build":
      return ["buildFailTitle", "buildFailMeta"];
    default:
      return ["errorTitle", "errorMeta"];
  }
}
