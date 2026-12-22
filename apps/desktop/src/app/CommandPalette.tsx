import { keepPreviousData, useQuery } from "@tanstack/react-query";
import { call, type SearchHit } from "@threadline/api-client";
import { useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../shared/i18n";
import { useRoute } from "../shared/route";
import styles from "./CommandPalette.module.css";
import { domainHit, filterCommands, hitTarget, mergeResults, score, type Command } from "./palette";

const text: Dict<"palette" | "placeholder" | "jumpPlaceholder" | "search" | "none" | "move" | "open" | "close" | "Features" | "Screens" | "Domains" | "Docs" | "Designs" | "Go to" | "Actions" | "screen" | "doc" | "heading" | "design" | "inDoc" | "domain" | "endpoint" | "table"> = {
  en: {
    palette: "Command palette",
    placeholder: "Search features, screens, endpoints, docs, pages and actions…",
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
  },
  ko: {
    palette: "명령 팔레트",
    placeholder: "기능, 화면, API, 문서, 페이지, 동작 검색…",
    jumpPlaceholder: "기능으로 바로 가기…",
    search: "명령 검색",
    none: "“{query}”와 맞는 항목이 없어요.",
    move: "↑↓ 이동",
    open: "Enter 열기",
    close: "Esc 닫기",
    Features: "기능",
    Screens: "화면",
    Domains: "도메인",
    Docs: "문서",
    Designs: "디자인",
    "Go to": "이동",
    Actions: "동작",
    screen: "화면",
    doc: "문서",
    heading: "문단",
    design: "디자인",
    inDoc: "{title} 안",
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
    return (domains.data ?? []).map((h, i) => {
      const hit = domainHit(h, i);
      return { id: `domain-${h.kind}-${h.domain}-${h.label}`, label: hit.label, hint: hit.hint, tag: t(h.kind), group: "Domains", rank: hit.rank, run: () => go(hit.to) };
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
  const results = useMemo(() => {
    const local = only ? commands.filter((c) => c.group === only) : commands;
    return (query.trim() ? mergeResults(local, [...hits, ...domainHits], query) : filterCommands(local, query)).slice(0, 40);
  }, [commands, only, query, hits, domainHits]);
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
                <span className={styles.label}>{c.label}</span>
                {c.tag && <span className={styles.tag}>{c.tag}</span>}
                {c.hint && <span className={c.tag ? styles.detail : styles.hint}>{c.hint}</span>}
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
