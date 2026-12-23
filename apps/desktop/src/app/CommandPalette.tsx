import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { call, type SearchHit, type SessionHit } from "@threadline/api-client";
import { useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../shared/i18n";
import { useRoute } from "../shared/route";
import styles from "./CommandPalette.module.css";
import { pastedLink } from "../entities/link";
import { usePendingLink } from "../shared/pendingLink";
import { useSessionJump } from "../shared/sessionJump";
import { domainHit, filterCommands, hitTarget, linkRows, mergeResults, score, SESSION_RANK, sessionRow, type Command } from "./palette";

const text: Dict<"palette" | "placeholder" | "jumpPlaceholder" | "search" | "none" | "move" | "open" | "close" | "Features" | "Screens" | "Domains" | "Docs" | "Designs" | "Sessions" | "Links" | "Next" | "Go to" | "Actions" | "screen" | "doc" | "heading" | "design" | "inDoc" | "domain" | "endpoint" | "table" | "session" | "untitled" | "askDocs" | "askDocsHint" | "allSessions" | "allSessionsHint" | "linked" | "collected" | "start" | "startPr" | "startIssue"> = {
  en: {
    palette: "Command palette",
    placeholder: "Search features, screens, endpoints, docs, sessions, pages and actions…",
    jumpPlaceholder: "Jump to a feature…",
    search: "Search commands",
    none: "Nothing matches “{query}”.",
    move: "↑↓ to move",
    open: "Enter to open",
    close: "Esc to close",
    Features: "Features",
    Screens: "Screens",
    Domains: "Domains",
    Docs: "Docs",
    Designs: "Designs",
    Next: "Next step",
    "Go to": "Go to",
    Actions: "Actions",
    screen: "Screen",
    doc: "Doc",
    heading: "Section",
    design: "Design",
    inDoc: "in {title}",
    domain: "Domain",
    endpoint: "Endpoint",
    table: "Table",
    Sessions: "Sessions",
    session: "Session",
    untitled: "Untitled session",
    askDocs: "Ask the docs: “{query}”",
    askDocsHint: "An answer from docs and code, with sources",
    allSessions: "Search every agent session for “{query}”",
    allSessionsHint: "Sessions",
    Links: "Links",
    linked: "Linked",
    collected: "Collected",
    start: "New",
    startPr: "Start a feature from pull request {name}",
    startIssue: "Start a feature from issue {name}",
  },
  ko: {
    palette: "명령 팔레트",
    placeholder: "기능, 화면, API, 문서, 세션, 페이지, 동작 검색…",
    jumpPlaceholder: "기능으로 바로 가기…",
    search: "명령 검색",
    none: "“{query}”와(과) 맞는 항목이 없어요.",
    move: "↑↓ 이동",
    open: "Enter 열기",
    close: "Esc 닫기",
    Features: "기능",
    Screens: "화면",
    Domains: "도메인",
    Docs: "문서",
    Designs: "디자인",
    Next: "다음 할 일",
    "Go to": "이동",
    Actions: "동작",
    screen: "화면",
    doc: "문서",
    heading: "문단",
    design: "디자인",
    inDoc: "{title} 안",
    Sessions: "세션",
    session: "세션",
    untitled: "제목 없는 세션",
    askDocs: "문서에 묻기: “{query}”",
    askDocsHint: "문서와 코드에서 근거와 함께 답해요",
    allSessions: "모든 에이전트 세션에서 “{query}” 찾기",
    allSessionsHint: "세션",
    Links: "링크",
    linked: "연결됨",
    collected: "수집됨",
    start: "새로",
    startPr: "PR {name}에서 기능 시작",
    startIssue: "이슈 {name}에서 기능 시작",
    domain: "도메인",
    endpoint: "API",
    table: "테이블",
  },
};

export function CommandPalette({ commands, only, onClose }: { commands: Command[]; only?: Command["group"]; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const repo = useRoute((s) => s.repo);
  const go = useRoute((s) => s.go);
  const [asked, setAsked] = useState("");
  useEffect(() => {
    const id = window.setTimeout(() => setAsked(query.trim()), 90);
    return () => window.clearTimeout(id);
  }, [query]);
  const search = useQuery({
    queryKey: ["search-all", repo?.path ?? "", asked],
    queryFn: () => call("search.all", { repo: repo?.path ?? "", query: asked }),
    enabled: !only && !!repo && asked.length > 0,
    placeholderData: keepPreviousData,
    staleTime: 10_000,
  });
  const domains = useQuery({
    queryKey: ["search-domains", repo?.path ?? "", asked],
    queryFn: () => call("domains.search", { repo: repo?.path ?? "", query: asked, limit: 12 }),
    enabled: !only && !!repo && asked.length > 1,
    placeholderData: keepPreviousData,
    staleTime: 10_000,
  });
  const domainHits = useMemo((): Command[] => {
    if (!query.trim() || only || asked !== query.trim() || domains.isPlaceholderData) return [];
    return (domains.data ?? []).map((h, i, list) => {
      const hit = domainHit(h, i);
      const twin = list.some((x) => x !== h && x.kind === h.kind && x.label === h.label && x.domain === h.domain);
      return { id: `domain-${h.kind}-${h.domain}-${h.label}-${h.file ?? ""}`, label: hit.label, hint: twin && h.file ? h.file : hit.hint, tag: t(h.kind), group: "Domains", rank: hit.rank, run: () => go(hit.to) };
    });
  }, [domains.data, domains.isPlaceholderData, asked, query, only, go, t]);
  const hits = useMemo(() => {
    if (!query.trim() || only) return [];
    const fresh = !search.isPlaceholderData && asked === query.trim();
    return (search.data ?? []).flatMap((h: SearchHit): Command[] => {
      const target = hitTarget(h);
      if (!target || (!fresh && score(`${h.title} ${h.detail}`, query) === null)) return [];
      const hint = h.kind === "heading" ? t("inDoc", { title: h.detail }) : h.detail;
      return [{ id: `hit-${h.kind}-${h.key}-${h.anchor ?? ""}`, label: h.title, hint, tag: t(h.kind as "screen"), group: target.group, rank: h.score, run: () => go(target.to) }];
    });
  }, [search.data, search.isPlaceholderData, asked, query, only, go, t]);
  const repos = useRoute((s) => s.repos);
  const setRepo = useRoute((s) => s.setRepo);
  const jumpTo = useSessionJump((s) => s.set);
  const [said, setSaid] = useState("");
  useEffect(() => {
    const id = window.setTimeout(() => setSaid(query.trim()), 280);
    return () => window.clearTimeout(id);
  }, [query]);
  const sessions = useQuery({
    queryKey: ["search-sessions", repo?.path ?? "", repos.map((r) => r.path), said],
    queryFn: () => call("sessions.search", { search: { query: said, repos: [...new Set([repo?.path ?? "", ...repos.map((r) => r.path)])].filter(Boolean), limit: 6 } }),
    enabled: !only && !!repo && said.length >= 2,
    placeholderData: keepPreviousData,
    staleTime: 10_000,
  });
  const sessionHits = useMemo(() => {
    if (!query.trim() || only || !repo || said !== query.trim()) return [];
    const found = (sessions.isPlaceholderData ? [] : (sessions.data?.hits ?? [])).map((h: SessionHit, i): Command => {
      const row = sessionRow(h, t("untitled"), repo.path);
      return {
        ...row,
        tag: t("session"),
        group: "Sessions",
        rank: SESSION_RANK - i,
        run: () => {
          const other = h.repo !== repo.path ? repos.find((r) => r.path === h.repo) : undefined;
          if (other) setRepo(other);
          jumpTo({ query: said, open: { agent: h.agent, id: h.id, ...(h.messages[0] ? { n: h.messages[0].n } : {}) } });
          go({ name: "sessions" });
        },
      };
    });
    const all: Command = { id: "session-search-all", label: t("allSessions", { query: said }), hint: t("allSessionsHint"), group: "Sessions", rank: SESSION_RANK - 10, run: () => {
      jumpTo({ query: said });
      go({ name: "sessions" });
    } };
    return found.length > 0 ? [...found.slice(0, 3), all] : [];
  }, [sessions.data, sessions.isPlaceholderData, said, query, only, repo, repos, setRepo, jumpTo, go, t]);
  const pasted = !only && !!repo && pastedLink(asked) ? asked : "";
  const linked = useQuery({ queryKey: ["links-find", repo?.path ?? "", pasted], queryFn: () => call("links.find", { repo: repo?.path ?? "", query: pasted }), enabled: !!pasted, retry: false, staleTime: 15_000 });
  const setLink = usePendingLink((x) => x.set);
  const linkHits = useMemo(() => {
    if (!pasted || pasted !== query.trim() || !linked.data) return [];
    const pr = linked.data.link.kind === "pull_request";
    const openLink = (to: { name: "feature"; id: string } | { name: "thread"; id: string } | { name: "new"; link: string }) => {
      if (to.name !== "new") return go(to);
      setLink(to.link);
      go({ name: "new" });
    };
    return linkRows(linked.data, pasted, (name) => t(pr ? "startPr" : "startIssue", { name })).map((r, i): Command => ({ id: r.id, label: r.label, hint: r.hint, tag: t(r.tag), group: "Links", rank: 100 - i, run: () => openLink(r.to) }));
  }, [linked.data, pasted, query, go, setLink, t]);
  const results = useMemo(() => {
    const local = only ? commands.filter((c) => c.group === only) : commands;
    const typed = query.trim();
    // A question (several words, or ending in a question mark) can be asked of the docs straight from here.
    const askable = !only && !!repo && !pasted && (typed.endsWith("?") || typed.split(/\s+/).length >= 3);
    const askHit: Command[] = askable ? [{ id: "ask-docs", label: t("askDocs", { query: typed }), hint: t("askDocsHint"), group: "Docs", rank: typed.endsWith("?") ? 95 : 35, run: () => go({ name: "docs", view: "ask", q: typed }) }] : [];
    return (typed ? mergeResults(local, [...linkHits, ...askHit, ...hits, ...domainHits, ...sessionHits], query) : filterCommands(local, query)).slice(0, 60);
  }, [commands, only, query, hits, domainHits, sessionHits, linkHits, repo, pasted, go, t]);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  const run = (c: Command | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-label={t("palette")}>
      <input
        className={styles.input}
        autoFocus
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        placeholder={only ? t("jumpPlaceholder") : t("placeholder")}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setIndex(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") {
            e.preventDefault();
            setIndex((i) => Math.min(i + 1, results.length - 1));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setIndex((i) => Math.max(i - 1, 0));
          } else if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            run(results[index]);
          }
        }}
        aria-label={t("search")}
        role="combobox"
        aria-expanded="true"
        aria-controls="palette-list"
        aria-activedescendant={results[index] ? `cmd-${results[index].id}` : undefined}
      />
      <ul id="palette-list" className={styles.list} role="listbox">
        {results.length === 0 && <li className={styles.none}>{t("none", { query })}</li>}
        {results.map((c, i) => {
          const header = results[i - 1]?.group !== c.group ? c.group : null;
          return (
            <li key={c.id} role="presentation">
              {header && <span className={styles.group}>{t(header)}</span>}
              <button
                id={`cmd-${c.id}`}
                role="option"
                aria-selected={i === index}
                className={i === index ? styles.itemOn : styles.item}
                onMouseMove={() => setIndex(i)}
                onClick={() => run(c)}
              >
                <span className={styles.label} title={c.label}>
                  {c.label}
                </span>
                {c.tag && <span className={styles.tag}>{c.tag}</span>}
                {c.hint && (
                  <span className={styles.detail} title={c.hint}>
                    {c.hint}
                  </span>
                )}
                {c.keys && <span className={styles.keys}>{c.keys}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <div className={styles.foot}>
        <span>{t("move")}</span>
        <span>{t("open")}</span>
        <span>{t("close")}</span>
      </div>
    </dialog>
  );
}
