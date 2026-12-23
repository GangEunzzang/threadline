import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Segmented } from "../../shared/ui";
import { call, type RepoConfig, type RepoInfo, type SetupReport } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useReducer, useRef, useState, type ReactNode, type RefObject } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { GUIDE_URL } from "../../shared/links";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { screenless, useRepoKind } from "../../shared/repoKind";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { Page, PageTitle } from "../../shared/ui";
import { useSetupDialog } from "../../shared/setupDialog";
import { useTrySample } from "../../shared/useTrySample";
import { Autosaver, type SaveState } from "./autosave";
import { Coded } from "./Coded";
import { readyCount, type RowState } from "./ready";
import { Environments } from "./Environments";
import { ComputerApps } from "./ComputerApps";
import { ConnectedRepos, useLinks } from "../../entities/api-links";
import { SharedFolders } from "./SharedFolders";
import styles from "./Setup.module.css";
import { SecretsEnv } from "./SecretsEnv";
import { DevicePlatform } from "./DevicePlatform";
import { Starters, useStarters } from "./Starters";
import { useRecord } from "../../shared/recordPlace";
import { RecordMove, RecordPlace, recordNeedsYou } from "./RecordPlace";
import { useNotion } from "../../shared/notion";

type State = RowState;

const text: Dict<
  | "ready" | "needsAttention" | "optional" | "progress" | "count" | "countOptional" | "settings"
  | "notion" | "notionPageOne" | "notionPages" | "notionOff" | "notionOn" | "notionRevoked" | "notionSet" | "notionManage"
  | "repository" | "connected" | "detached" | "onBranch" | "branchAfter" | "clean" | "dirty" | "stays"
  | "agent" | "defaultAgent" | "and" | "installedOne" | "installedMany" | "noAgent"
  | "checks" | "checksBody" | "checksLabel" | "autoRuns" | "autoRunsBody" | "autoRunsLabel"
  | "mapFollows" | "mapFollowsBody" | "autoRepair" | "autoRepairBody" | "featureDocs" | "featureDocsBody" | "featureDocsLabel" | "featureDocsDir"
  | "preview" | "previewBody" | "previewCommand" | "previewUrl" | "device"
  | "folders" | "foldersBody" | "foldersSetup" | "foldersCopy" | "foldersHint" | "foldersShared" | "sharedHint"
  | "guides" | "guidesBody" | "guidesLabel" | "guidesFound"
  | "scope" | "scopeBody" | "scopeApp" | "scopeIgnore" | "scopeHint"
  | "docs" | "docsBody" | "docsDraft" | "docsHint" | "docsLang" | "docsLangHint" | "docsLangAuto" | "tidy" | "tidyBody" | "tidyLabel" | "tidyHint" | "docsIgnore" | "docsIgnoreHint" | "commits" | "commitsBody" | "commitsHint" | "recipeLabel" | "branchTitle" | "branchTitleLabel"
  | "design" | "found" | "tokensAfter" | "andComponents" | "componentsAfter" | "foundEndTokens" | "foundEndComponents" | "noTokens"
  | "signedIn" | "runIt" | "trySample" | "startOwn" | "savedBefore" | "savedAfter" | "savedOnMac" | "record"
  | "environments" | "secrets" | "computer" | "foundList"
  | "saving" | "saved" | "notSaved" | "unsavedTitle" | "unsavedBody" | "closeAnyway"
  | "guide" | "close" | "settingUp" | "setupTitle" | "almost" | "lead" | "leadFor" | "looking" | "journeys"
> = {
  en: {
    ready: "Ready",
    needsAttention: "Needs attention",
    optional: "Optional",
    progress: "Setup progress",
    count: "{done} of {total} ready",
    countOptional: "{done} of {total} ready · {n} optional",
    repository: "Repository",
    connected: "Connected repositories",
    notion: "Notion",
    notionPageOne: "{n} page is",
    notionPages: "{n} pages are",
    notionOff: "Optional. Read the pages your team keeps in Notion as docs, and publish this repository’s docs to the team.",
    notionOn: "Connected to {workspace}. {n} read as docs here.",
    notionRevoked: "Notion turned the saved token down. Connect again to keep reading and publishing.",
    notionSet: "Connect Notion",
    notionManage: "Manage",
    detached: "{name} is on a detached HEAD",
    onBranch: "{name} on ",
    branchAfter: "",
    clean: ".",
    dirty: ", with uncommitted changes.",
    stays: " Your main checkout stays as it is. Agents work in their own folders.",
    agent: "Agent",
    defaultAgent: "Default agent",
    and: " and ",
    installedOne: "{list} is installed.",
    installedMany: "{list} are installed.",
    noAgent: "No agent found. Install Claude Code or Codex, sign in once in a terminal, then reopen Threadline.",
    checks: "Checks",
    checksBody: "The command QA runs on each feature’s branch.",
    checksLabel: "Checks command",
    autoRuns: "Screen checks after each build",
    autoRunsBody: "When the agent finishes building, run the journeys of the map screens the feature changed, one screen at a time, so the before and after fill in on their own. It waits while the Mac is short on memory. A failure shows as a warning before ship; it doesn’t block it.",
    autoRunsLabel: "Run screen checks after each build",
    mapFollows: "Keep the map up to date",
    mapFollowsBody: "When code lands, new routes become screens, removed routes are flagged and changed screens are marked out of date. Each update can be undone.",
    autoRepair: "Fix broken journeys on their own",
    autoRepairBody: "When an out-of-date screen’s journey fails, an agent updates it in its own feature and keeps the fix only if it passes. Each fix is one agent run.",
    featureDocs: "Feature docs",
    featureDocsBody: "When a feature ships, write a short doc of what changed, the screens, the decisions and the journeys, and log map updates in `threadline/map-changelog.md`.",
    featureDocsLabel: "Write feature docs",
    featureDocsDir: "Folder for feature docs",
    preview: "App preview",
    previewBody: "How to start your app, so Threadline can show and capture screens.",
    previewCommand: "Command that starts the app",
    previewUrl: "Address of the running app",
    guides: "Design rules",
    guidesBody: "Documents the agent follows when it draws designs, such as your design system's `DESIGN-LANGUAGE.md`. Files or folders, inside or outside this repository.",
    guidesLabel: "Design rule documents, comma-separated",
    guidesFound: "Found in this repository: ",
    folders: "Feature folders",
    foldersBody: "Each feature gets its own folder. Prepare it the way your app needs before the agent starts.",
    foldersSetup: "Setup command for new feature folders",
    foldersCopy: "Untracked files to copy into each feature folder",
    foldersHint: "The command runs once in each new folder. Listed files (comma-separated) are copied from your repository, since git doesn’t carry them.",
    foldersShared: "Heavy folders to share with each feature folder",
    sharedHint: "They go in before the setup command runs, so it has less to do. A clone falls back to a link where cloning isn’t possible, such as on another disk.",
    docs: "Docs",
    docsBody: "Docs keep themselves: after a feature ships, an agent drafts edits to the docs it touches; a repository with no docs gets starter docs; new docs no rule can place are sorted. Drafts wait as one docs feature you ship.",
    docsDraft: "Keep docs up to date by themselves",
    docsLang: "Language of generated pages",
    docsLangHint: "The wiki and reference pages Threadline writes into the repository use this language for everyone on the team.",
    docsLangAuto: "Same as the docs",
    tidy: "Clean-ups",
    tidyBody: "Look for clean-ups of the map and docs by itself when they change: screens to nest or rename, areas to merge, docs to move or retire. What it finds waits for your review.",
    tidyLabel: "Look for clean-ups without asking",
    tidyHint: "Each look is one read-only agent run on your plan. Off: Tidy on the Map and in Docs looks when you ask.",
    docsHint: "Each draft is one read-only agent run. Nothing reaches the repository until you ship it.",
    docsIgnore: "Paths Docs leaves out",
    docsIgnoreHint: "Docs already skips test folders such as `fixtures/` and `e2e/`. Add more, comma-separated, or bring one back with `!e2e`.",
    commits: "Commits",
    commitsBody: "Write it for me fills the commit message from this recipe. Use `{id}`, `{title}`, `{summary}`, `{files}` and `{issue}`.",
    commitsHint: "Like `thread/feat-3-coupons-in-cart`, from the title’s own Latin words; a title with none gives `thread/feat-3`. Off gives `thread/feat-3` for every feature. A branch that isn’t pushed yet is renamed at its next commit.",
    recipeLabel: "Commit message recipe",
    branchTitle: "Branch names",
    branchTitleLabel: "Name branches after the feature title",
    scope: "App folder",
    scopeBody: "If this repository holds more than one app, say which one Threadline maps and checks for design.",
    scopeApp: "Folder the app lives in",
    scopeIgnore: "Paths to leave out",
    scopeHint: "Leave the folder empty to use the whole repository. Paths to leave out are comma-separated, like `frontend/**`.",
    design: "Design system",
    found: "Found ",
    tokensAfter: "",
    andComponents: " and components in ",
    componentsAfter: "",
    foundEndTokens: ". Agents design with these.",
    foundEndComponents: ". Agents design with these.",
    noTokens: "No design tokens found. Agents will follow the look of your existing screens.",
    signedIn: "Signed in. You can open pull requests from Threadline.",
    runIt: "Run it in a terminal, then come back.",
    trySample: "Try it with a sample feature",
    startOwn: "Start my own feature",
    savedBefore: "Changes save as you make them, to ",
    savedAfter: ", so your team gets the same setup.",
    savedOnMac: "Changes save as you make them, on this Mac only.",
    foundList: "What Threadline found",
    saving: "Saving…",
    saved: "Saved",
    notSaved: "Not saved: {why}",
    unsavedTitle: "Close without saving?",
    unsavedBody: "Your last changes couldn’t be saved, so closing drops them.",
    closeAnyway: "Close without saving",
    record: "Threadline's record",
    environments: "Environments",
    computer: "Computer use",
    secrets: "Secrets and environment",
    guide: "Read the guide",
    close: "Close",
    settingUp: "Setting up {name}",
    setupTitle: "Repository setup",
    settings: "Settings",
    almost: "Almost ready. Here’s what Threadline found.",
    lead: "We checked your repository and filled in what we could. Change anything that looks wrong.",
    leadFor: "How Threadline works in {name}. Changes save as you make them.",
    looking: "Looking at your repository…",
    device: "Device for map runs",
    journeys: "Journey command",
  },
  ko: {
    ready: "준비됨",
    needsAttention: "확인 필요",
    optional: "선택",
    progress: "설정 진행 상황",
    count: "필수 {total}개 중 {done}개 준비됨",
    countOptional: "필수 {total}개 중 {done}개 준비됨 · 선택 {n}개",
    repository: "저장소",
    connected: "연결된 저장소",
    notion: "Notion",
    notionPageOne: "문서 {n}개",
    notionPages: "문서 {n}개",
    notionOff: "선택 사항이에요. 팀이 Notion에 둔 문서를 여기 문서로 읽고, 이 저장소의 문서를 팀에 게시해요.",
    notionOn: "{workspace}에 연결됨. {n}을(를) 문서로 읽고 있어요.",
    notionRevoked: "Notion이 저장된 토큰을 거절했어요. 계속 읽고 게시하려면 다시 연결해 주세요.",
    notionSet: "Notion 연결",
    notionManage: "관리",
    detached: "{name} · 분리된 HEAD",
    onBranch: "{name} · ",
    branchAfter: " 브랜치",
    clean: "예요.",
    dirty: "이고, 커밋하지 않은 변경이 있어요.",
    stays: " 원래 작업 폴더는 그대로 두고, 에이전트는 각자 폴더에서 작업해요.",
    agent: "에이전트",
    defaultAgent: "기본 에이전트",
    and: ", ",
    installedOne: "설치돼 있어요: {list}",
    installedMany: "설치돼 있어요: {list}",
    noAgent: "에이전트를 찾지 못했어요. Claude Code나 Codex를 설치하고 터미널에서 한 번 로그인한 뒤 Threadline을 다시 열어요.",
    checks: "점검",
    checksBody: "QA가 기능 브랜치마다 실행하는 명령이에요.",
    checksLabel: "점검 명령",
    autoRuns: "빌드 뒤 화면 점검",
    autoRunsBody: "에이전트가 빌드를 마치면, 기능이 바꾼 지도 화면의 사용 흐름을 한 화면씩 실행해 전과 후가 저절로 채워져요. 맥 메모리가 부족하면 기다려요. 실패하면 출시 전에 알려 주고, 출시를 막지는 않아요.",
    autoRunsLabel: "빌드 뒤 화면 점검 실행",
    mapFollows: "지도 자동 갱신",
    mapFollowsBody: "코드가 들어오면 새 경로는 화면으로 추가, 사라진 경로는 표시, 바뀐 화면은 변경 후 미확인으로 표시. 갱신마다 되돌리기 가능",
    autoRepair: "깨진 사용 흐름 자동 수정",
    autoRepairBody: "변경 후 미확인 화면의 사용 흐름이 실패하면 에이전트가 별도 기능에서 고치고, 통과할 때만 유지. 수정마다 에이전트 실행 1회",
    featureDocs: "기능 문서",
    featureDocsBody: "기능을 출시하면 바뀐 점, 화면, 결정, 사용 흐름을 짧은 문서로 기록하고 지도 갱신은 `threadline/map-changelog.md`에 기록",
    featureDocsLabel: "기능 문서 쓰기",
    featureDocsDir: "기능 문서 폴더",
    preview: "앱 미리보기",
    previewBody: "앱을 띄우는 방법이에요. Threadline이 화면을 보여 주고 캡처할 때 써요.",
    previewCommand: "앱을 띄우는 명령",
    previewUrl: "실행 중인 앱 주소",
    guides: "디자인 규칙",
    guidesBody: "에이전트가 시안을 그릴 때 따르는 문서예요. 예: 디자인 시스템의 `DESIGN-LANGUAGE.md`. 이 저장소 안이나 밖의 파일·폴더를 넣을 수 있어요.",
    guidesLabel: "디자인 규칙 문서, 쉼표로 구분",
    guidesFound: "이 저장소에서 찾은 것: ",
    folders: "기능 폴더",
    foldersBody: "기능마다 폴더가 따로 생겨요. 에이전트가 시작하기 전에 앱에 필요한 대로 준비해요.",
    foldersSetup: "새 기능 폴더 준비 명령",
    foldersCopy: "기능 폴더마다 복사할, git이 추적하지 않는 파일",
    foldersHint: "명령은 새 폴더마다 한 번 실행돼요. 적은 파일(쉼표로 구분)은 git이 옮기지 않아서 저장소에서 복사해요.",
    foldersShared: "기능 폴더와 나눠 쓸 무거운 폴더",
    sharedHint: "준비 명령 전에 넣어서 준비가 줄어요. 다른 디스크처럼 복제할 수 없으면 링크로 연결해요.",
    docs: "문서",
    docsBody: "문서가 스스로 관리돼요. 기능을 출시하면 에이전트가 관련 문서 수정안을 만들고, 문서가 없는 저장소엔 시작 문서를, 분류되지 않은 새 문서는 정리해요. 수정안은 출시할 문서 기능 하나로 모여요.",
    docsDraft: "문서 자동 관리",
    docsLang: "자동 생성 문서의 언어",
    docsLangHint: "Threadline이 저장소에 쓰는 위키와 레퍼런스 문서는 팀 누구에게나 이 언어로 만들어져요.",
    docsLangAuto: "기존 문서와 같게",
    tidy: "정리",
    tidyBody: "지도나 문서가 바뀌면 정리할 곳을 스스로 찾아요. 안으로 넣거나 이름을 바꿀 화면, 합칠 영역, 옮기거나 내릴 문서예요. 찾은 것은 검토를 기다려요.",
    tidyLabel: "묻지 않고 정리할 곳 찾기",
    tidyHint: "찾을 때마다 읽기 전용 에이전트를 한 번 실행해요. 끄면 지도와 문서의 정리를 누를 때만 찾아요.",
    docsHint: "만들 때마다 읽기 전용 에이전트를 한 번 실행해요. 출시하기 전에는 저장소에 아무것도 들어가지 않아요.",
    docsIgnore: "문서에서 뺄 경로",
    docsIgnoreHint: "`fixtures/`, `e2e/` 같은 테스트 폴더는 이미 빠져요. 더 뺄 경로를 쉼표로 적거나 `!e2e`처럼 다시 넣을 수 있어요.",
    commits: "커밋",
    commitsBody: "대신 써 주기가 이 형식으로 커밋 메시지를 채워요. 쓸 수 있는 자리 표시: `{id}` `{title}` `{summary}` `{files}` `{issue}`",
    commitsHint: "`thread/feat-3-coupons-in-cart`처럼 제목의 영문 단어를 넣어요. 영문 단어가 없으면 `thread/feat-3`이에요. 끄면 항상 `thread/feat-3` 형식이에요. 아직 푸시하지 않은 브랜치는 다음 커밋 때 이름이 바뀌어요.",
    recipeLabel: "커밋 메시지 형식",
    branchTitle: "브랜치 이름",
    branchTitleLabel: "브랜치 이름에 기능 제목 넣기",
    scope: "앱 폴더",
    scopeBody: "저장소에 앱이 여러 개 있으면 Threadline이 지도를 만들고 디자인을 살필 앱을 골라요.",
    scopeApp: "앱이 있는 폴더",
    scopeIgnore: "뺄 경로",
    scopeHint: "폴더를 비워 두면 저장소 전체를 봐요. 뺄 경로는 쉼표로 구분해요. 예: `frontend/**`",
    design: "디자인 시스템",
    found: "",
    tokensAfter: " 토큰",
    andComponents: ", ",
    componentsAfter: " 컴포넌트",
    foundEndTokens: "을 찾았어요. 에이전트가 이걸로 디자인해요.",
    foundEndComponents: "를 찾았어요. 에이전트가 이걸로 디자인해요.",
    noTokens: "디자인 토큰을 찾지 못했어요. 에이전트가 지금 화면 모양을 따라 디자인해요.",
    signedIn: "로그인돼 있어요. Threadline에서 PR을 열 수 있어요.",
    runIt: "터미널에서 실행한 뒤 돌아와요.",
    trySample: "샘플 기능으로 해 보기",
    startOwn: "내 기능 시작하기",
    savedBefore: "바꾸는 대로 ",
    savedAfter: "에 저장돼 팀도 같은 설정을 써요.",
    savedOnMac: "바꾸는 대로 이 Mac에만 저장돼요.",
    foundList: "Threadline이 찾은 내용",
    saving: "저장 중…",
    saved: "저장됨",
    notSaved: "저장 안 됨: {why}",
    unsavedTitle: "저장하지 않고 닫을까요?",
    unsavedBody: "마지막 변경을 저장하지 못했어요. 닫으면 그 변경은 사라져요.",
    closeAnyway: "저장하지 않고 닫기",
    record: "Threadline 기록",
    environments: "환경",
    computer: "컴퓨터 사용",
    secrets: "비밀 값과 환경 변수",
    guide: "가이드 보기",
    close: "닫기",
    settingUp: "{name} 설정",
    setupTitle: "저장소 설정",
    settings: "설정",
    almost: "거의 다 됐어요. Threadline이 찾은 내용이에요.",
    lead: "저장소를 살펴보고 채울 수 있는 건 채웠어요. 틀린 게 있으면 고쳐요.",
    leadFor: "{name}에서 Threadline이 일하는 방식이에요. 바꾸는 대로 저장돼요.",
    looking: "저장소를 살펴보는 중…",
    journeys: "사용 흐름 명령",
    device: "지도 실행 기기",
  },
};

function Field({ label, children }: { label: string; children: ReactNode }) {
  return (
    <label className={styles.field}>
      <span className={styles.fieldLabel}>{label}</span>
      {children}
    </label>
  );
}

function Row({ state, title, children, action }: { state: State; title: string; children: ReactNode; action?: ReactNode }) {
  const t = useT(text);
  return (
    <li className={styles.row}>
      <span className={`${styles.mark} ${styles[state]}`} aria-label={state === "ok" ? t("ready") : state === "fix" ? t("needsAttention") : t("optional")}>
        {state === "ok" ? <Icon name="check" size={12} /> : state === "fix" ? "!" : null}
      </span>
      <span className={styles.rowHead}>
        <span className={styles.rowTitle}>{title}</span>
        {state === "optional" && <span className={styles.rowTag}>{t("optional")}</span>}
      </span>
      {action && <span className={styles.rowAction}>{action}</span>}
      <span className={styles.rowBody}>{children}</span>
    </li>
  );
}

type Next = "sample" | "feature";
type RowId = "repository" | "connected" | "record" | "agent" | "checks" | "autoRuns" | "mapFollows" | "autoRepair" | "preview" | "journeys" | "device" | "guides" | "folders" | "secrets" | "scope" | "docs" | "featureDocs" | "commits" | "branchTitle" | "environments" | "computer" | "design" | "github";

type Saved = { state: SaveState; error: string | null };
type Closer = () => Promise<boolean>;

function Form({ repo, report, noScreens, firstRun, closerRef, onSaveState, onDone }: { repo: RepoInfo; report: SetupReport; noScreens: boolean; firstRun: boolean; closerRef: RefObject<Closer | null>; onSaveState: (saved: Saved) => void; onDone: (next: Next) => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const [config, setConfig] = useState<RepoConfig>(report.config);
  const [saver] = useState(
    () =>
      new Autosaver<RepoConfig>(report.config, (next) =>
        call("config.save", { repo: repo.path, config: next }).then((r) => {
          client.setQueryData(keys.setup(repo.path), r);
          void client.invalidateQueries({ queryKey: keys.releases(repo.path) });
        }),
      ),
  );
  const [, changed] = useReducer((n: number) => n + 1, 0);
  const starters = useStarters(repo.path);
  const record = useRecord(repo.path);
  const links = useLinks(repo.path);
  const onMac = record.data?.mode === "private";
  // A first setup is kept when it is closed, unless the record's place is still to be chosen: nothing goes into someone else's repository unasked.
  const keepOnClose = firstRun && !recordNeedsYou(record.data);
  useEffect(() => saver.set(config), [saver, config]);
  useEffect(() => {
    const told = () => {
      changed();
      onSaveState({ state: saver.state, error: saver.error });
    };
    const off = saver.subscribe(told);
    return () => {
      off();
      void saver.flush();
    };
  }, [saver, onSaveState]);
  useEffect(() => {
    closerRef.current = () => saver.flush(keepOnClose);
  }, [closerRef, saver, keepOnClose]);
  const leave = async (next: Next) => {
    if (await saver.flush(true)) onDone(next);
  };
  const busy = saver.state === "saving";
  const moved = () => {
    void client.invalidateQueries({ queryKey: keys.docs(repo.path) });
    void client.invalidateQueries({ queryKey: keys.system(repo.path) });
    void client.invalidateQueries({ queryKey: keys.automations(repo.path) });
  };
  const installed = report.agents.filter((a) => a.installed);
  const set = (patch: Partial<RepoConfig>) => setConfig((c) => ({ ...c, ...patch }));
  const autoRuns = config.auto_runs !== false;
  const preview = config.preview ?? { command: "", url: "" };
  const go = useRoute((s) => s.go);
  const closeSetup = useSetupDialog((d) => d.setOpen);
  const notion = useNotion(repo.path);
  const linked = notion.data?.connection.state ?? "off";
  const rows: Record<RowId, State | null> = {
    repository: "ok",
    connected: links.data && links.data.repos.length > 0 ? "ok" : "optional",
    record: recordNeedsYou(record.data) ? "fix" : "ok",
    agent: installed.length > 0 ? "ok" : "fix",
    checks: config.checks?.trim() ? "ok" : "fix",
    autoRuns: noScreens ? null : autoRuns ? "ok" : "optional",
    mapFollows: config.manual_map ? "optional" : "ok",
    autoRepair: noScreens ? null : config.auto_repair ? "ok" : "optional",
    preview: noScreens ? null : config.preview?.url ? "ok" : "optional",
    journeys: noScreens ? null : starters.data?.some((s) => s.exists) ? "ok" : "optional",
    device: noScreens ? null : config.platform ? "ok" : "optional",
    guides: noScreens ? null : (config.design_guides?.length ?? 0) > 0 || (report.design.guides.length ?? 0) > 0 ? "ok" : "optional",
    folders: config.setup?.trim() || (config.copy?.length ?? 0) > 0 || (config.shared?.length ?? 0) > 0 ? "ok" : "optional",
    secrets: "optional",
    scope: config.app?.trim() || (config.ignore?.length ?? 0) > 0 ? "ok" : "optional",
    docs: config.docs_drafts !== false ? "ok" : "optional",
    featureDocs: config.no_feature_docs ? "optional" : "ok",
    commits: config.commit_message?.trim() ? "ok" : "optional",
    branchTitle: "ok",
    environments: (config.deploy?.environments.length ?? 0) > 0 ? "ok" : "optional",
    computer: noScreens ? null : "optional",
    design: noScreens ? null : report.design.tokens.length > 0 ? "ok" : "optional",
    github: report.github_blocked ? "optional" : "ok",
  };
  const { done, total, optional } = readyCount([...Object.values(rows), linked === "connected" ? "ok" : linked === "revoked" ? "fix" : "optional", rows.docs ? (config.tidy_auto ? "ok" : "optional") : null]);

  return (
    <>
      <div className={styles.progress}>
        <span role="progressbar" aria-valuenow={done} aria-valuemin={0} aria-valuemax={total} aria-label={t("progress")} className={styles.track}>
          <span className={styles.fill} ref={(el) => el?.style.setProperty("--share", String(total ? done / total : 0))} />
        </span>
        <span className={styles.count}>{optional > 0 ? t("countOptional", { done, total, n: optional }) : t("count", { done, total })}</span>
      </div>
      <ul className={styles.list} aria-label={t("foundList")}>
        {rows.repository && (
          <Row state={rows.repository} title={t("repository")}>
            <span>
              {report.branch === "HEAD" ? (
                t("detached", { name: report.name })
              ) : (
                <>
                  {t("onBranch", { name: report.name })}
                  <code>{report.branch}</code>
                  {t("branchAfter")}
                </>
              )}
              {report.clean ? t("clean") : t("dirty")}
              {t("stays")}
            </span>
          </Row>
        )}
        {rows.connected && (
          <Row state={rows.connected} title={t("connected")}>
            <ConnectedRepos repo={repo.path} name={report.name} />
          </Row>
        )}
        {rows.record && (
          <Row state={rows.record} title={t("record")} action={<RecordMove repo={repo.path} onMoved={moved} />}>
            <RecordPlace repo={repo.path} />
          </Row>
        )}
        <Row
          state={linked === "connected" ? "ok" : linked === "revoked" ? "fix" : "optional"}
          title={t("notion")}
          action={
            <Button
              kind={linked === "revoked" ? "primary" : "secondary"}
              onClick={() => {
                void saver.flush(true).then((saved) => {
                  if (!saved) return;
                  closeSetup(false);
                  go({ name: "settings", at: "notion" });
                });
              }}
            >
              {linked === "connected" ? t("notionManage") : t("notionSet")}
            </Button>
          }
        >
          {linked === "connected" && notion.data
            ? t("notionOn", { workspace: notion.data.connection.workspace ?? "Notion", n: t.plural(notion.data.docs.length, "notionPageOne", "notionPages") })
            : linked === "revoked"
              ? t("notionRevoked")
              : t("notionOff")}
        </Row>
        {rows.agent && (
          <Row
            state={rows.agent}
            title={t("agent")}
            action={
              installed.length > 1 && (
                <select className={styles.select} value={config.agent ?? ""} onChange={(e) => set({ agent: e.target.value })} aria-label={t("defaultAgent")}>
                  {installed.map((a) => (
                    <option key={a.agent} value={a.agent}>
                      {a.label}
                    </option>
                  ))}
                </select>
              )
            }
          >
            {installed.length > 0
              ? t.plural(installed.length, "installedOne", "installedMany", { list: installed.map((a) => `${a.label} ${a.version ?? ""}`.trim()).join(t("and")) })
              : t("noAgent")}
          </Row>
        )}
        {rows.checks && (
          <Row state={rows.checks} title={t("checks")}>
            <span>{t("checksBody")}</span>
            <input
              className={styles.input}
              value={config.checks ?? ""}
              onChange={(e) => set({ checks: e.target.value })}
              placeholder="npm test"
              spellCheck={false}
              aria-label={t("checksLabel")}
            />
          </Row>
        )}
        {rows.autoRuns && (
          <Row
            state={rows.autoRuns}
            title={t("autoRuns")}
            action={
              <button
                role="switch"
                aria-checked={autoRuns}
                aria-label={t("autoRunsLabel")}
                className={autoRuns ? styles.switchOn : styles.switch}
                onClick={() => set({ auto_runs: !autoRuns })}
              />
            }
          >
            {t("autoRunsBody")}
          </Row>
        )}
        {rows.mapFollows && (
          <Row
            state={rows.mapFollows}
            title={t("mapFollows")}
            action={<button role="switch" aria-checked={!config.manual_map} aria-label={t("mapFollows")} className={config.manual_map ? styles.switch : styles.switchOn} onClick={() => set({ manual_map: !config.manual_map })} />}
          >
            {t("mapFollowsBody")}
          </Row>
        )}
        {rows.autoRepair && (
          <Row
            state={rows.autoRepair}
            title={t("autoRepair")}
            action={<button role="switch" aria-checked={Boolean(config.auto_repair)} aria-label={t("autoRepair")} className={config.auto_repair ? styles.switchOn : styles.switch} onClick={() => set({ auto_repair: !config.auto_repair })} />}
          >
            {t("autoRepairBody")}
          </Row>
        )}
        {rows.preview && (
          <Row state={rows.preview} title={t("preview")}>
            <span>{t("previewBody")}</span>
            <span className={styles.pair}>
              <Field label={t("previewCommand")}>
<input
                className={styles.input}
                value={preview.command}
                onChange={(e) => set({ preview: { ...preview, command: e.target.value } })}
                placeholder="npm run dev"
                spellCheck={false}
              />
</Field>
              <Field label={t("previewUrl")}>
<input
                className={styles.input}
                value={preview.url}
                onChange={(e) => set({ preview: { ...preview, url: e.target.value } })}
                placeholder="http://localhost:3000"
                spellCheck={false}
              />
</Field>
            </span>
          </Row>
        )}
        {rows.journeys && (
          <Row state={rows.journeys} title={t("journeys")}>
            <Starters repo={repo.path} />
          </Row>
        )}
        {rows.device && (
          <Row state={rows.device} title={t("device")}>
            <DevicePlatform repo={repo.path} value={config.platform ?? null} onChange={(platform) => set({ platform })} />
          </Row>
        )}
        {rows.guides && (
          <Row state={rows.guides} title={t("guides")}>
            <span><Coded>{t("guidesBody")}</Coded></span>
            <input
              className={styles.input}
              value={(config.design_guides ?? []).join(", ")}
              onChange={(e) => set({ design_guides: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })}
              placeholder="~/design-system/docs/DESIGN-LANGUAGE.md"
              spellCheck={false}
              aria-label={t("guidesLabel")}
            />
            {report.design.guides.length > 0 && (
              <span className={styles.hint}>
                {t("guidesFound")}
                <code>{report.design.guides.join(", ")}</code>
              </span>
            )}
          </Row>
        )}
        {rows.folders && (
          <Row state={rows.folders} title={t("folders")}>
            <span>{t("foldersBody")}</span>
            <span className={styles.pair}>
              <Field label={t("foldersSetup")}>
<input
                className={styles.input}
                value={config.setup ?? ""}
                onChange={(e) => set({ setup: e.target.value || null })}
                placeholder="npm install"
                spellCheck={false}
              />
</Field>
              <Field label={t("foldersCopy")}>
<input
                className={styles.input}
                value={(config.copy ?? []).join(", ")}
                onChange={(e) => set({ copy: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })}
                placeholder=".env, .env.local"
                spellCheck={false}
              />
</Field>
            </span>
            <span className={styles.hint}>{t("foldersHint")}</span>
            <span className={styles.hint}>{t("foldersShared")}</span>
            <SharedFolders value={config.shared ?? []} onChange={(shared) => set({ shared })} />
            <span className={styles.hint}>{t("sharedHint")}</span>
          </Row>
        )}
        {rows.secrets && (
          <Row state={rows.secrets} title={t("secrets")}>
            <SecretsEnv repo={repo.path} />
          </Row>
        )}
        {rows.scope && (
          <Row state={rows.scope} title={t("scope")}>
            <span>{t("scopeBody")}</span>
            <span className={styles.pair}>
              <Field label={t("scopeApp")}>
<input
                className={styles.input}
                value={config.app ?? ""}
                onChange={(e) => set({ app: e.target.value || null })}
                placeholder="mobile"
                spellCheck={false}
              />
</Field>
              <Field label={t("scopeIgnore")}>
<input
                className={styles.input}
                value={(config.ignore ?? []).join(", ")}
                onChange={(e) => set({ ignore: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })}
                placeholder="frontend/**"
                spellCheck={false}
              />
</Field>
            </span>
            <span className={styles.hint}><Coded>{t("scopeHint")}</Coded></span>
          </Row>
        )}
        {rows.docs && (
          <Row
            state={rows.docs}
            title={t("docs")}
            action={
              <button
                role="switch"
                aria-checked={config.docs_drafts !== false}
                aria-label={t("docsDraft")}
                className={config.docs_drafts !== false ? styles.switchOn : styles.switch}
                onClick={() => set({ docs_drafts: config.docs_drafts === false ? null : false })}
              />
            }
          >
            <span>{t("docsBody")}</span>
            <span className={styles.hint}>{t("docsHint")}</span>
            <input
              className={styles.input}
              value={(config.docs_ignore ?? []).join(", ")}
              onChange={(e) => set({ docs_ignore: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })}
              placeholder="notes/**"
              spellCheck={false}
              aria-label={t("docsIgnore")}
            />
            <span className={styles.hint}><Coded>{t("docsIgnoreHint")}</Coded></span>
            <Segmented
              label={t("docsLang")}
              mode="toggle"
              value={config.docs_lang === "ko" ? "ko" : config.docs_lang === "en" ? "en" : "auto"}
              onChange={(v) => set({ docs_lang: v === "auto" ? null : v })}
              options={[
                { value: "auto", label: t("docsLangAuto") },
                { value: "en", label: "English" },
                { value: "ko", label: "한국어" },
              ]}
            />
            <span className={styles.hint}>{t("docsLang")} · {t("docsLangHint")}</span>
          </Row>
        )}
        {rows.docs && (
          <Row
            state={config.tidy_auto ? "ok" : "optional"}
            title={t("tidy")}
            action={<button role="switch" aria-checked={!!config.tidy_auto} aria-label={t("tidyLabel")} className={config.tidy_auto ? styles.switchOn : styles.switch} onClick={() => set({ tidy_auto: !config.tidy_auto })} />}
          >
            <span>{t("tidyBody")}</span>
            <span className={styles.hint}>{t("tidyHint")}</span>
          </Row>
        )}
        {rows.featureDocs && (
          <Row
            state={rows.featureDocs}
            title={t("featureDocs")}
            action={<button role="switch" aria-checked={!config.no_feature_docs} aria-label={t("featureDocsLabel")} className={config.no_feature_docs ? styles.switch : styles.switchOn} onClick={() => set({ no_feature_docs: !config.no_feature_docs })} />}
          >
            <span><Coded>{t("featureDocsBody")}</Coded></span>
            {!config.no_feature_docs && (
              <input
                className={styles.input}
                value={config.feature_docs_dir ?? ""}
                onChange={(e) => set({ feature_docs_dir: e.target.value || null })}
                placeholder="docs/features"
                spellCheck={false}
                aria-label={t("featureDocsDir")}
              />
            )}
          </Row>
        )}
        {rows.commits && (
          <Row state={rows.commits} title={t("commits")}>
            <span><Coded>{t("commitsBody")}</Coded></span>
            <textarea
              className={styles.recipe}
              rows={3}
              value={config.commit_message ?? ""}
              onChange={(e) => set({ commit_message: e.target.value || null })}
              placeholder={"{title}\n\n{summary}"}
              spellCheck={false}
              aria-label={t("recipeLabel")}
            />
          </Row>
        )}
        {rows.branchTitle && (
          <Row
            state={rows.branchTitle}
            title={t("branchTitle")}
            action={
              <button
                role="switch"
                aria-checked={!config.plain_branches}
                aria-label={t("branchTitleLabel")}
                className={config.plain_branches ? styles.switch : styles.switchOn}
                onClick={() => set({ plain_branches: !config.plain_branches })}
              />
            }
          >
            <span><Coded>{t("commitsHint")}</Coded></span>
          </Row>
        )}
        {rows.environments && (
          <Row state={rows.environments} title={t("environments")}>
            <Environments value={config.deploy} onChange={(deploy) => set({ deploy })} />
          </Row>
        )}
        {rows.computer && (
          <Row state={rows.computer} title={t("computer")}>
            <ComputerApps repo={repo.path} />
          </Row>
        )}
        {rows.design && (
          <Row state={rows.design} title={t("design")}>
            {report.design.tokens.length > 0 ? (
              <span>
                {t("found")}
                {report.design.tokens.map((tok, i) => (
                  <span key={tok}>
                    {i > 0 && ", "}
                    <code>{tok}</code>
                  </span>
                ))}
                {t("tokensAfter")}
                {report.design.components && (
                  <>
                    {t("andComponents")}
                    <code>{report.design.components}</code>
                    {t("componentsAfter")}
                  </>
                )}
                {report.design.components ? t("foundEndComponents") : t("foundEndTokens")}
              </span>
            ) : (
              t("noTokens")
            )}
          </Row>
        )}
        {rows.github && (
          <Row state={rows.github} title="GitHub">
            <span>{report.github_blocked ?? t("signedIn")}</span>
            {report.github_blocked?.includes("gh auth login") && <span className={styles.hint}>{t("runIt")}</span>}
          </Row>
        )}
      </ul>
      <div className={styles.actions}>
        {firstRun && (
          <>
            <Button kind="primary" onClick={() => void leave("sample")} disabled={busy}>
              {t("trySample")}
            </Button>
            <Button onClick={() => void leave("feature")} disabled={busy}>
              {t("startOwn")}
            </Button>
            <span className={styles.spacer} />
          </>
        )}
        {onMac ? (
          <span className={styles.note}>{t("savedOnMac")}</span>
        ) : (
          <span className={styles.note}>
            {t("savedBefore")}
            <code>threadline/config.json</code>
            {t("savedAfter")}
          </span>
        )}
      </div>
    </>
  );
}

function SaveNote({ state, error }: { state: SaveState; error: string | null }) {
  const t = useT(text);
  return (
    <span role="status" className={state === "failed" ? styles.saveFailed : styles.save}>
      {state === "failed" ? t("notSaved", { why: error ?? "" }) : state === "saved" ? t("saved") : state === "idle" ? "" : t("saving")}
    </span>
  );
}

/** `inShell`: shown in the main panel beside the sidebar, for a repository that is already set up. */
export function SetupScreen({ repo, onClose, inShell = false }: { repo: RepoInfo; onClose?: () => void; inShell?: boolean }) {
  const t = useT(text);
  const report = useQuery({ queryKey: keys.setup(repo.path), queryFn: () => call("repo.setup", { repo: repo.path }), refetchOnMount: "always" });
  const kind = useRepoKind(repo.path);
  const waited = useWaited(repo.path, 6_000);
  const go = useRoute((s) => s.go);
  const sample = useTrySample();
  const closer = useRef<Closer | null>(null);
  const [save, setSave] = useState<Saved>({ state: "idle", error: null });
  const [asking, setAsking] = useState(false);
  const [firstRun, setFirstRun] = useState<boolean | null>(null);
  // The form starts from a fresh reading, never a cached one: it saves what it holds.
  const fresh = report.isFetchedAfterMount ? report.data : undefined;
  if (firstRun === null && fresh) setFirstRun(!fresh.configured);
  // Saving marks the repository as set up; the screen stays until it is closed.
  const keepOpen = useSetupDialog((s) => s.setOpen);
  useEffect(() => keepOpen(true), [keepOpen]);
  const done = (next: Next) => {
    onClose?.();
    if (next === "sample") sample.mutate();
    else go({ name: "new" });
  };
  const close = async () => {
    if (!closer.current || (await closer.current())) onClose?.();
    else setAsking(true);
  };
  const ready = fresh && firstRun !== null && (kind !== undefined || waited);
  const Body = inShell ? "div" : "main";
  const tools = (
    <>
      <SaveNote state={save.state} error={save.error} />
      <a className={styles.link} href={GUIDE_URL} target="_blank" rel="noreferrer">
        {t("guide")}
      </a>
      {onClose && (
        <Button kind="ghost" onClick={() => void close()}>
          {t("close")}
        </Button>
      )}
    </>
  );

  return (
    <div className={styles.screen}>
      {inShell ? (
        <ScreenHeader crumbs={[{ label: t("settings"), to: { name: "settings" } }, { label: t("setupTitle") }]} tools={tools} />
      ) : (
        <div className={styles.top} data-tauri-drag-region>
          {tools}
        </div>
      )}
      <Body className={styles.main}>
        <Page width="narrow" className={styles.column}>
          {inShell ? (
            <PageTitle title={t("setupTitle")} sub={t("leadFor", { name: repo.name })} />
          ) : (
            <div className={styles.intro}>
              <span className={styles.eyebrow}>{t("settingUp", { name: repo.name })}</span>
              <h1 className={styles.title}>{firstRun === false ? t("setupTitle") : t("almost")}</h1>
              <p className={styles.lead}>{t("lead")}</p>
            </div>
          )}
          {report.error && <Notice>{report.error.message}</Notice>}
          {!ready && !report.error && <p className={styles.note}>{t("looking")}</p>}
          {ready && <Form repo={repo} report={fresh} noScreens={screenless(kind)} firstRun={firstRun === true} closerRef={closer} onSaveState={setSave} onDone={done} />}
          {sample.error && <Notice onDismiss={() => sample.reset()}>{sample.error.message}</Notice>}
        </Page>
      </Body>
      {asking && (
        <ConfirmDialog title={t("unsavedTitle")} action={t("closeAnyway")} danger onConfirm={() => onClose?.()} onClose={() => setAsking(false)}>
          <p className={styles.dialogLine}>{t("unsavedBody")}</p>
          {save.error && <p className={styles.dialogWhy}>{save.error}</p>}
        </ConfirmDialog>
      )}
    </div>
  );
}

/** True once `ms` have passed for this key, so a slow reading of the code can't hold the screen back. */
function useWaited(key: string, ms: number): boolean {
  const [done, setDone] = useState<string | null>(null);
  useEffect(() => {
    const timer = setTimeout(() => setDone(key), ms);
    return () => clearTimeout(timer);
  }, [key, ms]);
  return done === key;
}
