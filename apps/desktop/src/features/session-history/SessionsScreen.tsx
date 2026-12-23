import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type MessageHit, type RepoInfo, type SessionHit, type SessionRow, type SystemRun, type Transcript } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { Fragment, useEffect, useMemo, useRef, useState } from "react";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useSessionJump, type SessionTarget } from "../../shared/sessionJump";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { classifyPrompt, sentLabel } from "../../shared/systemPrompt";
import { absoluteDate, relativeTime } from "../../shared/time";
import { Page, PageTitle, Segmented, SidePanel, Truncate } from "../../shared/ui";
import { usePopover } from "../../shared/usePopover";
import { useT, type Dict } from "../../shared/i18n";
import { filterRows, filtered, folderOf, groupSame, modelLabel, NO_FILTERS, PAGE, placeOf, replyParts, searchParams, turnAt, type AgentFilter, type Place, type Range, type RoleFilter, type Scope, type SearchFilters, type TextPart, type Where } from "./model";
import styles from "./Sessions.module.css";

const text: Dict<
  | "title" | "sub" | "rescan" | "search" | "all" | "threadline" | "outside" | "anyAgent" | "claude_code" | "codex" | "session" | "agent" | "feature"
  | "startedIn" | "last" | "msgs" | "loading" | "empty" | "emptyHint" | "noMatch" | "untitled" | "place_threadline" | "place_terminal" | "place_vscode"
  | "place_script" | "place_orca" | "place_other" | "meta" | "messagesOne" | "messages" | "branch" | "open" | "newFrom" | "continueNew" | "continueIn"
  | "cantResume" | "omitted" | "readingOne" | "where" | "whichAgent" | "close" | "list"
  | "scope" | "thisRepo" | "allRepos" | "role" | "anyRole" | "role_user" | "role_agent" | "role_tool" | "when" | "range_any" | "range_day" | "range_week" | "range_month" | "range_year"
  | "results" | "matchesOne" | "matches" | "moreInSessionOne" | "moreInSession" | "noHits" | "noHitsFiltered" | "clearFilters" | "noneToSearch" | "indexing" | "searching" | "more" | "later"
  | "who_user" | "who_agent" | "who_tool" | "found" | "foundOne" | "inRepo" | "openRepo" | "otherRepo" | "collected" | "openThread" | "leftOut"
  | "rescanHelp" | "startedInHelp" | "help_threadline" | "help_terminal" | "help_vscode" | "help_script" | "help_orca" | "help_other" | "noFeature"
  | "systemChip" | "systemChipHelp" | "systemTag" | "systemNote" | "promptLine" | "sentWith" | "showAll" | "showLess" | "codeLines" | "codeLinesLang" | "existing" | "existingMenu"
  | "same" | "sameHelp" | "startedAt" | "moreRows"
  | `run_${SystemRun}`
> = {
  en: {
    title: "Sessions",
    sub: "Every agent chat on this repository, from Threadline, the terminal or your editor",
    rescan: "Read again",
    rescanHelp: "Reads the sessions Claude Code and Codex saved on this Mac again",
    startedInHelp: "The app the chat was started in, and its folder when that is not the repository’s own",
    help_threadline: "Started in a Threadline feature",
    help_terminal: "Started with the agent’s command line in a terminal",
    help_vscode: "Started from an editor extension",
    help_script: "Started by a script or another tool through the agent’s SDK, with nobody typing",
    help_orca: "Started in Orca",
    help_other: "Started by an app Threadline doesn’t know yet ({origin})",
    noFeature: "Not part of a feature",
    systemChip: "System runs",
    systemChipHelp: "Runs a tool started for itself, such as looking for clean-ups or naming a chat",
    systemTag: "System",
    systemNote: "A tool started this run for itself. Nobody typed its first message.",
    promptLine: "Instruction the tool sent",
    sentWith: "Instructions Threadline sent with it",
    same: "{n} sessions",
    sameHelp: "{n} sessions started with the same message",
    startedAt: "Started {when}",
    moreRows: "Show {n} more",
    run_feature_step: "A step of a feature that is no longer here",
    run_docs_draft: "Drafting docs",
    run_rules_draft: "Drafting AGENTS.md",
    showAll: "Show all",
    showLess: "Show less",
    codeLines: "{n} lines of code",
    codeLinesLang: "{n} lines of {lang}",
    existing: "In an existing feature",
    existingMenu: "Continue in an existing feature",
    run_tidy: "Looking for map and docs clean-ups",
    run_docs_sort: "Sorting docs by type",
    run_docs_answer: "Answering a question from the docs",
    run_rule_summary: "Summarising a rule file",
    run_rule_name: "Wording a rule from corrections",
    run_report_wording: "Wording a work report",
    run_review_reply: "Drafting a review reply",
    run_agent_trial: "Trying an agent",
    run_naming: "Naming a chat for another app",
    search: "Search every message…",
    all: "All",
    threadline: "In Threadline",
    outside: "Started outside",
    anyAgent: "Any agent",
    claude_code: "Claude Code",
    codex: "Codex",
    session: "Session",
    agent: "Agent",
    feature: "Feature",
    startedIn: "Started in",
    last: "Last",
    msgs: "Msgs",
    loading: "Reading sessions…",
    empty: "No agent sessions for this repository yet.",
    emptyHint: "Chats with Claude Code or Codex in this folder show up here, wherever you started them.",
    noMatch: "No sessions match.",
    untitled: "Untitled session",
    place_threadline: "Threadline",
    place_terminal: "Terminal",
    place_vscode: "Editor",
    place_script: "Automated",
    place_orca: "Orca",
    place_other: "Another app",
    meta: "{agent}{model} · {messages}",
    messagesOne: "{n} message",
    messages: "{n} messages",
    branch: "branch {name}",
    open: "Open {id}",
    newFrom: "Start a new feature from it",
    continueNew: "Continue in a new feature",
    continueIn: "Continue in a feature…",
    cantResume: "Threadline can’t continue {agent} sessions yet. You can still read it here.",
    omitted: "{n} earlier messages left out.",
    readingOne: "Reading the session…",
    where: "Where it started",
    whichAgent: "Agent",
    close: "Close",
    list: "Sessions",
    scope: "Where to search",
    thisRepo: "This repository",
    allRepos: "All repositories",
    role: "Who said it",
    anyRole: "Anyone",
    role_user: "I asked",
    role_agent: "Agent said",
    role_tool: "Tool calls",
    when: "When",
    range_any: "Any time",
    range_day: "Past day",
    range_week: "Past week",
    range_month: "Past month",
    range_year: "Past year",
    results: "Search results",
    matchesOne: "{n} match",
    matches: "{n} matches",
    moreInSessionOne: "{n} more in this session",
    moreInSession: "{n} more in this session",
    noHits: "No message mentions “{query}”.",
    noHitsFiltered: "No message mentions “{query}” with these filters.",
    clearFilters: "Clear filters",
    noneToSearch: "There are no agent sessions to search yet.",
    indexing: "Reading sessions into the search index… {done} of {total}",
    searching: "Searching every message…",
    more: "Show more sessions",
    later: "{n} later messages left out.",
    who_user: "You",
    who_agent: "Agent",
    who_tool: "Tool",
    foundOne: "{n} session",
    found: "{n} sessions",
    inRepo: "in {repo}",
    openRepo: "Open in {repo}",
    otherRepo: "This session belongs to {repo}. Open it there to continue it.",
    collected: "Collected",
    openThread: "Open the collected thread",
    leftOut: "That message is no longer in the session file.",
  },
  ko: {
    title: "세션",
    sub: "Threadline, 터미널, 에디터에서 이 저장소로 나눈 모든 에이전트 대화",
    rescan: "다시 읽기",
    rescanHelp: "Claude Code와 Codex가 이 Mac에 저장한 세션을 다시 읽어요",
    startedInHelp: "대화를 시작한 앱. 저장소 폴더가 아니면 그 폴더도 함께",
    help_threadline: "Threadline 기능에서 시작",
    help_terminal: "터미널에서 에이전트 명령으로 시작",
    help_vscode: "에디터 확장에서 시작",
    help_script: "스크립트나 다른 도구가 에이전트 SDK로 시작. 직접 입력한 대화 아님",
    help_orca: "Orca에서 시작",
    help_other: "Threadline이 아직 모르는 앱에서 시작 ({origin})",
    noFeature: "기능에 속하지 않음",
    systemChip: "시스템 실행",
    systemChipHelp: "정리 제안 찾기나 대화 제목 짓기처럼 도구가 스스로 돌린 실행",
    systemTag: "시스템",
    systemNote: "도구가 스스로 돌린 실행이에요. 첫 메시지는 직접 입력한 것이 아니에요.",
    promptLine: "도구가 보낸 지시",
    sentWith: "Threadline이 함께 보낸 지시",
    same: "세션 {n}개",
    sameHelp: "같은 메시지로 시작한 세션 {n}개",
    startedAt: "{when} 시작",
    moreRows: "{n}개 더 보기",
    run_feature_step: "지금은 없는 기능의 작업",
    run_docs_draft: "문서 초안 쓰기",
    run_rules_draft: "AGENTS.md 초안 쓰기",
    showAll: "전체 보기",
    showLess: "접기",
    codeLines: "코드 {n}줄",
    codeLinesLang: "{lang} {n}줄",
    existing: "기존 기능에서",
    existingMenu: "기존 기능에서 이어 가기",
    run_tidy: "지도·문서 정리 제안 찾기",
    run_docs_sort: "문서 종류 분류",
    run_docs_answer: "문서에 물은 질문 답하기",
    run_rule_summary: "규칙 파일 요약",
    run_rule_name: "교정에서 규칙 문장 만들기",
    run_report_wording: "작업 보고서 다듬기",
    run_review_reply: "리뷰 답글 초안",
    run_agent_trial: "에이전트 시험 실행",
    run_naming: "다른 앱의 대화 제목 짓기",
    search: "모든 메시지에서 찾기…",
    all: "전체",
    threadline: "Threadline에서",
    outside: "밖에서 시작",
    anyAgent: "모든 에이전트",
    claude_code: "Claude Code",
    codex: "Codex",
    session: "세션",
    agent: "에이전트",
    feature: "기능",
    startedIn: "시작한 곳",
    last: "마지막",
    msgs: "메시지",
    loading: "세션 읽는 중…",
    empty: "이 저장소의 에이전트 세션이 아직 없어요.",
    emptyHint: "이 폴더에서 Claude Code나 Codex와 나눈 대화가 어디서 시작했든 여기에 나와요.",
    noMatch: "맞는 세션이 없어요.",
    untitled: "제목 없는 세션",
    place_threadline: "Threadline",
    place_terminal: "터미널",
    place_vscode: "에디터",
    place_script: "자동 실행",
    place_orca: "Orca",
    place_other: "다른 앱",
    meta: "{agent}{model} · {messages}",
    messagesOne: "메시지 {n}개",
    messages: "메시지 {n}개",
    branch: "브랜치 {name}",
    open: "{id} 열기",
    newFrom: "이 세션으로 새 기능 시작",
    continueNew: "새 기능에서 이어 가기",
    continueIn: "기능에서 이어 가기…",
    cantResume: "Threadline은 아직 {agent} 세션을 이어 갈 수 없어요. 여기서 읽을 수는 있어요.",
    omitted: "앞의 메시지 {n}개는 생략했어요.",
    readingOne: "세션 읽는 중…",
    where: "시작한 곳",
    whichAgent: "에이전트",
    close: "닫기",
    list: "세션",
    scope: "검색 범위",
    thisRepo: "이 저장소",
    allRepos: "모든 저장소",
    role: "말한 쪽",
    anyRole: "전체",
    role_user: "내가 물은 것",
    role_agent: "에이전트 답",
    role_tool: "도구 호출",
    when: "기간",
    range_any: "전체 기간",
    range_day: "최근 하루",
    range_week: "최근 1주",
    range_month: "최근 1개월",
    range_year: "최근 1년",
    results: "검색 결과",
    matchesOne: "{n}건",
    matches: "{n}건",
    moreInSessionOne: "이 세션에 {n}건 더",
    moreInSession: "이 세션에 {n}건 더",
    noHits: "“{query}”에 맞는 메시지가 없어요.",
    noHitsFiltered: "이 조건으로는 “{query}”에 맞는 메시지가 없어요.",
    clearFilters: "조건 지우기",
    noneToSearch: "아직 검색할 에이전트 세션이 없어요.",
    indexing: "세션을 검색 색인에 읽는 중… {done}/{total}",
    searching: "모든 메시지 검색 중…",
    more: "세션 더 보기",
    later: "뒤의 메시지 {n}개는 생략했어요.",
    who_user: "나",
    who_agent: "에이전트",
    who_tool: "도구",
    foundOne: "세션 {n}개",
    found: "세션 {n}개",
    inRepo: "{repo}",
    openRepo: "{repo}에서 열기",
    otherRepo: "{repo}의 세션이에요. 이어 가려면 그 저장소에서 여세요.",
    collected: "수집됨",
    openThread: "수집된 스레드 열기",
    leftOut: "그 메시지는 이제 세션 파일에 없어요.",
  },
};

function label(agent: string): string {
  return agent === "codex" ? "Codex" : agent === "claude_code" ? "Claude Code" : agent;
}

/** What the side panel shows: a session from the list, or one a search found (also in another repository). `system` is undefined only when neither said what the session is. */
type Shown = { agent: string; id: string; title: string; branch: string | null; model: string | null; messages: number | null; system: SystemRun | null | undefined; row: SessionRow | null; n?: number; elsewhere?: RepoInfo; thread?: string | null };

/** A feature to go on in, picked from a menu beside the panel's one primary. */
function ExistingMenu({ features, disabled, onPick }: { features: { id: string; title: string }[]; disabled: boolean; onPick: (id: string) => void }) {
  const t = useT(text);
  const { open, setOpen, root, button } = usePopover<HTMLSpanElement>();
  return (
    <span className={styles.menuWrap} ref={root}>
      <Button ref={button} kind="secondary" aria-haspopup="menu" aria-expanded={open} disabled={disabled} onClick={() => setOpen(!open)}>
        {t("existing")}
        <Icon name="down" size={12} />
      </Button>
      {open && (
        <span className={styles.menu} role="menu" aria-label={t("existingMenu")}>
          {features.map((f) => (
            <button
              key={f.id}
              role="menuitem"
              className={styles.menuItem}
              title={f.title}
              onClick={() => {
                setOpen(false);
                onPick(f.id);
              }}
            >
              <span className={styles.menuId}>{f.id}</span>
              <span className={styles.menuLabel}>{f.title}</span>
            </button>
          ))}
        </span>
      )}
    </span>
  );
}

function Detail({ repo, shown, onClose, onElsewhere }: { repo: RepoInfo; shown: Shown; onClose: () => void; onElsewhere: (repo: RepoInfo) => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const s = shown;
  const row = shown.row;
  const transcript = useQuery({
    queryKey: ["session", repo.path, s.agent, s.id, s.n ?? null],
    queryFn: () => call("sessions.get", { repo: repo.path, agent: s.agent, id: s.id, ...(s.n !== undefined ? { around: s.n } : {}) }),
  });
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const adopt = useMutation({
    mutationFn: (into: string | null) => call("sessions.adopt", { repo: repo.path, agent: s.agent, id: s.id, into }),
    onSuccess: (f) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      void client.invalidateQueries({ queryKey: ["sessions", repo.path] });
      go({ name: "feature", id: f.id });
    },
  });
  const idle = (features.data ?? []).filter((f) => !f.last_run?.running && f.group !== "shipped");
  const system = s.system !== undefined ? s.system : (transcript.data?.summary.system ?? null);
  const title = system ? t(`run_${system}`) : s.title || t("untitled");
  const meta = [label(s.agent), s.model && modelLabel(s.model), s.messages !== null && t.plural(s.messages, "messagesOne", "messages"), s.branch && t("branch", { name: s.branch })].filter(Boolean).join(" · ");
  const feature = row?.feature ?? null;
  const canContinue = !!row && row.resumable && !system;
  const next: { label: string; icon: "send" | "plus"; run: () => void } | null = shown.elsewhere
    ? { label: t("openRepo", { repo: shown.elsewhere.name }), icon: "send", run: () => onElsewhere(shown.elsewhere!) }
    : !row && shown.thread
      ? { label: t("openThread"), icon: "send", run: () => go({ name: "thread", id: shown.thread! }) }
      : feature
        ? { label: t("open", { id: feature }), icon: "send", run: () => go({ name: "feature", id: feature }) }
        : canContinue
          ? { label: t("continueNew"), icon: "plus", run: () => adopt.mutate(null) }
          : null;
  const footer = next && (
    <>
      {canContinue && feature && (
        <Button kind="ghost" onClick={() => adopt.mutate(null)} disabled={adopt.isPending}>
          {t("newFrom")}
        </Button>
      )}
      {canContinue && !feature && idle.length > 0 && <ExistingMenu features={idle} disabled={adopt.isPending} onPick={(id) => adopt.mutate(id)} />}
      <Button kind="primary" icon={<Icon name={next.icon} size={12} />} onClick={next.run} disabled={adopt.isPending}>
        {next.label}
      </Button>
    </>
  );
  return (
    <SidePanel title={title} onClose={onClose} footer={footer} className={styles.detail}>
      <div className={styles.detailMeta}>
        {system && <Badge>{t("systemTag")}</Badge>}
        <span title={s.model ?? undefined}>{meta}</span>
      </div>
      {system && <p className={styles.note}>{t("systemNote")}</p>}
      {shown.elsewhere && <p className={styles.note}>{t("otherRepo", { repo: shown.elsewhere.name })}</p>}
      {row && !row.resumable && !system && <p className={styles.note}>{t("cantResume", { agent: label(s.agent) })}</p>}
      {adopt.error && <Notice onDismiss={() => adopt.reset()}>{adopt.error.message}</Notice>}
      <div className={styles.turns}>
        {transcript.isPending && <span className={styles.muted}>{t("readingOne")}</span>}
        {transcript.error && <Notice>{transcript.error.message}</Notice>}
        {transcript.data && <Turns data={transcript.data} at={s.n} system={!!system} />}
      </div>
    </SidePanel>
  );
}

const LONG = 600;

/** A message the person typed. A long one is cut with a way to read all of it, never cut for good. */
function UserTurn({ text: body, open: initially }: { text: string; open: boolean }) {
  const t = useT(text);
  const [open, setOpen] = useState(initially);
  const long = body.length > LONG;
  return (
    <>
      {long && !open ? `${body.slice(0, LONG).trimEnd()}…` : body}
      {long && (
        <button className={styles.inlineMore} aria-expanded={open} onClick={() => setOpen(!open)}>
          {t(open ? "showLess" : "showAll")}
        </button>
      )}
    </>
  );
}

/** What a tool sent in the person's name: one muted line that opens to the instruction itself. */
function PromptTurn({ line, body }: { line: string; body: string }) {
  const [open, setOpen] = useState(false);
  return (
    <div className={styles.fold}>
      <button className={styles.foldHead} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={open ? styles.chevOpen : styles.chev} aria-hidden>
          <Icon name="chev" size={10} />
        </span>
        {line}
      </button>
      {open && <pre className={styles.foldBody}>{body}</pre>}
    </div>
  );
}

function CodeFold({ part }: { part: Extract<TextPart, { kind: "code" }> }) {
  const t = useT(text);
  const lang = part.lang.toLowerCase() === "json" ? "JSON" : part.lang;
  return <PromptTurn line={lang ? t("codeLinesLang", { n: part.lines, lang }) : t("codeLines", { n: part.lines })} body={part.text} />;
}

function Turns({ data, at, system }: { data: Transcript; at?: number; system: boolean }) {
  const t = useT(text);
  const target = turnAt(at, data.omitted, data.turns.length);
  const found = useRef<HTMLElement | null>(null);
  useEffect(() => {
    found.current?.scrollIntoView({ block: "center" });
  }, [target, data]);
  const mark = (i: number) => (i === target ? { ref: (el: HTMLElement | null) => void (found.current = el), "data-found": true } : {});
  return (
    <>
      {at !== undefined && target === null && <span className={styles.muted}>{t("leftOut")}</span>}
      {data.omitted > 0 && <span className={styles.muted}>{t("omitted", { n: data.omitted })}</span>}
      {data.turns.map((turn, i) => {
        const sent = turn.role !== "user" ? null : turn.sent ? { label: turn.own ? t("sentWith") : sentLabel(turn.sent) } : system ? { label: t("promptLine") } : classifyPrompt(turn.text);
        return sent && turn.own ? (
          <div key={i} className={`${styles.wrapped} ${i === target ? styles.found : ""}`} {...mark(i)}>
            <div className={styles.user}>
              <UserTurn text={turn.own} open={i === target} />
            </div>
            <PromptTurn line={sent.label} body={turn.text} />
          </div>
        ) : sent ? (
          <div key={i} className={i === target ? styles.found : undefined} {...mark(i)}>
            <PromptTurn line={sent.label} body={turn.text} />
          </div>
        ) : turn.role === "user" ? (
          <div key={i} className={`${styles.user} ${i === target ? styles.found : ""}`} {...mark(i)}>
            <UserTurn text={turn.text} open={i === target} />
          </div>
        ) : turn.role === "agent" ? (
          <div key={i} className={`${styles.agentTurn} ${i === target ? styles.found : ""}`} {...mark(i)}>
            <span className={styles.who}>
              <Icon name="agents" size={11} color="var(--tl-accent)" />
              {label(data.summary.agent)}
            </span>
            {replyParts(turn.text).map((part, k) => (part.kind === "code" ? <CodeFold key={k} part={part} /> : <Markdown key={k} text={part.text} />))}
          </div>
        ) : (
          <span key={i} className={`${styles.tool} ${i === target ? styles.found : ""}`} title={turn.text} {...mark(i)}>
            <Icon name="chev" size={10} />
            <span className={styles.toolText}>{turn.text}</span>
          </span>
        );
      })}
      {(data.later ?? 0) > 0 && <span className={styles.muted}>{t("later", { n: data.later ?? 0 })}</span>}
    </>
  );
}

function Snippet({ message }: { message: MessageHit }) {
  return (
    <>
      {message.parts.map((p, i) => (p.hit ? <mark key={i} className={styles.mark}>{p.text}</mark> : <span key={i}>{p.text.replace(/```[\w+-]*\s?/g, "")}</span>))}
    </>
  );
}

function Results({ repo, query, filters, onFilters, selected, onOpen }: { repo: RepoInfo; query: string; filters: SearchFilters; onFilters: (f: SearchFilters) => void; selected: SessionTarget | null; onOpen: (hit: SessionHit, n?: number) => void }) {
  const t = useT(text);
  const repos = useRoute((s) => s.repos);
  const paths = repos.map((r) => r.path);
  const search = useInfiniteQuery({
    queryKey: ["session-search", repo.path, query, filters, filters.scope === "all" ? paths : null],
    queryFn: ({ pageParam }) => call("sessions.search", { search: searchParams(query, filters, repo.path, paths, Date.now(), pageParam) }),
    initialPageParam: undefined as string | undefined,
    getNextPageParam: (last) => last.next ?? undefined,
    refetchInterval: (q) => (q.state.data?.pages.some((p) => p.indexing) ? 1200 : false),
    placeholderData: (prev) => prev,
  });
  const pages = search.data?.pages ?? [];
  const hits = pages.flatMap((p) => p.hits);
  const indexing = pages.find((p) => p.indexing)?.indexing ?? null;
  const indexed = pages[0]?.sessions ?? 0;
  return (
    <>
      {search.error && <Notice>{search.error.message}</Notice>}
      {search.isPending && <p className={styles.state}>{t("searching")}</p>}
      {indexing && (
        <p className={styles.state} role="status">
          {t("indexing", indexing)}
        </p>
      )}
      {search.isSuccess && hits.length === 0 && !indexing && (
        <StateCard
          icon="search"
          size="inline"
          title={indexed === 0 && !filtered(filters) ? t("noneToSearch") : filtered(filters) ? t("noHitsFiltered", { query }) : t("noHits", { query })}
          actions={filtered(filters) ? <Button onClick={() => onFilters({ ...NO_FILTERS, scope: filters.scope })}>{t("clearFilters")}</Button> : undefined}
        />
      )}
      {hits.length > 0 && (
        <ul className={styles.results} aria-label={t("results")}>
          {hits.map((h) => {
            const on = selected?.agent === h.agent && selected.id === h.id;
            const rest = h.matches - h.messages.length;
            const title = h.system ? t(`run_${h.system}`) : h.title || t("untitled");
            return (
              <li key={`${h.repo}:${h.agent}:${h.id}`} className={styles.hit}>
                <div className={styles.hitHead}>
                  <button className={styles.hitTitle} onClick={() => onOpen(h, h.messages[0]?.n)} aria-pressed={on} title={title}>
                    {title}
                  </button>
                  {h.system && <Badge>{t("systemTag")}</Badge>}
                  <span className={styles.hitMeta}>
                    {[label(h.agent), filters.scope === "all" && h.repo_name, h.feature ?? (h.thread ? t("collected") : null), t.plural(h.matches, "matchesOne", "matches")].filter(Boolean).join(" · ")}
                  </span>
                  <span className={styles.hitAge}>{relativeTime(h.updated_ms)}</span>
                </div>
                {h.messages.map((m) => (
                  <button key={m.n} className={`${styles.snippet} ${on && selected?.n === m.n ? styles.snippetOn : ""}`} onClick={() => onOpen(h, m.n)}>
                    <span className={styles.snippetWho}>{t(`who_${m.role}`)}</span>
                    <span className={styles.snippetText}>
                      <Snippet message={m} />
                    </span>
                  </button>
                ))}
                {rest > 0 && <span className={styles.hitMore}>{t.plural(rest, "moreInSessionOne", "moreInSession")}</span>}
              </li>
            );
          })}
        </ul>
      )}
      {search.hasNextPage && (
        <Button kind="ghost" onClick={() => void search.fetchNextPage()} disabled={search.isFetchingNextPage}>
          {t("more")}
        </Button>
      )}
    </>
  );
}

const SYSTEM = "threadline.sessions.system";

export function SessionsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const [jump] = useState(() => useSessionJump.getState().jump);
  useEffect(() => {
    useSessionJump.getState().take();
  }, []);
  const asked = jump?.query ?? "";
  const open = jump?.open ?? null;
  const setJump = useSessionJump((s) => s.set);
  const go = useRoute((s) => s.go);
  const setRepo = useRoute((s) => s.setRepo);
  const repos = useRoute((s) => s.repos);
  const [typed, setTyped] = useState(asked);
  const [query, setQuery] = useState(asked.trim());
  const [where, setWhere] = useState<Where>("all");
  const [filters, setFilters] = useState<SearchFilters>(NO_FILTERS);
  const [withSystem, setWithSystem] = useState(() => localStorage.getItem(SYSTEM) === "1");
  const [selected, setSelected] = useState<SessionTarget | null>(open);
  const [hit, setHit] = useState<SessionHit | null>(null);
  useEffect(() => {
    const timer = setTimeout(() => setQuery(typed.trim()), 250);
    return () => clearTimeout(timer);
  }, [typed]);
  const sessions = useQuery({ queryKey: ["sessions", repo.path, ""], queryFn: () => call("sessions.list", { repo: repo.path, query: "" }), placeholderData: (prev) => prev });
  const all = sessions.data ?? [];
  const systemRuns = filterRows(all, where, filters.agent, true).length - filterRows(all, where, filters.agent).length;
  const rows = filterRows(all, where, filters.agent, withSystem);
  const groups = useMemo(() => groupSame(rows), [rows]);
  const [limit, setLimit] = useState(PAGE);
  const [opened, setOpened] = useState<ReadonlySet<string>>(new Set());
  const toggleGroup = (key: string) => setOpened((prev) => new Set(prev.has(key) ? [...prev].filter((k) => k !== key) : [...prev, key]));
  const keyOf = (r: SessionRow) => `${r.summary.agent}:${r.summary.id}`;
  const selectedKey = selected ? `${selected.agent}:${selected.id}` : null;
  const row = all.find((r) => keyOf(r) === selectedKey) ?? null;
  const elsewhere = hit && hit.repo !== repo.path ? (repos.find((r) => r.path === hit.repo) ?? { path: hit.repo, name: hit.repo_name, branch: "" }) : undefined;
  const shown: Shown | null = !selected
    ? null
    : row
      ? { agent: row.summary.agent, id: row.summary.id, title: row.summary.title, branch: row.summary.branch, model: row.summary.model, messages: row.summary.messages, system: row.summary.system ?? null, row, n: selected.n }
      : hit && hit.agent === selected.agent && hit.id === selected.id
        ? { agent: hit.agent, id: hit.id, title: hit.title, branch: hit.branch, model: null, messages: null, system: hit.system ?? null, row: null, n: selected.n, elsewhere, thread: hit.thread }
        : sessions.isSuccess
          ? { agent: selected.agent, id: selected.id, title: "", branch: null, model: null, messages: null, system: undefined, row: null, n: selected.n }
          : null;
  const none = sessions.isSuccess && all.length === 0 && !query;
  const openElsewhere = (other: RepoInfo) => {
    setRepo(other);
    setJump({ query, ...(selected ? { open: selected } : {}) });
    go({ name: "sessions" });
  };
  const toggleSystem = () => {
    localStorage.setItem(SYSTEM, withSystem ? "0" : "1");
    setWithSystem(!withSystem);
  };
  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("title") }]}
        tools={
          <Button kind="ghost" icon={<Icon name="reload" size={14} />} title={t("rescanHelp")} onClick={() => void sessions.refetch()} disabled={sessions.isFetching}>
            {t("rescan")}
          </Button>
        }
      />
      <div className={styles.body}>
        <div className={styles.main}>
          <Page>
            <PageTitle title={t("title")} sub={t("sub")} />
            <div className={styles.filters}>
              <div className={styles.toolbar}>
                <label className={styles.searchBox}>
                  <Icon name="search" size={14} />
                  <input className={styles.searchInput} value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={t("search")} aria-label={t("search")} />
                </label>
                {query ? (
                  <Segmented label={t("scope")} value={filters.scope} onChange={(scope: Scope) => setFilters({ ...filters, scope })} options={[{ value: "repo", label: t("thisRepo") }, { value: "all", label: t("allRepos") }]} />
                ) : (
                  <Segmented label={t("where")} value={where} onChange={setWhere} options={[{ value: "all", label: t("all") }, { value: "threadline", label: t("threadline") }, { value: "outside", label: t("outside") }]} />
                )}
                <Segmented label={t("whichAgent")} value={filters.agent} onChange={(agent: AgentFilter) => setFilters({ ...filters, agent })} options={[{ value: "any", label: t("anyAgent") }, { value: "claude_code", label: t("claude_code") }, { value: "codex", label: t("codex") }]} />
              </div>
              {query && (
                <div className={styles.toolbar}>
                  <Segmented
                    label={t("role")}
                    value={filters.role}
                    onChange={(role: RoleFilter) => setFilters({ ...filters, role })}
                    options={[{ value: "any", label: t("anyRole") }, { value: "user", label: t("role_user") }, { value: "agent", label: t("role_agent") }, { value: "tool", label: t("role_tool") }]}
                  />
                  <Segmented label={t("when")} value={filters.range} onChange={(range: Range) => setFilters({ ...filters, range })} options={(["any", "day", "week", "month", "year"] as const).map((r) => ({ value: r, label: t(`range_${r}`) }))} />
                </div>
              )}
              {!query && systemRuns > 0 && (
                <div className={styles.toolbar}>
                  <button className={styles.chip} aria-pressed={withSystem} title={t("systemChipHelp")} onClick={toggleSystem}>
                    {t("systemChip")}
                    <span className={styles.chipCount}>{systemRuns}</span>
                  </button>
                </div>
              )}
            </div>
            {sessions.error && <Notice>{sessions.error.message}</Notice>}
            {query && (
              <div className={styles.section}>
                <Results
                  repo={repo}
                  query={query}
                  filters={filters}
                  onFilters={setFilters}
                  selected={selected}
                  onOpen={(h, n) => {
                    setHit(h);
                    setSelected({ agent: h.agent, id: h.id, ...(n !== undefined ? { n } : {}) });
                  }}
                />
              </div>
            )}
            {!query && sessions.isPending && <p className={styles.state}>{t("loading")}</p>}
            {none && (
              <StateCard icon="stack" title={t("empty")}>
                {t("emptyHint")}
              </StateCard>
            )}
            {!query && sessions.isSuccess && !none && rows.length === 0 && <StateCard icon="search" size="inline" title={t("noMatch")} />}
            {!query && rows.length > 0 && (
              <table className={styles.table} aria-label={t("list")}>
                <thead>
                  <tr>
                    <th>{t("session")}</th>
                    <th>{t("agent")}</th>
                    <th>{t("feature")}</th>
                    <th title={t("startedInHelp")}>{t("startedIn")}</th>
                    <th>{t("last")}</th>
                    <th className={styles.num}>{t("msgs")}</th>
                  </tr>
                </thead>
                <tbody>
                  {groups.slice(0, limit).map((g) => {
                    const line = (r: SessionRow, member: boolean) => {
                      const key = keyOf(r);
                      const on = key === selectedKey;
                      const pick = () => setSelected(on ? null : { agent: r.summary.agent, id: r.summary.id });
                      const said = r.summary.system ? t(`run_${r.summary.system}`) : r.summary.title || t("untitled");
                      const title = member ? [t("startedAt", { when: absoluteDate(r.summary.started_ms, { time: true }) }), r.summary.branch && t("branch", { name: r.summary.branch })].filter(Boolean).join(" · ") : said;
                      const place: Place = placeOf(r);
                      const folder = place === "threadline" ? "" : folderOf(r, repo.path);
                      const feature = r.feature ? `${r.feature} · ${r.feature_title ?? ""}` : "";
                      return (
                        <tr key={key} className={[on && styles.rowOn, member && styles.member].filter(Boolean).join(" ") || undefined} onClick={pick}>
                          <td>
                            <span className={styles.cellTitle}>
                              <button
                                className={styles.rowButton}
                                title={member ? said : title}
                                aria-pressed={on}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  pick();
                                }}
                              >
                                {title}
                              </button>
                              {r.summary.system && !member && <Badge>{t("systemTag")}</Badge>}
                            </span>
                          </td>
                          <td className={styles.cellAgent}>
                            <Icon name="agents" size={12} color={r.summary.agent === "codex" ? "var(--tl-sub)" : "var(--tl-accent)"} />
                            {label(r.summary.agent)}
                          </td>
                          <td className={styles.cellMuted}>{feature ? <Truncate>{feature}</Truncate> : <span className={styles.dash} title={t("noFeature")}>—</span>}</td>
                          <td className={styles.cellMuted} title={`${t(`help_${place}`, { origin: r.summary.origin || "?" })}${folder ? `\n${folder}` : ""}`}>
                            {t(`place_${place}`)}
                            {folder && <span className={styles.folder}> · {folder}</span>}
                          </td>
                          <td className={styles.cellMuted}>{relativeTime(r.summary.updated_ms)}</td>
                          <td className={`${styles.cellMuted} ${styles.num}`}>{r.summary.messages.toLocaleString()}</td>
                        </tr>
                      );
                    };
                    const first = g.rows[0];
                    if (!first) return null;
                    if (g.rows.length === 1) return line(first, false);
                    const open = opened.has(g.key) || g.rows.some((r) => keyOf(r) === selectedKey);
                    const said = first.summary.system ? t(`run_${first.summary.system}`) : first.summary.title;
                    return (
                      <Fragment key={g.key}>
                        <tr className={styles.groupRow} onClick={() => toggleGroup(g.key)}>
                          <td>
                            <span className={styles.cellTitle}>
                              <button
                                className={styles.rowButton}
                                title={`${said}\n${t("sameHelp", { n: g.rows.length })}`}
                                aria-expanded={open}
                                onClick={(e) => {
                                  e.stopPropagation();
                                  toggleGroup(g.key);
                                }}
                              >
                                <span className={open ? styles.chevOpen : styles.chev} aria-hidden>
                                  <Icon name="chev" size={10} />
                                </span>
                                <span className={styles.groupTitle}>{said}</span>
                              </button>
                              <span className={styles.sameCount}>{t("same", { n: g.rows.length })}</span>
                              {first.summary.system && <Badge>{t("systemTag")}</Badge>}
                            </span>
                          </td>
                          <td className={styles.cellAgent}>
                            <Icon name="agents" size={12} color={first.summary.agent === "codex" ? "var(--tl-sub)" : "var(--tl-accent)"} />
                            {label(first.summary.agent)}
                          </td>
                          <td className={styles.cellMuted}>
                            <span className={styles.dash} title={t("noFeature")}>—</span>
                          </td>
                          <td className={styles.cellMuted}>{new Set(g.rows.map(placeOf)).size === 1 ? t(`place_${placeOf(first)}`) : ""}</td>
                          <td className={styles.cellMuted}>{relativeTime(first.summary.updated_ms)}</td>
                          <td className={`${styles.cellMuted} ${styles.num}`}>{g.rows.reduce((n, r) => n + r.summary.messages, 0).toLocaleString()}</td>
                        </tr>
                        {open && g.rows.map((r) => line(r, true))}
                      </Fragment>
                    );
                  })}
                </tbody>
              </table>
            )}
            {!query && groups.length > limit && (
              <Button kind="ghost" onClick={() => setLimit(limit + PAGE)}>
                {t("moreRows", { n: Math.min(PAGE, groups.length - limit).toLocaleString() })}
              </Button>
            )}
          </Page>
        </div>
        {shown && <Detail key={`${selectedKey}:${selected?.n ?? ""}`} repo={repo} shown={shown} onClose={() => setSelected(null)} onElsewhere={openElsewhere} />}
      </div>
    </>
  );
}
