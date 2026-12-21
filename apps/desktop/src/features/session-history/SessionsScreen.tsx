import { useInfiniteQuery, useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type MessageHit, type RepoInfo, type SessionHit, type SessionRow, type Transcript } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useSessionJump, type SessionTarget } from "../../shared/sessionJump";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useT, type Dict } from "../../shared/i18n";
import { filterRows, filtered, folderOf, NO_FILTERS, placeOf, searchParams, turnAt, type AgentFilter, type Place, type Range, type RoleFilter, type Scope, type SearchFilters, type Where } from "./model";
import styles from "./Sessions.module.css";

const text: Dict<
  | "title" | "sub" | "rescan" | "search" | "all" | "threadline" | "outside" | "anyAgent" | "claude_code" | "codex" | "session" | "agent" | "feature"
  | "startedIn" | "last" | "msgs" | "loading" | "empty" | "emptyHint" | "noMatch" | "untitled" | "place_threadline" | "place_terminal" | "place_vscode"
  | "place_script" | "place_orca" | "place_other" | "meta" | "messagesOne" | "messages" | "branch" | "open" | "newFrom" | "continueNew" | "continueIn"
  | "cantResume" | "omitted" | "readingOne" | "where" | "whichAgent" | "close" | "list"
  | "scope" | "thisRepo" | "allRepos" | "role" | "anyRole" | "role_user" | "role_agent" | "role_tool" | "when" | "range_any" | "range_day" | "range_week" | "range_month" | "range_year"
  | "results" | "matchesOne" | "matches" | "moreInSessionOne" | "moreInSession" | "noHits" | "noHitsFiltered" | "clearFilters" | "noneToSearch" | "indexing" | "searching" | "more" | "later"
  | "who_user" | "who_agent" | "who_tool" | "found" | "foundOne" | "inRepo" | "openRepo" | "otherRepo" | "collected" | "openThread" | "leftOut"
> = {
  en: {
    title: "Session history",
    sub: "Every agent chat on this repository, from Threadline, the terminal or your editor",
    rescan: "Read ~/.claude and ~/.codex again",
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
    place_script: "Script",
    place_orca: "Orca",
    place_other: "Elsewhere",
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
    title: "세션 기록",
    sub: "이 저장소의 모든 에이전트 대화. Threadline, 터미널, 에디터 어디서 시작했든",
    rescan: "~/.claude, ~/.codex 다시 읽기",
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
    place_script: "스크립트",
    place_orca: "Orca",
    place_other: "기타",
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
    noHits: "“{query}”가 나온 메시지가 없어요.",
    noHitsFiltered: "이 조건으로는 “{query}”가 나온 메시지가 없어요.",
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

function Segments<V extends string>({ value, options, onChange, name }: { value: V; options: { id: V; label: string }[]; onChange: (v: V) => void; name: string }) {
  return (
    <div className={styles.segments} role="radiogroup" aria-label={name}>
      {options.map((o) => (
        <button key={o.id} role="radio" aria-checked={value === o.id} className={`${styles.segment} ${value === o.id ? styles.segmentOn : ""}`} onClick={() => onChange(o.id)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

/** What the side panel shows: a session from the list, or one a search found (also in another repository). */
type Shown = { agent: string; id: string; title: string; branch: string | null; model: string | null; messages: number | null; row: SessionRow | null; n?: number; elsewhere?: RepoInfo; thread?: string | null };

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
  const meta = [label(s.agent), s.model, s.messages !== null && t.plural(s.messages, "messagesOne", "messages"), s.branch && t("branch", { name: s.branch })].filter(Boolean).join(" · ");
  return (
    <aside className={styles.detail} aria-label={s.title || t("untitled")}>
      <div className={styles.detailHead}>
        <div className={styles.detailTitleRow}>
          <h2 className={styles.detailTitle}>{s.title || t("untitled")}</h2>
          <button className={styles.close} aria-label={t("close")} onClick={onClose}>
            <Icon name="x" size={14} />
          </button>
        </div>
        <span className={styles.detailMeta}>{meta}</span>
      </div>
      <div className={styles.turns}>
        {transcript.isPending && <span className={styles.muted}>{t("readingOne")}</span>}
        {transcript.error && <Notice>{transcript.error.message}</Notice>}
        {transcript.data && <Turns data={transcript.data} at={s.n} />}
      </div>
      {!row && (shown.elsewhere || shown.thread) && (
        <div className={styles.detailActions}>
          {shown.elsewhere && <span className={styles.muted}>{t("otherRepo", { repo: shown.elsewhere.name })}</span>}
          {shown.elsewhere ? (
            <Button kind="primary" onClick={() => onElsewhere(shown.elsewhere!)}>
              {t("openRepo", { repo: shown.elsewhere.name })}
            </Button>
          ) : (
            <Button kind="primary" onClick={() => go({ name: "thread", id: shown.thread! })}>
              {t("openThread")}
            </Button>
          )}
        </div>
      )}
      {row && <div className={styles.detailActions}>
        {adopt.error && <Notice onDismiss={() => adopt.reset()}>{adopt.error.message}</Notice>}
        {!row.resumable && <span className={styles.muted}>{t("cantResume", { agent: label(s.agent) })}</span>}
        {row.feature ? (
          <>
            <Button kind="primary" icon={<Icon name="send" size={12} />} onClick={() => go({ name: "feature", id: row.feature! })}>
              {t("open", { id: row.feature })}
            </Button>
            {row.resumable && (
              <Button kind="ghost" onClick={() => adopt.mutate(null)} disabled={adopt.isPending}>
                {t("newFrom")}
              </Button>
            )}
          </>
        ) : (
          row.resumable && (
            <>
              <Button kind="primary" icon={<Icon name="plus" size={12} />} onClick={() => adopt.mutate(null)} disabled={adopt.isPending}>
                {t("continueNew")}
              </Button>
              {idle.length > 0 && (
                <select className={styles.select} value="" aria-label={t("continueIn")} onChange={(e) => e.target.value && adopt.mutate(e.target.value)} disabled={adopt.isPending}>
                  <option value="">{t("continueIn")}</option>
                  {idle.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.id} · {f.title}
                    </option>
                  ))}
                </select>
              )}
            </>
          )
        )}
      </div>}
    </aside>
  );
}

function Turns({ data, at }: { data: Transcript; at?: number }) {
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
      {data.turns.map((turn, i) =>
        turn.role === "user" ? (
          <div key={i} className={`${styles.user} ${i === target ? styles.found : ""}`} {...mark(i)}>
            {turn.text.length > 600 && i !== target ? `${turn.text.slice(0, 600)}…` : turn.text}
          </div>
        ) : turn.role === "agent" ? (
          <div key={i} className={`${styles.agentTurn} ${i === target ? styles.found : ""}`} {...mark(i)}>
            <span className={styles.who}>
              <Icon name="agents" size={11} color="var(--tl-accent)" />
              {label(data.summary.agent)}
            </span>
            <Markdown text={turn.text} />
          </div>
        ) : (
          <span key={i} className={`${styles.tool} ${i === target ? styles.found : ""}`} title={turn.text} {...mark(i)}>
            <Icon name="chev" size={10} />
            {turn.text}
          </span>
        ),
      )}
      {(data.later ?? 0) > 0 && <span className={styles.muted}>{t("later", { n: data.later ?? 0 })}</span>}
    </>
  );
}

function Snippet({ message }: { message: MessageHit }) {
  return (
    <>
      {message.parts.map((p, i) => (p.hit ? <mark key={i} className={styles.mark}>{p.text}</mark> : <span key={i}>{p.text}</span>))}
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
        <div className={styles.none}>
          <p className={styles.noneTitle}>{indexed === 0 && !filtered(filters) ? t("noneToSearch") : filtered(filters) ? t("noHitsFiltered", { query }) : t("noHits", { query })}</p>
          {filtered(filters) && (
            <Button kind="secondary" onClick={() => onFilters({ ...NO_FILTERS, scope: filters.scope })}>
              {t("clearFilters")}
            </Button>
          )}
        </div>
      )}
      {hits.length > 0 && (
        <ul className={styles.results} aria-label={t("results")}>
          {hits.map((h) => {
            const on = selected?.agent === h.agent && selected.id === h.id;
            const rest = h.matches - h.messages.length;
            return (
              <li key={`${h.repo}:${h.agent}:${h.id}`} className={styles.hit}>
                <div className={styles.hitHead}>
                  <button className={styles.hitTitle} onClick={() => onOpen(h, h.messages[0]?.n)} aria-pressed={on}>
                    {h.title || t("untitled")}
                  </button>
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
  const [selected, setSelected] = useState<SessionTarget | null>(open);
  const [hit, setHit] = useState<SessionHit | null>(null);
  useEffect(() => {
    const timer = setTimeout(() => setQuery(typed.trim()), 250);
    return () => clearTimeout(timer);
  }, [typed]);
  const sessions = useQuery({ queryKey: ["sessions", repo.path, ""], queryFn: () => call("sessions.list", { repo: repo.path, query: "" }), placeholderData: (prev) => prev });
  const rows = filterRows(sessions.data ?? [], where, filters.agent);
  const keyOf = (r: SessionRow) => `${r.summary.agent}:${r.summary.id}`;
  const selectedKey = selected ? `${selected.agent}:${selected.id}` : null;
  const row = (sessions.data ?? []).find((r) => keyOf(r) === selectedKey) ?? null;
  const elsewhere = hit && hit.repo !== repo.path ? (repos.find((r) => r.path === hit.repo) ?? { path: hit.repo, name: hit.repo_name, branch: "" }) : undefined;
  const shown: Shown | null = !selected
    ? null
    : row
      ? { agent: row.summary.agent, id: row.summary.id, title: row.summary.title, branch: row.summary.branch, model: row.summary.model, messages: row.summary.messages, row, n: selected.n }
      : hit && hit.agent === selected.agent && hit.id === selected.id
        ? { agent: hit.agent, id: hit.id, title: hit.title, branch: hit.branch, model: null, messages: null, row: null, n: selected.n, elsewhere, thread: hit.thread }
        : sessions.isSuccess
          ? { agent: selected.agent, id: selected.id, title: "", branch: null, model: null, messages: null, row: null, n: selected.n }
          : null;
  const place = (r: SessionRow) => {
    const p: Place = placeOf(r);
    const folder = p === "threadline" ? "" : folderOf(r, repo.path);
    return folder ? `${t(`place_${p}`)} · ${folder}` : t(`place_${p}`);
  };
  const none = sessions.isSuccess && (sessions.data?.length ?? 0) === 0 && !query;
  const openElsewhere = (other: RepoInfo) => {
    setRepo(other);
    setJump({ query, ...(selected ? { open: selected } : {}) });
    go({ name: "sessions" });
  };
  return (
    <>
      <ScreenHeader crumbs={[{ label: t("title") }]} />
      <div className={styles.body}>
        <div className={styles.main}>
          <div className={styles.top}>
            <div className={styles.heading}>
              <h1 className={styles.title}>{t("title")}</h1>
              <p className={styles.sub}>{t("sub")}</p>
            </div>
            <Button kind="ghost" icon={<Icon name="down" size={13} />} onClick={() => void sessions.refetch()} disabled={sessions.isFetching}>
              {t("rescan")}
            </Button>
          </div>
          <div className={styles.toolbar}>
            <label className={styles.searchBox}>
              <Icon name="search" size={14} />
              <input className={styles.searchInput} value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={t("search")} aria-label={t("search")} />
            </label>
            {query ? (
              <Segments name={t("scope")} value={filters.scope} onChange={(scope: Scope) => setFilters({ ...filters, scope })} options={[{ id: "repo", label: t("thisRepo") }, { id: "all", label: t("allRepos") }]} />
            ) : (
              <Segments name={t("where")} value={where} onChange={setWhere} options={[{ id: "all", label: t("all") }, { id: "threadline", label: t("threadline") }, { id: "outside", label: t("outside") }]} />
            )}
            <Segments name={t("whichAgent")} value={filters.agent} onChange={(agent: AgentFilter) => setFilters({ ...filters, agent })} options={[{ id: "any", label: t("anyAgent") }, { id: "claude_code", label: t("claude_code") }, { id: "codex", label: t("codex") }]} />
          </div>
          {query && (
            <div className={styles.toolbar}>
              <Segments
                name={t("role")}
                value={filters.role}
                onChange={(role: RoleFilter) => setFilters({ ...filters, role })}
                options={[{ id: "any", label: t("anyRole") }, { id: "user", label: t("role_user") }, { id: "agent", label: t("role_agent") }, { id: "tool", label: t("role_tool") }]}
              />
              <select className={styles.select} value={filters.range} aria-label={t("when")} onChange={(e) => setFilters({ ...filters, range: e.target.value as Range })}>
                {(["any", "day", "week", "month", "year"] as const).map((r) => (
                  <option key={r} value={r}>
                    {t(`range_${r}`)}
                  </option>
                ))}
              </select>
            </div>
          )}
          {sessions.error && <Notice>{sessions.error.message}</Notice>}
          {query && (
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
          )}
          {!query && sessions.isPending && <p className={styles.state}>{t("loading")}</p>}
          {none && (
            <div className={styles.empty}>
              <p className={styles.emptyTitle}>{t("empty")}</p>
              <p className={styles.state}>{t("emptyHint")}</p>
            </div>
          )}
          {!query && sessions.isSuccess && !none && rows.length === 0 && <p className={styles.state}>{t("noMatch")}</p>}
          {!query && rows.length > 0 && (
            <table className={styles.table} aria-label={t("list")}>
              <thead>
                <tr>
                  <th>{t("session")}</th>
                  <th>{t("agent")}</th>
                  <th>{t("feature")}</th>
                  <th>{t("startedIn")}</th>
                  <th>{t("last")}</th>
                  <th className={styles.num}>{t("msgs")}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const key = keyOf(r);
                  const pick = () => setSelected({ agent: r.summary.agent, id: r.summary.id });
                  return (
                    <tr key={key} className={key === selectedKey ? styles.rowOn : undefined} onClick={pick}>
                      <td className={styles.cellTitle}>
                        <button className={styles.rowButton} onClick={pick} aria-pressed={key === selectedKey}>
                          {r.summary.title || t("untitled")}
                        </button>
                      </td>
                      <td className={styles.cellAgent}>
                        <Icon name="agents" size={12} color={r.summary.agent === "codex" ? "var(--tl-sub)" : "var(--tl-accent)"} />
                        {label(r.summary.agent)}
                      </td>
                      <td className={styles.cellMuted}>{r.feature ? `${r.feature} · ${r.feature_title ?? ""}` : "—"}</td>
                      <td className={styles.cellMuted} title={r.summary.cwd}>
                        {place(r)}
                      </td>
                      <td className={styles.cellMuted}>{relativeTime(r.summary.updated_ms)}</td>
                      <td className={`${styles.cellMuted} ${styles.num}`}>{r.summary.messages}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
        {shown && <Detail key={`${selectedKey}:${selected?.n ?? ""}`} repo={repo} shown={shown} onClose={() => setSelected(null)} onElsewhere={openElsewhere} />}
      </div>
    </>
  );
}
