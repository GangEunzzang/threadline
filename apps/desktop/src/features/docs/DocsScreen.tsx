import type { DocDraft, DocEntry, DocPinOp, FeatureView, NotionView, PendingDocChange, RepoInfo } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { call } from "@threadline/api-client";
import { lazy, memo, Suspense, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useIa } from "../../entities/ia";
import { TidyButton, TidyReview, useTidy } from "../../entities/tidy";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { RulesHere } from "../../entities/rule";
import { Source } from "../../entities/source";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { Segmented, Truncate } from "../../shared/ui";
import { usePopover } from "../../shared/usePopover";
import { useSetupDialog } from "../../shared/setupDialog";
import { useDoc, useDocActions, useDocCheck, useDocs, useDocSearch } from "./api";
import { PinsRail, usePinMarks } from "./Pins";
import { SiteExport } from "./SiteExport";
import { Ask } from "./Ask";
import { ChangeReview } from "./ChangeReview";
import { agentName } from "../../shared/agentName";
import { DocInfo } from "./DocInfo";
import { DocMarkdown, needInDoc, type DocContext } from "./DocMarkdown";
import { createOutline, Outline, OutlineFold, OutlineWatcher } from "./Outline";
import { DocsHealth } from "./DocsHealth";
import { DocsNav, type NavMode } from "./DocsNav";
import { useKindLabel } from "./kinds";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useQueryClient } from "@tanstack/react-query";
import { isNotionDoc, NotionDocCard, NotionIssueCard, notionKeys, NotionStart, useNotion, useNotionActions, useNotionAutoSync, useNotionPage } from "../../shared/notion";
import { useConfluence, useConfluenceActions, useConfluenceAutoSync } from "../../shared/confluence";
import { CopyToConfluence } from "./confluence/ConfluenceDialogs";
import { ConfluencePageView, ConfluenceTree } from "./confluence/ConfluencePageView";
import { NewPage, type NewPageMode } from "./NewPage";
import { ago, isRecent } from "../../shared/time";
import { NotionDatabasePage, NotionPageView } from "./page/NotionPageView";
import { NotionTree } from "./page/NotionTree";
import { clearDraft, contentHash, readDraft } from "./editor/drafts";
import { toggleTask } from "./editor/markdown";
import { withChecked } from "./editor/notionDoc";
import type { Block } from "./page/notion";

const DocEditor = lazy(() => import("./editor/DocEditor"));
const NotionEditor = lazy(() => import("./editor/NotionEditor"));
import { band, byKind, byPurpose, changeKey, movedAnchor, docBody, docCounts, filterDocs, partOf, findHeading, isWikiPath, openChanges, withTitle, type DocFilter } from "./model";
import { usePurposeLabel } from "./purposes";
import styles from "./Docs.module.css";

const text: Dict<
  | "docs" | "search" | "searchLabel" | "clear" | "setup" | "reload" | "loadFailed" | "loadFailedTitle" | "pick" | "missing" | "accepted" | "open" | "dismissed" | "undo" | "otherChanges" | "change"
  | "notion" | "startTitle" | "startHelp" | "startDraft" | "startSetup" | "health" | "total" | "totalOne" | "dupesOne" | "stale" | "unsorted" | "dupes" | "uncovered" | "metaHidden" | "metaShown" | "showAll"
  | "pinsStale" | "pinsStaleOne" | "generatedTag" | "generatedTagHelp" | "score" | "scoreLabel" | "part_coverage" | "part_freshness" | "part_links" | "part_duplicates" | "part_orphans" | "byPurpose"
  | "askCrumb" | "filtering" | "readingCode" | "readingCodeHelp" | "review" | "reviewLabel" | "reviewMenu" | "more" | "tidy" | "countsNotion" | "countsConfluence" | "metaShow"
  | "exportSite" | "askDocs" | "wikiSaved" | "wikiTitle" | "wikiBody" | "wikiBodyTour" | "wikiDraft" | "wikiRedraft" | "wikiDrafting" | "byWiki" | "closePeek"
  | "confluenceLine" | "confluenceLineOne" | "confluenceSyncNow" | "confluenceReading" | "confluenceConnect" | "confluenceNeeds" | "confluenceOpen"
  | "newPage" | "moveToNotion" | "copyToRepo" | "notionLine" | "notionLineOne" | "notionSyncNow" | "notionReading" | "notionIdle" | "notionJump" | "notionConnect" | "notionNeeds" | "notionOpen"
  | "notionSyncing" | "notionSynced" | "notionWaiting" | "notionEdited" | "justNow" | "tryAgain" | "done"
  | "edit" | "draftFound" | "draftRestore" | "draftDiscard" | "taskFailed"
  | "fromNotion" | "syncedWhen" | "openInNotion" | "notionSection"
  | "modes" | "byType" | "bySite" | "byFolder" | "staleTitle" | "staleBody" | "staleBodyOne" | "staleBodyLater" | "draftUpdate" | "markReviewed" | "updating" | "stop" | "dupOf" | "openDup" | "inRules" | "andMore" | "sortAgent" | "sorting" | "starterReady" | "starterReadyBody" | "starterReadyBodyOne" | "starterDrafting" | "starterDraftingBody"
> = {
  en: {
    docs: "Docs",
    search: "Search docs",
    searchLabel: "Search titles and text",
    clear: "Clear search",
    setup: "Repository setup",
    reload: "Reload",
    loadFailed: "Couldn’t read the docs: {error}",
    loadFailedTitle: "Couldn’t read the docs",
    pick: "Pick a doc on the left.",
    missing: "{path} isn’t in the repository yet.",
    accepted: "Added to {id} · {title}. Ship it from there.",
    wikiSaved: "Saved to the wiki.",
    open: "Open {id}",
    dismissed: "Dismissed the change to {path}.",
    undo: "Undo",
    otherChanges: "Other changes to this doc",
    change: "From {id}",
    startTitle: "No docs yet",
    startHelp: "Threadline can draft a README and a short overview from the code and the map. You review each file before it’s added.",
    startDraft: "Draft starter docs",
    startSetup: "Choose folders",
    health: "Docs health",
    review: "To review",
    reviewLabel: "To review: {n}",
    reviewMenu: "Docs to review",
    more: "More",
    tidy: "Tidy",
    countsNotion: "Notion {n}",
    countsConfluence: "Confluence {n}",
    metaShow: "Show repo meta",
    notion: "Notion",
    fromNotion: "Read from Notion. Edits made there come in with the next sync.",
    syncedWhen: "Synced {when}",
    openInNotion: "Open in Notion",
    notionSection: "Notion pages",
    newPage: "New page",
    moveToNotion: "Move to Notion",
    copyToRepo: "Copy into repo",
    notionLine: "Notion · {n} pages · Synced {when}",
    notionLineOne: "Notion · 1 page · Synced {when}",
    notionSyncNow: "Sync now",
    confluenceLine: "Confluence · {n} pages · Synced {when}",
    confluenceLineOne: "Confluence · 1 page · Synced {when}",
    confluenceSyncNow: "Sync Confluence",
    confluenceReading: "Confluence · Reading…",
    confluenceConnect: "Connect Confluence",
    confluenceNeeds: "Confluence needs a look",
    confluenceOpen: "Open Settings → Confluence",
    notionReading: "Notion · Syncing…",
    notionIdle: "Notion · nothing read yet",
    notionJump: "Show the Notion pages in the list",
    notionConnect: "Connect Notion",
    notionNeeds: "Notion needs a look",
    notionOpen: "Notion settings: the workspace, the pages read and where docs are published",
    notionSyncing: "Syncing to Notion…",
    notionSynced: "Synced to Notion · {when}",
    notionWaiting: "Waiting to sync to Notion",
    notionEdited: "Edited",
    justNow: "just now",
    tryAgain: "Try again",
    done: "Done",
    edit: "Edit",
    draftFound: "Edits to this doc from {when} weren’t saved.",
    draftRestore: "Restore them",
    draftDiscard: "Discard",
    taskFailed: "The file changed on disk, so the box wasn’t ticked. It was read again.",
    total: "{n} docs",
    totalOne: "1 doc",
    dupesOne: "1 looks like a duplicate",
    stale: "{n} may be out of date",
    unsorted: "{n} unsorted",
    dupes: "{n} look like duplicates",
    uncovered: "{n} of {total} screens without docs",
    metaHidden: "{n} repo meta hidden",
    metaShown: "Hide repo meta",
    showAll: "Show all docs",
    pinsStale: "{n} paragraphs out of date",
    pinsStaleOne: "1 paragraph out of date",
    generatedTag: "Generated",
    generatedTagHelp: "Written from the code and kept current; your text above or below the markers stays",
    score: "Health {n}",
    askCrumb: "Ask",
    readingCode: "Reading the code…",
    readingCodeHelp: "The reference pages and the wiki are being written from the code in the background. Everything else works meanwhile.",
    filtering: "Showing: {what}",
    scoreLabel: "Docs health {n} of 100. Show the breakdown and gaps",
    part_coverage: "Coverage",
    part_freshness: "Freshness",
    part_links: "Links",
    part_duplicates: "Copies",
    part_orphans: "Orphans",
    byPurpose: "Purpose",
    modes: "Group docs",
    byType: "Type",
    bySite: "Site",
    byFolder: "Folders",
    byWiki: "Wiki",
    askDocs: "Ask",
    exportSite: "Export site",
    wikiTitle: "Tables and diagrams only so far",
    wikiBody: "This page is written from the code and kept current. An agent can draft the text above it: what this part is for and how it works. You review the draft before it’s saved.",
    wikiBodyTour: "This reading path comes from how the areas depend on each other. An agent can draft a short welcome above it. You review the draft before it’s saved.",
    wikiDraft: "Draft the text",
    wikiRedraft: "Draft the text again",
    wikiDrafting: "Drafting the text…",
    closePeek: "Close the code",
    staleTitle: "May be out of date",
    staleBody: "{files} files it points at changed in {commits} commits since it was last edited.",
    staleBodyOne: "A file it points at changed in {commits} commits since it was last edited.",
    staleBodyLater: "A file it points at changed in a later commit.",
    draftUpdate: "Draft update",
    markReviewed: "Mark as up to date",
    updating: "Drafting an update…",
    stop: "Stop",
    dupOf: "Looks like a duplicate of {title}",
    openDup: "Open it",
    inRules: "Layer and links in Rules",
    andMore: "and {n} more",
    sortAgent: "Sort with agent",
    starterReady: "Starter docs are ready",
    starterReadyBody: "{n} docs wait in {id}: {list}. Ship it to add them to the repository.",
    starterReadyBodyOne: "1 doc waits in {id}: {list}. Ship it to add it to the repository.",
    starterDrafting: "Drafting starter docs…",
    starterDraftingBody: "An agent is reading the code and the map to write a README, an overview and a page per map area. You review them before anything is added.",
    sorting: "Sorting…",
  },
  ko: {
    docs: "문서",
    search: "문서 검색",
    searchLabel: "제목과 내용 검색",
    clear: "검색 지우기",
    setup: "저장소 설정",
    reload: "다시 불러오기",
    loadFailed: "문서를 읽지 못했어요: {error}",
    loadFailedTitle: "문서를 읽지 못했어요",
    pick: "왼쪽에서 문서를 골라 주세요.",
    missing: "{path} 문서는 아직 저장소에 없어요.",
    accepted: "{id} · {title}에 넣었어요. 거기서 출시해 주세요.",
    wikiSaved: "위키에 저장했어요.",
    open: "{id} 열기",
    dismissed: "{path} 변경을 닫았어요.",
    undo: "되돌리기",
    otherChanges: "이 문서의 다른 변경",
    change: "{id}에서",
    startTitle: "아직 문서가 없어요",
    startHelp: "코드와 지도로 README와 짧은 개요를 만들 수 있어요. 파일마다 확인한 뒤에 추가돼요.",
    startDraft: "시작 문서 만들기",
    startSetup: "폴더 고르기",
    health: "문서 상태",
    review: "살펴볼 것",
    reviewLabel: "살펴볼 것 {n}개",
    reviewMenu: "살펴볼 문서",
    more: "더 보기",
    tidy: "정리",
    countsNotion: "Notion {n}개",
    countsConfluence: "Confluence {n}개",
    metaShow: "저장소 메타 보기",
    notion: "Notion",
    fromNotion: "Notion에서 가져왔어요. Notion에서 수정하면 다음 동기화 때 반영돼요.",
    syncedWhen: "{when} 동기화",
    openInNotion: "Notion에서 열기",
    notionSection: "Notion 문서",
    newPage: "새 문서",
    moveToNotion: "Notion으로 옮기기",
    copyToRepo: "저장소로 복사",
    notionLine: "Notion · 문서 {n}개 · {when} 동기화",
    notionLineOne: "Notion · 문서 1개 · {when} 동기화",
    notionSyncNow: "지금 동기화",
    confluenceLine: "Confluence · 페이지 {n}개 · {when} 동기화",
    confluenceLineOne: "Confluence · 페이지 1개 · {when} 동기화",
    confluenceSyncNow: "Confluence 동기화",
    confluenceReading: "Confluence · 읽는 중…",
    confluenceConnect: "Confluence 연결",
    confluenceNeeds: "Confluence 확인 필요",
    confluenceOpen: "설정 → Confluence 열기",
    notionReading: "Notion · 동기화 중…",
    notionIdle: "Notion · 아직 읽은 문서 없음",
    notionJump: "목록에서 Notion 문서 보기",
    notionConnect: "Notion 연결",
    notionNeeds: "Notion 확인 필요",
    notionOpen: "Notion 설정: 워크스페이스, 읽는 문서, 게시할 곳",
    notionSyncing: "Notion에 동기화 중…",
    notionSynced: "Notion에 동기화됨 · {when}",
    notionWaiting: "Notion 동기화 대기 중",
    notionEdited: "수정됨",
    justNow: "방금",
    tryAgain: "다시 시도",
    done: "완료",
    edit: "편집",
    draftFound: "{when}에 이 문서를 수정한 내용이 저장되지 않았어요.",
    draftRestore: "되살리기",
    draftDiscard: "버리기",
    taskFailed: "디스크의 파일이 바뀌어서 체크하지 못했어요. 다시 읽었어요.",
    total: "문서 {n}개",
    totalOne: "문서 1개",
    dupesOne: "중복으로 보임 1",
    stale: "오래됐을 수 있음 {n}",
    unsorted: "미분류 {n}",
    dupes: "중복으로 보임 {n}",
    uncovered: "문서 없는 화면 {n}/{total}",
    metaHidden: "저장소 메타 {n}개 숨김",
    metaShown: "저장소 메타 숨기기",
    showAll: "문서 모두 보기",
    pinsStale: "오래된 문단 {n}",
    pinsStaleOne: "오래된 문단 1",
    generatedTag: "자동 생성",
    generatedTagHelp: "코드에서 만들고 계속 맞춰요. 표시 위아래에 쓴 내용은 남아요",
    score: "상태 {n}점",
    askCrumb: "묻기",
    readingCode: "코드 읽는 중…",
    readingCodeHelp: "코드에서 레퍼런스와 위키를 만들고 있어요. 그동안 다른 일은 그대로 할 수 있어요.",
    filtering: "{what}만 보는 중",
    scoreLabel: "문서 상태 100점 중 {n}. 세부 점수와 빈칸 보기",
    part_coverage: "범위",
    part_freshness: "최신성",
    part_links: "링크",
    part_duplicates: "중복",
    part_orphans: "외딴 문서",
    byPurpose: "목적",
    modes: "문서 묶기",
    byType: "종류",
    bySite: "사이트",
    byFolder: "폴더",
    byWiki: "위키",
    askDocs: "묻기",
    exportSite: "사이트 내보내기",
    wikiTitle: "아직 표와 그림만 있어요",
    wikiBody: "이 문서는 코드에서 만들고 계속 맞춰요. 에이전트가 이 부분이 무엇을 하고 어떻게 동작하는지 설명하는 글을 그 위에 쓸 수 있어요. 저장하기 전에 확인해요.",
    wikiBodyTour: "이 읽는 순서는 영역끼리 기대는 관계에서 나와요. 에이전트가 그 위에 짧은 안내를 쓸 수 있어요. 저장하기 전에 확인해요.",
    wikiDraft: "글 만들기",
    wikiRedraft: "글 다시 만들기",
    wikiDrafting: "글을 만드는 중…",
    closePeek: "코드 닫기",
    staleTitle: "오래됐을 수 있음",
    staleBody: "마지막 수정 뒤 이 문서가 가리키는 파일 {files}개가 커밋 {commits}개에서 바뀌었어요.",
    staleBodyOne: "마지막 수정 뒤 이 문서가 가리키는 파일이 커밋 {commits}개에서 바뀌었어요.",
    staleBodyLater: "이 문서가 가리키는 파일이 나중 커밋에서 바뀌었어요.",
    draftUpdate: "수정안 만들기",
    markReviewed: "최신으로 표시",
    updating: "수정안을 만드는 중…",
    stop: "멈추기",
    dupOf: "{title} 문서와 중복으로 보여요",
    openDup: "열기",
    inRules: "규칙에서 층과 연결 보기",
    andMore: "외 {n}개",
    sortAgent: "에이전트로 정리",
    starterReady: "시작 문서 준비 완료",
    starterReadyBody: "{id}에 문서 {n}개가 기다리고 있어요: {list}. 출시하면 저장소에 추가돼요.",
    starterReadyBodyOne: "{id}에 문서 1개가 기다리고 있어요: {list}. 출시하면 저장소에 추가돼요.",
    starterDrafting: "시작 문서를 만드는 중…",
    starterDraftingBody: "에이전트가 코드와 지도를 읽고 README, 개요, 지도 영역별 문서를 쓰고 있어요. 추가하기 전에 확인해요.",
    sorting: "정리하는 중…",
  },
};

const UNDO_MS = 10_000;
const CLICK_TO_EDIT_MAX = 120_000;

/** Words from a block that read the same in the rendered doc, to find and scroll to it. */
function jumpText(block: string): string {
  const plain = block.replace(/^#+\s*/, "").replace(/[`*_]/g, "").replace(/\[([^\]]*)\]\([^)]*\)/g, "$1");
  return plain.split(/\s+/).slice(0, 6).join(" ");
}
const MODE = "threadline.docs.mode";
const META = "threadline.docs.meta";

function useDebounced(value: string, ms: number) {
  const [v, setV] = useState(value);
  useEffect(() => {
    const id = window.setTimeout(() => setV(value), ms);
    return () => window.clearTimeout(id);
  }, [value, ms]);
  return v;
}

/** Room left above a heading jumped to: the bar of a Notion page or the editor stays at the top of the pane. */
const BAR = 52;

/** Scrolls only the doc pane; scrollIntoView would also shift the app's fixed panels. */
function reveal(pane: HTMLElement | null, el: Element | null | undefined, center = false) {
  if (!pane || !el) return;
  const top = el.getBoundingClientRect().top - pane.getBoundingClientRect().top + pane.scrollTop;
  pane.scrollTo({ top: Math.max(0, center ? top - pane.clientHeight / 3 : top - BAR) });
}

function highlight(pane: HTMLElement | null, root: HTMLElement | null, query: string) {
  const registry = (globalThis.CSS as { highlights?: Map<string, unknown> } | undefined)?.highlights;
  if (!registry) return;
  registry.delete("doc-search");
  const q = query.trim().toLowerCase();
  if (!root || !q || typeof Highlight === "undefined") return;
  const ranges: Range[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node && ranges.length < 200; node = walker.nextNode()) {
    const value = (node.textContent ?? "").toLowerCase();
    for (let at = value.indexOf(q); at >= 0; at = value.indexOf(q, at + q.length)) {
      const r = new Range();
      r.setStart(node, at);
      r.setEnd(node, at + q.length);
      ranges.push(r);
    }
  }
  if (ranges.length === 0) return;
  registry.set("doc-search", new Highlight(...ranges));
  const hit = ranges[0]?.startContainer.parentElement;
  hit?.closest('[data-folded="true"]')?.querySelector<HTMLElement>("[data-unfold]")?.click();
  window.requestAnimationFrame(() => reveal(pane, hit, true));
}

/** The doc as it reads, worked out once per text: a re-render of the screen around it costs nothing. */
const DocText = memo(function DocText({ source, ctx, marks, onToggleTask }: { source: string; ctx: DocContext; marks?: (raw: string) => ReactNode; onToggleTask?: (n: number) => void }) {
  return <DocMarkdown source={source} ctx={ctx} marks={marks} variant="page" onToggleTask={onToggleTask} />;
});

function StaleCard({ doc, drafting, busy, onUpdate, onReviewed, onStop }: { doc: DocEntry; drafting: DocDraft | null; busy: boolean; onUpdate: () => void; onReviewed: () => void; onStop: () => void }) {
  const t = useT(text);
  const stale = doc.stale;
  if (!stale) return null;
  const shown = stale.files.slice(0, 3);
  return (
    <section className={`${styles.callout} ${styles.staleCard}`} aria-label={t("staleTitle")}>
      <span className={styles.calloutIcon} aria-hidden>
        <Icon name="clock" size={14} />
      </span>
      <div className={styles.calloutText}>
        <span className={styles.calloutTitle}>{t("staleTitle")}</span>
        <span className={styles.calloutBody}>{stale.commits <= 1 ? t("staleBodyLater") : stale.files.length === 1 ? t("staleBodyOne", { commits: stale.commits }) : t("staleBody", { files: stale.files.length, commits: stale.commits })}</span>
        <span className={styles.calloutFiles}>
          {shown.map((f) => (
            <code key={f} className={styles.ref} title={f}>
              {f}
            </code>
          ))}
          {stale.files.length > shown.length && <span className={styles.calloutBody}>{t("andMore", { n: stale.files.length - shown.length })}</span>}
        </span>
      </div>
      <div className={styles.calloutActions}>
        {drafting ? (
          <>
            <span className={styles.working}>{t("updating")}</span>
            <Button kind="ghost" onClick={onStop}>
              {t("stop")}
            </Button>
          </>
        ) : (
          <>
            <Button kind="ghost" disabled={busy} onClick={onReviewed}>
              {t("markReviewed")}
            </Button>
            <Button kind="primary" disabled={busy} onClick={onUpdate}>
              {t("draftUpdate")}
            </Button>
          </>
        )}
      </div>
    </section>
  );
}

export function DocsScreen({ repo, path: routePath, anchor: routeAnchor, view, q, db }: { repo: RepoInfo; path?: string; anchor?: string; view?: "health" | "ask" | "notion"; q?: string; db?: string }) {
  const t = useT(text);
  const kindLabel = useKindLabel();
  const purposeLabel = usePurposeLabel();
  const go = useRoute((s) => s.go);
  const openSetup = useSetupDialog((s) => s.setOpen);
  const docs = useDocs(repo.path);
  const actions = useDocActions(repo.path);
  const { draft, stop, dismiss, restore } = actions;
  const [query, setQuery] = useState("");
  const debounced = useDebounced(query, 180);
  const search = useDocSearch(repo.path, debounced);
  const [mark, setMark] = useState<{ path: string; query: string } | null>(null);
  const [anchor, setAnchor] = useState<string | null>(routeAnchor ?? null);
  const [picked, setPicked] = useState<string | null>(null);
  const [accepted, setAccepted] = useState<FeatureView | null>(null);
  const [undo, setUndo] = useState<PendingDocChange | null>(null);
  const [savedWiki, setSavedWiki] = useState(false);
  const [mode, setModeState] = useState<NavMode>(() => (localStorage.getItem(MODE) as NavMode | null) ?? "type");
  const [showMeta, setShowMeta] = useState(() => localStorage.getItem(META) === "1");
  const [filter, setFilter] = useState<DocFilter>("all");
  const searchRef = useRef<HTMLInputElement>(null);
  const articleRef = useRef<HTMLElement>(null);
  const paneRef = useRef<HTMLDivElement>(null);
  const { map, features } = useIa(repo.path);

  const all = useMemo(() => docs.data?.docs ?? [], [docs.data]);
  const site = docs.data?.site ?? null;
  const wiki = useMemo(() => docs.data?.wiki ?? [], [docs.data]);
  const [peek, setPeek] = useState<{ path: string; line: number } | null>(null);
  const health = docs.data?.health;
  const pending = useMemo(() => openChanges(docs.data?.pending ?? []), [docs.data]);
  const drafts = docs.data?.drafts ?? [];
  const known = useMemo(() => new Set(all.map((d) => d.path)), [all]);
  const notion = useNotion(repo.path);
  useNotionAutoSync(repo.path, notion.data);
  // Pages read from Notion sit in their own tree, the way Notion nests them, so the lists of repository docs leave them out.
  const confluence = useConfluence(repo.path);
  const confluenceActions = useConfluenceActions(repo.path);
  useConfluenceAutoSync(repo.path, confluence.data);
  const outside = useMemo(() => new Set([...(notion.data?.docs ?? []), ...(confluence.data?.docs ?? [])].map((d) => d.path)), [notion.data, confluence.data]);
  // Every count on this screen is counted from the docs the list can show, so the strip, the menu and the groups agree.
  const listed = useMemo(() => all.filter((d) => !outside.has(d.path) && !(partOf(d.path) && known.has(partOf(d.path) ?? ""))), [all, outside, known]);
  const parts = useMemo(() => {
    const out = new Map<string, DocEntry[]>();
    for (const d of all) {
      const parent = partOf(d.path);
      if (parent && known.has(parent)) out.set(parent, [...(out.get(parent) ?? []), d]);
    }
    return out;
  }, [all, known]);
  const visible = useMemo(() => filterDocs(listed.filter((d) => showMeta || d.kind !== "meta" || d.placed === "guess" || filter !== "all"), filter), [listed, showMeta, filter]);
  const groups = useMemo(() => byKind(visible, showMeta || filter !== "all"), [visible, showMeta, filter]);
  const counted = useMemo(() => all.filter((d) => !outside.has(d.path)), [all, outside]);
  // The parts of a split reference page are one document: the score counts the page, not each part.
  const whole = useMemo(() => all.filter((d) => !(partOf(d.path) && known.has(partOf(d.path) ?? ""))), [all, known]);
  const tally = useMemo(() => docCounts(listed), [listed]);
  const purposes = useMemo(() => byPurpose(visible), [visible]);
  const score = docs.data?.score ?? null;
  const showHealth = view === "health" && !!score;
  // The Notion form lives in Settings now; an older link or a remembered view that asks for it here is taken there.
  useEffect(() => {
    if (view === "notion") go({ name: "settings", at: "notion" });
  }, [view, go]);
  const [making, setMaking] = useState<NewPageMode | null>(null);
  const navMode: NavMode = (mode === "site" && !site) || (mode === "wiki" && wiki.length === 0) ? "type" : mode;
  const setMode = (m: NavMode) => {
    localStorage.setItem(MODE, m);
    setModeState(m);
  };
  const toggleMeta = () => {
    localStorage.setItem(META, showMeta ? "0" : "1");
    setShowMeta(!showMeta);
  };

  const readme = all.find((d) => /^readme\.[a-z]+$/i.test(d.path)) ?? null;
  const fallback = readme?.path ?? visible[0]?.path ?? pending[0]?.change.path ?? all[0]?.path ?? null;
  const chosen = routePath && (known.has(routePath) || wiki.some((p) => p.path === routePath) || pending.some((p) => p.change.path === routePath)) ? routePath : routePath && docs.isLoading ? routePath : fallback;
  const path = chosen;
  const changes = path ? openChanges(pending, path) : [];
  const change = changes.find((c) => changeKey(c) === picked) ?? changes[0] ?? null;
  const exists = path ? known.has(path) || wiki.some((p) => p.path === path) : false;
  const doc = useDoc(repo.path, exists ? path : null, all.find((d) => d.path === path)?.changed_ms);
  const current = exists ? (doc.isSuccess ? doc.data : undefined) : null;
  const entry = all.find((d) => d.path === path) ?? null;
  const title = entry?.title ?? wiki.find((p) => p.path === path)?.title ?? path ?? "";
  const dup = entry?.dup_of ? all.find((d) => d.path === entry.dup_of) : null;
  const wikiPage = wiki.find((p) => p.path === path) ?? null;
  const updating = drafts.find((d) => d.doc === path && d.state === "drafting") ?? null;
  const docPins = docs.data?.pins.find((p) => p.path === path);
  const pinMutate = actions.pin.mutate;
  const onPinOp = useCallback((op: DocPinOp) => void (path && pinMutate({ path, op })), [path, pinMutate]);
  const marks = usePinMarks(docPins, actions.pin.isPending, !!updating, onPinOp);
  const check = useDocCheck(repo.path, view === "health");
  const notionDoc = notion.data?.docs.find((d) => d.path === path) ?? null;
  const asPage = !!notionDoc && changes.length === 0;
  const confluenceDoc = confluence.data?.docs.find((d) => d.path === path) ?? null;
  const pageVersion = notionDoc ? `${notionDoc.edited}:${notionDoc.synced_ms}:${notionDoc.pending_ms ?? ""}` : null;
  const page = useNotionPage(repo.path, asPage ? path : null, pageVersion);
  const notionPage = page.data;
  const client = useQueryClient();
  const notionActions = useNotionActions(repo.path);
  const [typing, setTyping] = useState(false);
  const sentToNotion = useCallback((v: NotionView | undefined) => v && client.setQueryData(notionKeys.view(repo.path), v), [client, repo.path]);
  const notionEditable = !!notionDoc && !!page.data && notionDoc.state !== "changed_in_notion" && notionDoc.state !== "gone";
  // A page sent to Notion is waiting only while its edits are; a copy changed some other way still asks to be published.
  const waiting = !!notionDoc && notionDoc.pending_ms != null;
  const checkTodo = useCallback(
    (block: string, checked: boolean) => {
      const now = page.data;
      if (!now || !path) return;
      const blocks = withChecked(now.blocks as Block[], block, checked);
      client.setQueryData([...notionKeys.page(repo.path, path), pageVersion], { ...now, blocks });
      void call("notion.save_page", { repo: repo.path, path, blocks }).then(sentToNotion, () => void page.refetch());
    },
    [client, page, path, pageVersion, repo.path, sentToNotion],
  );
  const showDb = !view && db ? (notion.data?.databases.find((d) => d.id === db) ?? null) : null;
  const workspace = notion.data?.connection.workspace ?? null;
  const openDatabase = useCallback((id: string) => go({ name: "docs", db: id }), [go]);

  const [editing, setEditing] = useState<{ path: string; at: { x: number; y: number } | null; restore?: string } | null>(null);
  // What was just saved shows at once; it steps aside when the file is read again.
  const [local, setLocal] = useState<{ path: string; text: string; over: string | null | undefined } | null>(null);
  const [taskNote, setTaskNote] = useState(false);
  const [draftSeen, setDraftSeen] = useState(0);
  const shown = local && local.path === path && local.over === current ? local.text : current;
  const editable = !!entry && !change && !notionDoc && !confluenceDoc && typeof shown === "string" && /\.(md|markdown)$/i.test(path ?? "");
  const isEditing = editable && editing?.path === path;
  // A generated page is rewritten from the code and a very long one is slow to open in the editor: those are edited from the Edit button only.
  const clickToEdit = editable && !entry?.generated && typeof shown === "string" && shown.length < CLICK_TO_EDIT_MAX;
  const kept = useMemo(() => (draftSeen >= 0 && editable && !isEditing && path && typeof shown === "string" ? readDraft(repo.path, path) : null), [editable, isEditing, path, shown, repo.path, draftSeen]);
  const unsaved = kept && kept.text !== shown ? kept : null;
  const pages = useMemo(() => all.filter((d) => d.path !== path).map((d) => ({ path: d.path, title: d.title || d.path })), [all, path]);
  const saved = useCallback(
    (p: string, textNow: string) => {
      setLocal({ path: p, text: textNow, over: current });
    },
    [current],
  );
  const { refetch: refetchDocs } = docs;
  const { refetch: refetchDoc } = doc;
  const leaveEditor = useCallback(() => {
    setEditing(null);
    void refetchDocs();
    void refetchDoc();
  }, [refetchDocs, refetchDoc]);
  const tickTask = useCallback((n: number) => {
    if (!path || typeof shown !== "string") return;
    const next = toggleTask(shown, n);
    if (next === null) return;
    setTaskNote(false);
    setLocal({ path, text: next, over: current });
    void call("docs.save", { repo: repo.path, path, text: next, base: contentHash(shown) }).then(
      (r) => {
        if (r.saved) return;
        setLocal(null);
        setTaskNote(true);
        void refetchDoc();
      },
      () => {
        setLocal(null);
        setTaskNote(true);
      },
    );
  }, [path, shown, current, repo.path, refetchDoc]);
  const notionPages = useMemo(() => (notion.data?.docs ?? []).filter((d) => d.path !== path).map((d) => ({ path: d.url, title: d.title })), [notion.data, path]);
  const startNotionEdit = (e: React.MouseEvent) => {
    if (!notionEditable || !path || editing?.path === path) return;
    const el = e.target instanceof Element ? e.target : null;
    if (!el || el.closest("a, button, input, select, textarea, summary, section, [role='button'], [role='img']")) return;
    if (window.getSelection()?.isCollapsed === false) return;
    setEditing({ path, at: { x: e.clientX, y: e.clientY } });
  };
  const startEdit = (e: React.MouseEvent) => {
    if (!editable || !path || isEditing) return;
    const el = e.target instanceof Element ? e.target : null;
    if (!el || el.closest("a, button, input, select, textarea, summary, [role='button'], [role='img']")) return;
    if (window.getSelection()?.isCollapsed === false) return;
    setEditing({ path, at: { x: e.clientX, y: e.clientY } });
  };

  const open = useCallback(
    (next: string, needle?: string) => {
      setMark(needle ? { path: next, query: needle } : null);
      setAnchor(null);
      setPeek(null);
      setPicked(null);
      if (next !== path || view || db) go({ name: "docs", path: next });
    },
    [go, path, view, db],
  );

  const scrollTo = useCallback((id: string) => {
    const root = articleRef.current;
    needInDoc(root, { anchor: id });
    const ids = Array.from(root?.querySelectorAll("[id]") ?? [], (e) => e.id);
    const found = findHeading(ids, id);
    reveal(paneRef.current, found ? root?.querySelector(`[id="${CSS.escape(found)}"]`) : null);
    return !!found;
  }, []);

  const body = useMemo(() => (typeof shown === "string" && !notionDoc && !confluenceDoc ? withTitle(docBody(shown), title) : null), [shown, title, notionDoc, confluenceDoc]);
  const [outline] = useState(createOutline);
  const jump = useCallback(
    (id: string) => {
      const el = outline.pick(id);
      if (el?.isConnected) reveal(paneRef.current, el);
      else scrollTo(id);
    },
    [outline, scrollTo],
  );

  const ctx: DocContext = useMemo(
    () => ({
      repo: repo.path,
      path: path ?? "",
      openDoc: (p, a) => {
        if (p === path) {
          if (a) scrollTo(a);
          return;
        }
        open(p);
        setAnchor(a);
      },
      scrollTo,
      openFile: (p, line) => setPeek({ path: p, line }),
    }),
    [repo.path, path, open, scrollTo],
  );

  const routeKey = `${routePath ?? ""}#${routeAnchor ?? ""}`;
  const [seenRoute, setSeenRoute] = useState(routeKey);
  if (routeKey !== seenRoute) {
    setSeenRoute(routeKey);
    if (routeAnchor) setAnchor(routeAnchor);
  }

  useEffect(() => {
    if (!undo) return;
    const id = window.setTimeout(() => setUndo(null), UNDO_MS);
    return () => window.clearTimeout(id);
  }, [undo]);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.metaKey || e.ctrlKey) && e.key.toLowerCase() === "f") {
        e.preventDefault();
        searchRef.current?.focus();
        searchRef.current?.select();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const sideRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const side = sideRef.current;
    const el = side?.querySelector('[aria-current="true"]');
    if (!side || !el) return;
    const top = el.getBoundingClientRect().top - side.getBoundingClientRect().top;
    if (top < 80 || top > side.clientHeight - 40) side.scrollTo({ top: side.scrollTop + top - side.clientHeight / 3 });
  }, [path, mode, docs.data]);

  const topOf = useRef<string | null>(null);
  const ready = current !== undefined || !!change;
  useEffect(() => {
    if (!ready) return;
    const frame = window.requestAnimationFrame(() => {
      if (anchor) {
        const moved = !scrollTo(anchor) && path && parts.has(path) && typeof current === "string" ? movedAnchor(current, path, anchor) : null;
        if (moved) go({ name: "docs", path: moved.path, anchor: moved.anchor });
      } else if (topOf.current !== path) paneRef.current?.scrollTo({ top: 0 });
      topOf.current = path;
      const query = mark && mark.path === path ? mark.query : "";
      if (query.trim()) needInDoc(articleRef.current, { text: query.trim() });
      highlight(paneRef.current, articleRef.current, query);
    });
    return () => window.cancelAnimationFrame(frame);
  }, [ready, anchor, mark, path, scrollTo, current, change, parts, go]);

  const askExamples = useMemo(() => [...new Set(listed.flatMap((d) => d.areas))].slice(0, 3), [listed]);
  const [tidying, setTidying] = useState(false);
  const [exporting, setExporting] = useState(false);
  const { open: moreOpen, setOpen: setMoreOpen, root: moreRoot, button: moreButton } = usePopover<HTMLSpanElement>();
  const { open: reviewOpen, setOpen: setReviewOpen, root: reviewRoot, button: reviewButton } = usePopover<HTMLSpanElement>();
  const tidyCount = useTidy(repo.path).data?.proposals.length ?? 0;
  const [notionJump, setNotionJump] = useState(0);
  const notionOn = notion.data?.connection.state === "connected" && notion.data.sources.length > 0;
  const notionIssue = !!(notion.data?.issue || notion.data?.connection.issue);
  const confluenceOn = confluence.data?.connection.state === "connected" && confluence.data.sources.length > 0;
  const confluenceIssue = !!(confluence.data?.issue || confluence.data?.connection.issue);
  const inMore = (fn: () => void) => () => {
    setMoreOpen(false);
    fn();
  };
  const onDismissed = (p: PendingDocChange) => {
    dismiss.mutate({ id: p.feature, path: p.change.path }, { onSuccess: () => setUndo(p) });
  };

  const header = (
    <>
      <ScreenHeader crumbs={showDb ? [{ label: t("docs"), to: { name: "docs" } }, { label: showDb.title }] : showHealth ? [{ label: t("docs"), to: { name: "docs", path: path ?? undefined } }, { label: t("health") }] : view === "ask" ? [{ label: t("docs"), to: { name: "docs", path: path ?? undefined } }, { label: t("askCrumb") }] : path && all.length + pending.length > 0 ? [{ label: t("docs"), to: { name: "docs" } }, { label: title }] : [{ label: t("docs") }]} right={
            <>
              {all.length > 0 && (
                <Button kind="ghost" icon={<Icon name="plus" size={14} />} onClick={() => setMaking({ kind: "new" })}>
                  {t("newPage")}
                </Button>
              )}
              {all.length > 0 && tidyCount > 0 && <TidyButton repo={repo.path} onOpen={() => setTidying(true)} />}
              <span className={styles.menuWrap} ref={moreRoot}>
                <Button ref={moreButton} kind="ghost" className={styles.moreButton} aria-label={t("more")} title={t("more")} aria-haspopup="menu" aria-expanded={moreOpen} icon={<Icon name="more" size={14} />} onClick={() => setMoreOpen(!moreOpen)} />
                {moreOpen && (
                  <span className={styles.menu} role="menu" aria-label={t("more")}>
                    {all.length > 0 && (
                      <button role="menuitem" className={styles.menuItem} onClick={inMore(() => setTidying(true))}>
                        <Icon name="tidy" size={14} />
                        <span className={styles.menuLabel}>{t("tidy")}</span>
                        {tidyCount > 0 && <span className={styles.menuCount}>{tidyCount}</span>}
                      </button>
                    )}
                    {tally.unsorted > 0 && (
                      <button role="menuitem" className={styles.menuItem} disabled={docs.data?.sorting || actions.sort.isPending} onClick={inMore(() => actions.sort.mutate())}>
                        <Icon name="rotate" size={14} />
                        <span className={styles.menuLabel}>{docs.data?.sorting ? t("sorting") : t("sortAgent")}</span>
                      </button>
                    )}
                    {all.length > 0 && (
                      <button role="menuitem" className={styles.menuItem} onClick={inMore(() => setExporting(true))}>
                        <Icon name="globe" size={14} />
                        <span className={styles.menuLabel}>{t("exportSite")}</span>
                      </button>
                    )}
                    {tally.meta > 0 && (
                      <button role="menuitemcheckbox" aria-checked={showMeta} className={styles.menuItem} onClick={inMore(toggleMeta)}>
                        <Icon name="eyes" size={14} />
                        <span className={styles.menuLabel}>{t("metaShow")}</span>
                        <span className={styles.menuCount}>{tally.meta}</span>
                        {showMeta && <Icon name="check" size={12} />}
                      </button>
                    )}
                    {all.length > 0 && <span className={styles.menuRule} role="separator" />}
                    <button role="menuitem" className={styles.menuItem} title={t("notionOpen")} onClick={inMore(() => go({ name: "settings", at: "notion" }))}>
                      <Icon name="settings" size={14} />
                      <span className={styles.menuLabel}>
                        {notionIssue
                          ? t("notionNeeds")
                          : notionOn && notion.data
                            ? notion.data.syncing
                              ? t("notionReading")
                              : t.plural(notion.data.docs.length, "notionLineOne", "notionLine", { when: notion.data.synced_ms ? ago(notion.data.synced_ms) : "…" })
                            : notion.data?.connection.state === "connected"
                              ? notion.data.syncing
                                ? t("notionReading")
                                : t("notionIdle")
                              : t("notionConnect")}
                      </span>
                      {notionIssue && <span className={styles.youDot} aria-hidden />}
                    </button>
                    {notionOn && notion.data && (
                      <button role="menuitem" className={styles.menuItem} disabled={notion.data.syncing || notion.data.pushing || notionActions.sync.isPending} onClick={inMore(() => notionActions.sync.mutate())}>
                        <Icon name="rotate" size={14} />
                        <span className={styles.menuLabel}>{t("notionSyncNow")}</span>
                      </button>
                    )}
                    <button role="menuitem" className={styles.menuItem} title={t("confluenceOpen")} onClick={inMore(() => go({ name: "settings", at: "confluence" }))}>
                      <Icon name="settings" size={14} />
                      <span className={styles.menuLabel}>
                        {confluenceIssue
                          ? t("confluenceNeeds")
                          : confluenceOn && confluence.data
                            ? confluence.data.syncing
                              ? t("confluenceReading")
                              : t.plural(confluence.data.docs.length, "confluenceLineOne", "confluenceLine", { when: confluence.data.synced_ms ? ago(confluence.data.synced_ms) : "…" })
                            : t("confluenceConnect")}
                      </span>
                      {confluenceIssue && <span className={styles.youDot} aria-hidden />}
                    </button>
                    {confluenceOn && confluence.data && (
                      <button role="menuitem" className={styles.menuItem} disabled={confluence.data.syncing || confluenceActions.sync.isPending} onClick={inMore(() => confluenceActions.sync.mutate())}>
                        <Icon name="rotate" size={14} />
                        <span className={styles.menuLabel}>{t("confluenceSyncNow")}</span>
                      </button>
                    )}
                  </span>
                )}
              </span>
            </>
        }
      />
      {exporting && <SiteExport repo={repo.path} onClose={() => setExporting(false)} />}
      {making && (
        <NewPage
          repo={repo.path}
          mode={making}
          notion={notion.data}
          folder={all.some((d) => d.path.startsWith("docs/")) ? "docs" : ""}
          known={known}
          onClose={() => setMaking(null)}
          onNotion={() => (setMaking(null), go({ name: "settings", at: "notion" }))}
          onDone={(made) => {
            const fresh = making.kind === "new";
            setMaking(null);
            void Promise.all([docs.refetch(), notion.refetch()]).then(() => {
              go({ name: "docs", path: made });
              if (fresh) setEditing({ path: made, at: null });
            });
          }}
        />
      )}
      {tidying && <TidyReview repo={repo.path} from="docs" onClose={() => setTidying(false)} />}
    </>
  );
  const error = actions.wikiDraft.error ?? actions.pin.error ?? actions.regenerate.error ?? actions.gap.error ?? draft.error ?? stop.error ?? search.error ?? actions.file.error ?? actions.reviewed.error ?? actions.update.error ?? actions.start.error ?? actions.sort.error ?? dismiss.error ?? restore.error;
  const clearErrors = () => [actions.wikiDraft, actions.pin, actions.regenerate, actions.gap, draft, stop, actions.file, actions.reviewed, actions.update, actions.start, actions.sort, dismiss, restore].forEach((m) => m.reset());

  if (docs.isLoading) {
    return (
      <>
        {header}
        <div className={styles.layout} aria-busy="true">
          <aside className={styles.side}>
            {[0, 1, 2, 3, 4, 5].map((i) => (
              <span key={i} className={styles.skeletonBar} />
            ))}
          </aside>
          <div className={styles.main}>
            <div className={styles.article}>
              <span className={styles.skeletonTitle} />
              {[0, 1, 2, 3].map((i) => (
                <span key={i} className={styles.skeletonLine} />
              ))}
            </div>
          </div>
        </div>
      </>
    );
  }

  if (docs.isError) {
    return (
      <>
        {header}
        <div className={styles.startPage}>
          <StateCard icon="alert" tone="bad" title={t("loadFailedTitle")} actions={<Button onClick={() => void docs.refetch()}>{t("reload")}</Button>}>
            {docs.error.message}
          </StateCard>
        </div>
      </>
    );
  }

  const starter = drafts.find((d) => d.doc === "" && d.state === "drafting") ?? null;
  const readyStarter = all.length === 0 ? (docs.data?.ready[0] ?? null) : null;
  if (all.length === 0 && pending.length === 0 && (starter || readyStarter)) {
    return (
      <>
        {header}
        <div className={styles.startPage}>
          {readyStarter ? (
            <StateCard
              icon="docs"
              tone="you"
              title={t("starterReady")}
              actions={
                <Button kind="primary" onClick={() => go({ name: "feature", id: readyStarter.feature })}>
                  {t("open", { id: readyStarter.feature })}
                </Button>
              }
            >
              {t.plural(readyStarter.paths.length, "starterReadyBodyOne", "starterReadyBody", { id: readyStarter.feature, list: readyStarter.paths.join(", ") })}
            </StateCard>
          ) : (
            <StateCard
              icon="docs"
              title={t("starterDrafting")}
              actions={
                <Button kind="ghost" onClick={() => starter && stop.mutate(starter.feature)}>
                  {t("stop")}
                </Button>
              }
            >
              {t("starterDraftingBody")}
            </StateCard>
          )}
        </div>
      </>
    );
  }

  const notionStart = (bar: boolean) => (
    <div className={styles.notionStart}>
      <NotionStart bar={bar} repo={repo.path} view={notion.data} onSettings={() => go({ name: "settings", at: "notion" })} />
    </div>
  );

  if (all.length === 0 && pending.length === 0 && drafts.length === 0 && (docs.data?.ready.length ?? 0) === 0) {
    return (
      <>
        {header}
        <div className={styles.startPage}>
          {notionStart(false)}
          <StateCard
            icon="docs"
            title={t("startTitle")}
            actions={
              <>
                <Button kind="primary" disabled={actions.start.isPending} onClick={() => actions.start.mutate()}>
                  {t("startDraft")}
                </Button>
                <Button kind="ghost" onClick={() => openSetup(true)}>
                  {t("startSetup")}
                </Button>
              </>
            }
          >
            {t("startHelp")}
          </StateCard>
          {error && <Notice onDismiss={clearErrors}>{error.message}</Notice>}
        </div>
      </>
    );
  }

  const strip: { key: DocFilter; label: string; n: number; tone?: "you" }[] = [
    ...(tally.stale > 0 ? [{ key: "stale" as const, label: t("stale", { n: tally.stale }), n: tally.stale, tone: "you" as const }] : []),
    ...(tally.pins > 0 ? [{ key: "pins" as const, label: t.plural(tally.pins, "pinsStaleOne", "pinsStale"), n: tally.pins, tone: "you" as const }] : []),
    ...(tally.unsorted > 0 ? [{ key: "unsorted" as const, label: t("unsorted", { n: tally.unsorted }), n: tally.unsorted }] : []),
    ...(tally.dup > 0 ? [{ key: "dup" as const, label: t.plural(tally.dup, "dupesOne", "dupes"), n: tally.dup }] : []),
  ];
  const uncovered = health && health.screens > 0 ? health.screens_without_docs : 0;
  const toReview = strip.reduce((n, s) => n + s.n, 0) + uncovered + (notionIssue ? 1 : 0) + (confluenceIssue ? 1 : 0);
  const inReview = (fn: () => void) => () => {
    setReviewOpen(false);
    fn();
  };
  const counts = [
    t.plural(tally.total, "totalOne", "total", { n: tally.total.toLocaleString() }),
    ...(confluenceOn && confluence.data ? [t("countsConfluence", { n: confluence.data.docs.length })] : []),
  ].join(" · ");

  return (
    <>
      {header}
      <div className={styles.page}>
        <div className={styles.strip} role="toolbar" aria-label={t("health")}>
          {score && (
            <button
              className={styles.scoreButton}
              aria-pressed={showHealth}
              aria-label={t("scoreLabel", { n: score.score })}
              title={score.parts.map((p) => `${t(`part_${p.part}`)} ${p.points}/${p.weight}`).join(" · ")}
              onClick={() => go(showHealth ? { name: "docs", path: path ?? undefined } : { name: "docs", path: path ?? undefined, view: "health" })}
            >
              <span className={`${styles.bandDot} ${styles[`band_${band(score.score)}`]}`} aria-hidden />
              <span className={styles.scoreNumber}>{t("score", { n: score.score })}</span>
            </button>
          )}
          {toReview > 0 && (
            <span className={styles.menuWrap} ref={reviewRoot}>
              <button ref={reviewButton} className={styles.stripItem} aria-label={t("reviewLabel", { n: toReview })} aria-haspopup="menu" aria-expanded={reviewOpen} aria-pressed={filter !== "all"} onClick={() => setReviewOpen(!reviewOpen)}>
                <span className={strip.some((s) => s.tone) || notionIssue || confluenceIssue ? styles.youDot : styles.quietDot} aria-hidden />
                {t("review")}
                <span className={styles.stripCount}>{toReview}</span>
                <Icon name="down" size={12} />
              </button>
              {reviewOpen && (
                <span className={`${styles.menu} ${styles.menuLeft}`} role="menu" aria-label={t("reviewMenu")}>
                  {strip.map((s) => (
                    <button key={s.key} role="menuitemcheckbox" aria-checked={filter === s.key} className={styles.menuItem} onClick={inReview(() => setFilter(filter === s.key ? "all" : s.key))}>
                      <span className={s.tone ? styles.youDot : styles.quietDot} aria-hidden />
                      <span className={styles.menuLabel}>{s.label}</span>
                      {filter === s.key && <Icon name="check" size={12} />}
                    </button>
                  ))}
                  {uncovered > 0 && health && (
                    <button role="menuitem" className={styles.menuItem} onClick={inReview(() => go({ name: "map" }))}>
                      <span className={styles.quietDot} aria-hidden />
                      <span className={styles.menuLabel}>{t("uncovered", { n: health.screens_without_docs, total: health.screens })}</span>
                      <Icon name="arrowRight" size={12} />
                    </button>
                  )}
                  {notionIssue && (
                    <button role="menuitem" className={styles.menuItem} onClick={inReview(() => go({ name: "settings", at: "notion" }))}>
                      <span className={styles.youDot} aria-hidden />
                      <span className={styles.menuLabel}>{t("notionNeeds")}</span>
                      <Icon name="arrowRight" size={12} />
                    </button>
                  )}
                  {confluenceIssue && (
                    <button role="menuitem" className={styles.menuItem} onClick={inReview(() => go({ name: "settings", at: "confluence" }))}>
                      <span className={styles.youDot} aria-hidden />
                      <span className={styles.menuLabel}>{t("confluenceNeeds")}</span>
                      <Icon name="arrowRight" size={12} />
                    </button>
                  )}
                </span>
              )}
            </span>
          )}
          <span className={styles.stripTotal}>
            {counts}
            {notionOn && notion.data && notion.data.docs.length > 0 && (
              <>
                {" · "}
                <button
                  className={styles.stripLink}
                  title={t("notionJump")}
                  onClick={() => {
                    setQuery("");
                    setFilter("all");
                    setNotionJump((n) => n + 1);
                  }}
                >
                  {t("countsNotion", { n: notion.data.docs.length })}
                </button>
              </>
            )}
          </span>
          {docs.data?.reading_code && (
            <span className={styles.stripBusy} role="status" title={t("readingCodeHelp")}>
              <span className={styles.spin} aria-hidden />
              {t("readingCode")}
            </span>
          )}
          <span className={styles.stripSpacer} />
          <button className={styles.stripItem} aria-pressed={view === "ask"} onClick={() => go(view === "ask" ? { name: "docs", path: path ?? undefined } : { name: "docs", path: path ?? undefined, view: "ask" })}>
            <Icon name="help" size={12} />
            {t("askDocs")}
          </button>
        </div>
        {notionStart(true)}
        <div className={styles.layout}>
          <aside className={styles.side}>
            <div className={styles.sideTop}>
            <div className={styles.searchBox}>
              <Icon name="search" size={14} />
              <input
                ref={searchRef}
                className={styles.searchInput}
                type="search"
                value={query}
                placeholder={t("search")}
                aria-label={t("searchLabel")}
                onChange={(e) => setQuery(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Escape" && query) {
                    e.stopPropagation();
                    setQuery("");
                    setMark(null);
                  }
                }}
              />
              {query && (
                <button
                  className={styles.clear}
                  aria-label={t("clear")}
                  onClick={() => {
                    setQuery("");
                    setMark(null);
                  }}
                >
                  <Icon name="x" size={12} />
                </button>
              )}
            </div>
            {!query.trim() && (
              <Segmented
                className={styles.modes}
                label={t("modes")}
                value={navMode}
                onChange={setMode}
                options={[
                  { value: "type" as NavMode, label: t("byType") },
                  { value: "purpose" as NavMode, label: t("byPurpose") },
                  ...(site ? [{ value: "site" as NavMode, label: t("bySite"), title: `${site.tool} · ${site.config}` }] : []),
                  { value: "folders" as NavMode, label: t("byFolder") },
                  ...(wiki.length > 0 ? [{ value: "wiki" as NavMode, label: t("byWiki") }] : []),
                ]}
              />
            )}
            {filter !== "all" && !query.trim() && (
              <div className={styles.filterLine}>
                <Truncate className={styles.filterWhat}>{t("filtering", { what: strip.find((x) => x.key === filter)?.label ?? "" })}</Truncate>
                <Button kind="ghost" icon={<Icon name="x" size={12} />} onClick={() => setFilter("all")}>
                  {t("showAll")}
                </Button>
              </div>
            )}
            </div>
            <div ref={sideRef} className={styles.sideList}>
            {notion.data && !query.trim() && filter === "all" && <NotionTree view={notion.data} reveal={notionJump} selected={showHealth || view === "ask" || showDb ? null : path} database={showDb?.id ?? null} onOpen={(p) => open(p)} onDatabase={openDatabase} />}
            {confluence.data && !query.trim() && filter === "all" && <ConfluenceTree view={confluence.data} selected={showHealth || view === "ask" || showDb ? null : path} onOpen={(p) => open(p)} />}
            <DocsNav
              mode={filter === "all" ? navMode : "type"}
              groups={groups}
              purposes={purposes}
              purposeLabel={(k) => purposeLabel(k)}
              purposeHelp={(k) => purposeLabel.help(k)}
              site={site}
              wiki={wiki}
              docs={visible}
              parts={parts}
              kindLabel={(k) => kindLabel(k)}
              selected={showHealth || view === "ask" || showDb ? null : path}
              pending={pending}
              drafts={drafts}
              sources={docs.data?.sources ?? []}
              known={known}
              hits={query.trim() ? (search.data ?? null) : null}
              query={query}
              busy={draft.isPending ? (draft.variables ?? null) : stop.isPending ? (stop.variables ?? null) : null}
              onOpen={open}
              onStop={(id) => stop.mutate(id)}
              onDraft={(id) => draft.mutate(id)}
              onRetry={(d) => (d.doc ? actions.update.mutate(d.doc) : actions.start.mutate())}
              ready={docs.data?.ready ?? []}
              onReady={(id) => go({ name: "feature", id })}
              onRules={() => go({ name: "rules" })}
            />
            </div>
          </aside>
          <div ref={paneRef} className={styles.main}>
            {view === "ask" ? (
              <div className={styles.docGrid}>
                <div className={styles.article}>
                  <Ask repo={repo.path} question={q} agentName={agentName} examples={askExamples} onOpenDoc={(p, a) => (open(p), setAnchor(a))} onSetUp={() => go({ name: "agents" })} />
                </div>
              </div>
            ) : showHealth && score ? (
              <div className={styles.docGrid}>
                <div className={styles.article}>
                {error && <Notice onDismiss={clearErrors}>{error.message}</Notice>}
                <DocsHealth check={check.data ?? null} checking={check.isFetching} score={score} docs={whole} outside={all.length - counted.length} drafts={drafts} busy={actions.gap.isPending} onOpen={(p) => open(p)} onDraft={(area, need) => actions.gap.mutate({ area, need })} onUpdate={(p) => actions.update.mutate(p)} onStop={(id) => stop.mutate(id)} onTidy={() => setTidying(true)} />
                </div>
              </div>
            ) : showDb ? (
              <div className={styles.docGrid}>
                <article className={`${styles.article} ${styles.wideArticle}`} aria-label={showDb.title}>
                  <NotionDatabasePage repo={repo.path} id={showDb.id} title={showDb.title} icon={showDb.icon} crumbs={[]} workspace={workspace} open={{ openPath: (p) => open(p), openDatabase }} />
                </article>
              </div>
            ) : (
            <div className={styles.docGrid} data-doc-width={!change && (entry?.generated || wikiPage) ? "full" : undefined}>
              <article ref={articleRef} className={`${styles.article} ${change ? styles.articleAlone : entry?.generated || wikiPage ? "" : styles.reading}`} aria-label={title}>
                {accepted && (
                  <div className={styles.banner} role="status">
                    <span className={styles.bannerText}>{savedWiki ? t("wikiSaved") : t("accepted", { id: accepted.id, title: accepted.title })}</span>
                    {!savedWiki && <Button onClick={() => go({ name: "feature", id: accepted.id })}>{t("open", { id: accepted.id })}</Button>}
                    <button className={styles.clear} aria-label={t("clear")} onClick={() => setAccepted(null)}>
                      <Icon name="x" size={12} />
                    </button>
                  </div>
                )}
                {error && <Notice onDismiss={clearErrors}>{error.message}</Notice>}
                {path && !(asPage && page.data) && !confluenceDoc && (
                  <div className={styles.docMeta}>
                    <Truncate middle className={styles.docPath} title={path}>
                      {path}
                    </Truncate>
                    {isNotionDoc(path) && <span className={styles.kindTag}>Notion</span>}
                    {(entry?.generated || (!entry && wikiPage)) && (
                      <span className={styles.kindTag} title={t("generatedTagHelp")}>
                        <Icon name="rotate" size={12} />
                        {t("generatedTag")}
                      </span>
                    )}
                    <span className={styles.docMetaGrow} />
                    {wikiPage?.has_prose && !wikiPage.drafting && !change && (
                      <Button kind="ghost" icon={<Icon name="rotate" size={14} />} disabled={actions.wikiDraft.isPending} onClick={() => actions.wikiDraft.mutate(wikiPage.path)}>
                        {t("wikiRedraft")}
                      </Button>
                    )}
                    {entry?.kind === "agent" && (
                      <Button kind="ghost" icon={<Icon name="rules" size={14} />} onClick={() => go({ name: "rules", file: entry.path })}>
                        {t("inRules")}
                      </Button>
                    )}
                    {editable && !isEditing && typeof shown === "string" && confluence.data?.connection.state === "connected" && (
                      <CopyToConfluence repo={repo.path} docs={confluence.data.docs} title={title} markdown={docBody(shown)} onMade={(d) => void Promise.all([confluence.refetch(), docs.refetch()]).then(() => open(d.path))} />
                    )}
                    {editable && !isEditing && (
                      <Button kind="ghost" icon={<Icon name="edit" size={14} />} onClick={() => path && setEditing({ path, at: null })}>
                        {t("edit")}
                      </Button>
                    )}
                    {editable && !isEditing && path && typeof shown === "string" && notion.data?.connection.state === "connected" && (
                      <Button kind="ghost" icon={<Icon name="globe" size={14} />} onClick={() => setMaking({ kind: "move", path, title, text: shown })}>
                        {t("moveToNotion")}
                      </Button>
                    )}
                  </div>
                )}
                {!change && <OutlineWatcher store={outline} pane={paneRef} source={isEditing ? null : body} docKey={path ?? ""} />}
                {!change && <OutlineFold store={outline} onPick={jump} />}
                {path && !change && !(asPage && page.data && (notionDoc?.state === "current" || waiting) && notionDoc?.state !== "changed_in_notion") && <NotionDocCard repo={repo.path} view={notion.data} path={path} />}
                {asPage && waiting && notion.data?.issue?.kind === "read_only" && (
                  <NotionIssueCard issue={notion.data.issue} integration={notion.data.connection.integration} busy={notion.data.pushing || notionActions.push.isPending} onConnect={() => go({ name: "settings", at: "notion" })} onRetry={() => notionActions.push.mutate()} />
                )}
                {entry && !change && <StaleCard doc={entry} drafting={updating} busy={actions.update.isPending || actions.reviewed.isPending} onUpdate={() => actions.update.mutate(entry.path)} onReviewed={() => actions.reviewed.mutate(entry.path)} onStop={() => updating && stop.mutate(updating.feature)} />}
                {wikiPage && !wikiPage.by_hand && !change && (!wikiPage.has_prose || wikiPage.drafting) && (
                  <section className={styles.callout} aria-label={t("wikiTitle")}>
                    <span className={styles.calloutIcon} aria-hidden>
                      <Icon name="docs" size={14} />
                    </span>
                    <div className={styles.calloutText}>
                      <span className={styles.calloutTitle}>{t("wikiTitle")}</span>
                      <span className={styles.calloutBody}>{t(wikiPage.kind === "tour" ? "wikiBodyTour" : "wikiBody")}</span>
                    </div>
                    <div className={styles.calloutActions}>
                      {wikiPage.drafting ? (
                        <>
                          <span className={styles.working}>{t("wikiDrafting")}</span>
                          <Button kind="ghost" onClick={() => updating && stop.mutate(updating.feature)}>
                            {t("stop")}
                          </Button>
                        </>
                      ) : (
                        <Button kind="primary" disabled={actions.wikiDraft.isPending} onClick={() => actions.wikiDraft.mutate(wikiPage.path)}>
                          {t("wikiDraft")}
                        </Button>
                      )}
                    </div>
                  </section>
                )}
                {dup && !change && (
                  <Notice tone="info" action={<Button kind="ghost" onClick={() => open(dup.path)}>{t("openDup")}</Button>}>
                    {t("dupOf", { title: dup.title })}
                  </Notice>
                )}
                {changes.length > 1 && (
                  <div className={styles.switcher} role="tablist" aria-label={t("otherChanges")}>
                    {changes.map((c) => (
                      <button key={changeKey(c)} role="tab" aria-selected={change ? changeKey(c) === changeKey(change) : false} className={styles.tab} title={c.change.reason} onClick={() => setPicked(changeKey(c))}>
                        {t("change", { id: c.feature })}
                      </button>
                    ))}
                  </div>
                )}
                {unsaved && path && (
                  <Notice
                    tone="info"
                    action={
                      <>
                        <Button
                          kind="ghost"
                          onClick={() => {
                            clearDraft(repo.path, path);
                            setDraftSeen((n) => n + 1);
                          }}
                        >
                          {t("draftDiscard")}
                        </Button>
                        <Button kind="primary" onClick={() => setEditing({ path, at: null, restore: unsaved.text })}>
                          {t("draftRestore")}
                        </Button>
                      </>
                    }
                  >
                    {t("draftFound", { when: ago(unsaved.at) })}
                  </Notice>
                )}
                {taskNote && <Notice tone="info" onDismiss={() => setTaskNote(false)}>{t("taskFailed")}</Notice>}
                {!path && <p className={styles.muted}>{t("pick")}</p>}
                {path && exists && doc.isError && !change && <Notice>{doc.error.message}</Notice>}
                {path && !exists && !change && !docs.isLoading && <Notice tone="info">{t("missing", { path })}</Notice>}
                {change ? (
                  <ChangeReview
                    key={changeKey(change)}
                    repo={repo.path}
                    change={change}
                    current={current}
                    ctx={ctx}
                    onAccepted={(f) => {
                      setAccepted(f);
                      setSavedWiki(isWikiPath(change.change.path));
                      void docs.refetch();
                      setUndo(null);
                    }}
                    onDismissed={onDismissed}
                  />
                ) : confluenceDoc ? (
                  <ConfluencePageView repo={repo.path} doc={confluenceDoc} docs={confluence.data?.docs ?? []} open={open} scrollTo={scrollTo} />
                ) : asPage && notionPage ? (
                  <NotionPageView
                    repo={repo.path}
                    page={notionPage}
                    workspace={workspace}
                    open={{ openPath: (p) => open(p), openDatabase }}
                    scrollTo={scrollTo}
                    check={notionEditable ? checkTodo : undefined}
                    onBodyClick={notionEditable ? startNotionEdit : undefined}
                    body={
                      notionEditable && editing?.path === path
                        ? (pageCtx) => (
                            <Suspense fallback={null}>
                              <NotionEditor key={path} repo={repo.path} page={notionPage} ctx={pageCtx} pages={notionPages} at={editing.at} onSent={sentToNotion} onEdited={setTyping} onDone={() => (setEditing(null), setTyping(false))} />
                            </Suspense>
                          )
                        : undefined
                    }
                    right={
                      notionDoc && (
                        <>
                          <span role="status" title={notionDoc.push_note ?? t("fromNotion")}>
                            {typing
                              ? t("notionEdited")
                              : waiting && notionDoc.state !== "changed_in_notion"
                                ? notion.data?.pushing || !notionDoc.push_note
                                  ? t("notionSyncing")
                                  : t("notionWaiting")
                                : notionDoc.pushed_ms
                                  ? t("notionSynced", { when: isRecent(notionDoc.pushed_ms) ? t("justNow") : ago(notionDoc.pushed_ms) })
                                  : t("syncedWhen", { when: ago(notionDoc.synced_ms) })}
                          </span>
                          {waiting && !notion.data?.pushing && notionDoc.push_note && notionDoc.state !== "changed_in_notion" && (
                            <Button kind="ghost" disabled={notionActions.push.isPending} onClick={() => notionActions.push.mutate()}>
                              {t("tryAgain")}
                            </Button>
                          )}
                          {editing?.path === path ? (
                            <Button kind="ghost" onClick={() => (setEditing(null), setTyping(false))}>
                              {t("done")}
                            </Button>
                          ) : (
                            typeof current === "string" && (
                              <Button kind="ghost" icon={<Icon name="copy" size={14} />} onClick={() => setMaking({ kind: "copy", title: notionDoc.title, text: current })}>
                                {t("copyToRepo")}
                              </Button>
                            )
                          )}
                          {editing?.path !== path && (
                            <Button kind="ghost" icon={<Icon name="popOut" size={14} />} onClick={() => void openUrl(notionDoc.url).catch(() => undefined)}>
                              {t("openInNotion")}
                            </Button>
                          )}
                        </>
                      )
                    }
                  />
                ) : asPage && page.isLoading ? (
                  <div aria-busy="true">
                    {[0, 1, 2, 3].map((i) => (
                      <span key={i} className={styles.skeletonLine} />
                    ))}
                  </div>
                ) : isEditing && path && typeof shown === "string" ? (
                  <Suspense fallback={<DocText source={body ?? shown} ctx={ctx} />}>
                    <DocEditor
                      key={path}
                      repo={repo.path}
                      path={path}
                      title={title}
                      source={shown}
                      restore={editing?.restore}
                      titleAbove={/^#\s/m.test(docBody(shown)) ? undefined : title}
                      ctx={ctx}
                      pages={pages}
                      at={editing?.at ?? null}
                      onSaved={(textNow) => saved(path, textNow)}
                      onDone={leaveEditor}
                    />
                  </Suspense>
                ) : typeof shown === "string" ? (
                  <div className={clickToEdit ? styles.editableDoc : undefined} onClick={clickToEdit ? startEdit : undefined}>
                    <DocText source={body ?? shown} ctx={ctx} marks={marks} onToggleTask={editable ? tickTask : undefined} />
                  </div>
                ) : (
                  exists &&
                  doc.isLoading && (
                    <div aria-busy="true">
                      {[0, 1, 2, 3].map((i) => (
                        <span key={i} className={styles.skeletonLine} />
                      ))}
                    </div>
                  )
                )}
                {peek && (
                  <div className={styles.peek}>
                    <button className={styles.peekClose} aria-label={t("closePeek")} onClick={() => setPeek(null)}>
                      <Icon name="x" size={12} />
                    </button>
                    <Source repo={repo.path} path={peek.path} line={peek.line} />
                  </div>
                )}
              </article>
              {entry && !change && (
                <DocInfo
                  outline={<Outline store={outline} onPick={jump} />}
                  doc={entry}
                  map={map}
                  features={features}
                  busy={actions.file.isPending}
                  onFile={(place) => actions.file.mutate({ path: entry.path, ...place })}
                  onScreen={(id) => go({ name: "screen", screen: id })}
                  onFeature={(id) => go({ name: "feature", id })}
                  footer={
                    <>
                      <PinsRail pins={docPins} busy={actions.pin.isPending} onOp={(op) => actions.pin.mutate({ path: entry.path, op })} onJump={(p) => setMark({ path: entry.path, query: jumpText(p.block) })} />
                      <RulesHere repo={repo.path} where={{ doc: entry.path }} compact />
                    </>
                  }
                  generated={docs.data?.generated.find((g) => g.path === entry.path)}
                  regenerating={actions.regenerate.isPending}
                  onRegenerate={() => actions.regenerate.mutate()}
                />
              )}
            </div>
            )}
          </div>
        </div>
      </div>
      {undo && (
        <div className={styles.undo} role="status">
          <span>{t("dismissed", { path: undo.change.path })}</span>
          <Button kind="ghost" disabled={restore.isPending} onClick={() => restore.mutate({ id: undo.feature, path: undo.change.path }, { onSuccess: () => setUndo(null) })}>
            {t("undo")}
          </Button>
        </div>
      )}
    </>
  );
}
