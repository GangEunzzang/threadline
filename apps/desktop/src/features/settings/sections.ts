import type { IconName } from "@threadline/ui";
import type { Lang } from "../../shared/i18n";
import type { SettingsSection } from "../../shared/route";

export type SectionGroup = "general" | "mac" | "agents" | "connect" | "repo" | "app";

type Words = Record<Lang, string>;

export type SectionDef = {
  id: SettingsSection;
  group: SectionGroup;
  icon: IconName;
  title: Words;
  /** One muted line under the page's title. */
  sub: Words;
  /** The names of the settings on the page, as written on it: what the search field looks through. */
  settings: Record<Lang, string[]>;
};

export const GROUPS: { id: SectionGroup; title: Words }[] = [
  { id: "general", title: { en: "General", ko: "일반" } },
  { id: "mac", title: { en: "This Mac", ko: "이 Mac" } },
  { id: "agents", title: { en: "Agents", ko: "에이전트" } },
  { id: "connect", title: { en: "Connections", ko: "연결" } },
  { id: "repo", title: { en: "Repository", ko: "저장소" } },
  { id: "app", title: { en: "Threadline", ko: "Threadline" } },
];

export const SECTIONS: SectionDef[] = [
  {
    id: "general",
    group: "general",
    icon: "type",
    title: { en: "General", ko: "일반" },
    sub: { en: "Language and keys.", ko: "언어와 단축키" },
    settings: { en: ["Language", "Keyboard shortcuts"], ko: ["언어", "키보드 단축키"] },
  },
  {
    id: "appearance",
    group: "general",
    icon: "sun",
    title: { en: "Appearance", ko: "모양" },
    sub: { en: "Theme and terminal text.", ko: "테마와 터미널 글자" },
    settings: { en: ["Theme", "Import theme", "Terminal text size", "Terminal drawing"], ko: ["테마", "테마 가져오기", "터미널 글자 크기", "터미널 그리기"] },
  },
  {
    id: "notifications",
    group: "general",
    icon: "bell",
    title: { en: "Notifications", ko: "알림" },
    sub: { en: "What reaches you, when and where.", ko: "무엇을 언제 어디로 알릴지" },
    settings: {
      en: ["Notify me while I’m in another app", "When Threadline is closed", "Play a sound", "Show in the menu bar", "What to notify about", "Quiet hours", "Pause notifications", "Group notifications", "Morning brief", "Discord", "Slack"],
      ko: ["다른 앱을 쓰는 중에도 알려 주기", "Threadline을 닫았을 때도", "소리 내기", "메뉴 막대에 표시", "알림 받을 때", "방해 금지 시간", "알림 잠시 멈추기", "알림 묶기", "아침 브리핑", "Discord", "Slack"],
    },
  },
  {
    id: "voice",
    group: "general",
    icon: "mic",
    title: { en: "Voice", ko: "음성" },
    sub: { en: "Dictation in chat.", ko: "채팅 받아쓰기" },
    settings: { en: ["Dictation in chat", "Dictation language", "Send when released", "Microphone"], ko: ["채팅에서 받아쓰기", "받아쓰기 언어", "손을 떼면 바로 보내기", "마이크"] },
  },
  {
    id: "mac",
    group: "mac",
    icon: "gauge",
    title: { en: "This Mac", ko: "이 Mac" },
    sub: { en: "The background service, sleep, memory and the command line tool.", ko: "백그라운드 서비스, 잠자기, 메모리, 명령줄 도구" },
    settings: {
      en: ["Start the background service at login", "Keep the Mac awake", "Open feature folders in", "Agents at once", "Put idle agents to sleep", "Memory", "Command line"],
      ko: ["로그인 시 백그라운드 서비스 시작", "잠자기 방지", "기능 폴더를 열 앱", "동시 작업 에이전트 수", "쉬는 에이전트 절전", "메모리", "명령줄"],
    },
  },
  {
    id: "devices",
    group: "mac",
    icon: "phone",
    title: { en: "Phone and other computers", ko: "휴대폰과 다른 컴퓨터" },
    sub: { en: "Follow work from your phone, and run agents on another machine.", ko: "휴대폰에서 진행 확인, 다른 컴퓨터에서 에이전트 실행" },
    settings: { en: ["Phone", "Pair a phone", "Paired devices", "Remote hosts", "Add host"], ko: ["휴대폰", "휴대폰 연결", "연결된 기기", "원격 호스트", "호스트 추가"] },
  },
  {
    id: "usage",
    group: "mac",
    icon: "clock",
    title: { en: "Usage", ko: "사용량" },
    sub: { en: "Agent runs, time, tokens and cost per repository and week.", ko: "저장소와 주별 에이전트 실행, 시간, 토큰, 비용" },
    settings: { en: ["Runs", "Tokens", "Cost", "Prices"], ko: ["실행", "토큰", "비용", "가격표"] },
  },
  {
    id: "agents",
    group: "agents",
    icon: "agents",
    title: { en: "Agents", ko: "에이전트" },
    sub: { en: "Which agents run here and what new chats may do.", ko: "이 Mac에서 쓰는 에이전트와 새 대화의 기본값" },
    settings: {
      en: ["New chats can run commands", "Default agent, checks, preview and folder setup", "Tools for agents", "Agent programs", "Add another agent", "Update agent"],
      ko: ["새 대화에서 명령 실행 허용", "기본 에이전트·점검·미리보기·폴더 준비", "에이전트 도구", "에이전트 프로그램", "다른 에이전트 추가", "에이전트 업데이트"],
    },
  },
  {
    id: "accounts",
    group: "agents",
    icon: "lock",
    title: { en: "Accounts", ko: "계정" },
    sub: { en: "The accounts agents sign in with, and their limits.", ko: "에이전트가 로그인하는 계정과 사용 한도" },
    settings: { en: ["Sign in to an account", "Switch account", "Rate limits"], ko: ["계정 로그인", "계정 전환", "사용 한도"] },
  },
  {
    id: "agent-tools",
    group: "agents",
    icon: "box",
    title: { en: "What agents can use", ko: "에이전트가 쓸 수 있는 것" },
    sub: { en: "Your own agent settings, MCP servers, skills, allowed commands and plugins.", ko: "내 에이전트 설정, MCP 서버, 스킬, 허용한 명령, 플러그인" },
    settings: {
      en: ["My Claude Code settings", "Use all my MCP servers without asking", "MCP servers", "Skills", "My Codex settings", "Always allowed commands", "Plugins"],
      ko: ["내 Claude Code 설정", "내 MCP 서버 전부 묻지 않고 허용", "MCP 서버", "스킬", "내 Codex 설정", "항상 허용한 명령", "플러그인"],
    },
  },
  {
    id: "agent-links",
    group: "agents",
    icon: "globe",
    title: { en: "Agents outside Threadline", ko: "Threadline 밖의 에이전트" },
    sub: { en: "Let other AI tools drive Threadline, and show agents you start yourself.", ko: "다른 AI 도구에서 Threadline 쓰기, 직접 실행한 에이전트 보기" },
    settings: {
      en: ["AI agents", "Claude Code", "Codex", "Cursor", "Claude Desktop", "Gemini CLI", "VS Code", "Windsurf", "Agent hooks"],
      ko: ["AI 에이전트", "Claude Code", "Codex", "Cursor", "Claude Desktop", "Gemini CLI", "VS Code", "Windsurf", "에이전트 훅"],
    },
  },
  {
    id: "git",
    group: "connect",
    icon: "branch",
    title: { en: "Git hosts", ko: "Git 호스트" },
    sub: { en: "Where pull requests are opened.", ko: "PR을 여는 곳" },
    settings: { en: ["GitHub", "GitLab", "Bitbucket", "Azure DevOps", "Gitea"], ko: ["GitHub", "GitLab", "Bitbucket", "Azure DevOps", "Gitea"] },
  },
  {
    id: "issues",
    group: "connect",
    icon: "issue",
    title: { en: "Issues", ko: "이슈" },
    sub: { en: "Start features from your tracker’s issues.", ko: "이슈 트래커의 이슈로 기능 시작" },
    settings: { en: ["Linear", "Jira", "GitHub Issues"], ko: ["Linear", "Jira", "GitHub Issues"] },
  },
  {
    id: "notion",
    group: "connect",
    icon: "docs",
    title: { en: "Notion", ko: "Notion" },
    sub: { en: "", ko: "" },
    settings: { en: ["Workspace", "Pages to read", "Publish to Notion"], ko: ["워크스페이스", "읽을 문서", "Notion에 게시"] },
  },
  {
    id: "confluence",
    group: "connect",
    icon: "files",
    title: { en: "Confluence", ko: "Confluence" },
    sub: { en: "", ko: "" },
    settings: { en: ["Site", "Spaces and pages to read"], ko: ["사이트", "읽을 스페이스와 페이지"] },
  },
  {
    id: "bots",
    group: "connect",
    icon: "comment",
    title: { en: "Bots", ko: "봇" },
    sub: { en: "Start and follow features from Slack, GitHub and Linear.", ko: "Slack, GitHub, Linear에서 기능 시작과 진행 확인" },
    settings: { en: ["Slack bot", "GitHub bot", "Linear bot"], ko: ["Slack 봇", "GitHub 봇", "Linear 봇"] },
  },
  {
    id: "repo-work",
    group: "repo",
    icon: "stack",
    title: { en: "Work in this repository", ko: "이 저장소의 작업" },
    sub: { en: "Projects, work done outside Threadline and pull request checks.", ko: "프로젝트, Threadline 밖에서 한 작업, PR 점검" },
    settings: {
      en: ["Projects", "New project", "Collect work done outside Threadline", "Watch the checks of my open pull requests"],
      ko: ["프로젝트", "새 프로젝트", "Threadline 밖에서 한 작업 모으기", "내 열린 PR의 점검 지켜보기"],
    },
  },
  {
    id: "repo-storage",
    group: "repo",
    icon: "folder",
    title: { en: "Folders and storage", ko: "폴더와 저장 공간" },
    sub: { en: "Feature folders, run recordings and what runs before a map run.", ko: "기능 폴더, 실행 녹화, 지도 실행 전 준비" },
    settings: { en: ["Feature folders", "Remove shipped folders", "Run storage", "Clean up now", "Before map runs"], ko: ["기능 폴더", "출시된 폴더 지우기", "실행 저장 공간", "지금 정리", "지도 실행 전"] },
  },
  {
    id: "privacy",
    group: "app",
    icon: "eyes",
    title: { en: "Privacy", ko: "개인정보" },
    sub: { en: "What leaves this Mac.", ko: "이 Mac 밖으로 나가는 것" },
    settings: { en: ["Usage data"], ko: ["사용 데이터"] },
  },
  {
    id: "diagnostics",
    group: "app",
    icon: "alert",
    title: { en: "Diagnostics", ko: "진단" },
    sub: { en: "Crashes, errors and freezes recorded on this Mac.", ko: "이 Mac에 기록된 크래시, 오류, 멈춤" },
    settings: { en: ["Crash reports", "Clear all"], ko: ["크래시 보고", "모두 지우기"] },
  },
  {
    id: "updates",
    group: "app",
    icon: "reload",
    title: { en: "Updates", ko: "업데이트" },
    sub: { en: "The version you run and how new ones install.", ko: "지금 버전과 새 버전 설치 방법" },
    settings: { en: ["Check now", "How updates install", "App built from source"], ko: ["지금 확인", "설치 방법", "소스에서 빌드한 앱"] },
  },
];

export const DEFAULT_SECTION: SettingsSection = "general";
const LAST_KEY = "threadline.settings.section";

export function isSection(id: string | null | undefined): id is SettingsSection {
  return !!id && SECTIONS.some((s) => s.id === id);
}

export function lastSection(): SettingsSection {
  const saved = localStorage.getItem(LAST_KEY);
  return isSection(saved) ? saved : DEFAULT_SECTION;
}

export function rememberSection(id: SettingsSection) {
  localStorage.setItem(LAST_KEY, id);
}

export type SectionHit = { section: SectionDef; settings: string[] };

const fold = (s: string) => s.toLocaleLowerCase().replace(/\s+/g, " ").trim();

/** Sections whose title or one of whose settings contains the query, in page order. An empty query finds every section and names no setting. */
export function findSections(query: string, lang: Lang, sections: SectionDef[] = SECTIONS): SectionHit[] {
  const q = fold(query);
  if (!q) return sections.map((section) => ({ section, settings: [] }));
  const hits: SectionHit[] = [];
  for (const section of sections) {
    const settings = section.settings[lang].filter((s) => fold(s).includes(q));
    if (settings.length > 0 || fold(section.title[lang]).includes(q)) hits.push({ section, settings });
  }
  return hits;
}
