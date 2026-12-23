import type { FeatureId, FileHit } from "@threadline/api-client";
import { Kbd } from "@threadline/ui";
import { useDeferredValue, useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { useFileSearch } from "./api";
import { baseName, dirName, marked, parseQuery } from "./model";
import styles from "./Files.module.css";

const text: Dict<"title" | "placeholder" | "none" | "searching" | "goLine" | "hint" | "recent" | "error"> = {
  en: {
    title: "Open a file",
    placeholder: "Open a file",
    none: "No files match “{query}”.",
    searching: "Searching…",
    goLine: "Go to line {line}",
    hint: "Type : to go to a line",
    recent: "Recently open",
    error: "Couldn’t search: {error}",
  },
  ko: {
    title: "파일 열기",
    placeholder: "파일 열기",
    none: "“{query}”와(과) 맞는 파일 없음",
    searching: "찾는 중…",
    goLine: "{line}행으로 이동",
    hint: ": 입력 시 행 이동",
    recent: "최근 연 파일",
    error: "검색 실패: {error}",
  },
};

type Row = { kind: "file"; hit: FileHit; recent: boolean } | { kind: "line"; line: number };

const LETTER = { added: "A", modified: "M", deleted: "D" } as const;

export function QuickOpen({ repo, id, active, recent, onOpen, onClose }: {
  repo: string;
  id: FeatureId;
  active: string | null;
  recent: string[];
  onOpen: (path: string, line?: number) => void;
  onClose: () => void;
}) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const [input, setInput] = useState("");
  const [index, setIndex] = useState(0);
  const { query, line } = parseQuery(input);
  const deferred = useDeferredValue(query);
  const search = useFileSearch(repo, id, deferred);
  useEffect(() => {
    ref.current?.showModal();
  }, []);

  const rows: Row[] = useMemo(() => {
    if (line !== null && query === "" && active) return [{ kind: "line", line }];
    const hits = search.data ?? [];
    if (query !== "") return hits.map((hit) => ({ kind: "file", hit, recent: false }));
    const open = recent.filter((p) => p !== active).map((path) => ({ kind: "file" as const, hit: hits.find((h) => h.path === path) ?? { path, positions: [], change: null }, recent: true }));
    const rest = hits.filter((h) => !recent.includes(h.path)).map((hit) => ({ kind: "file" as const, hit, recent: false }));
    return [...open, ...rest];
  }, [search.data, query, line, recent, active]);

  const pick = (row: Row | undefined) => {
    if (!row) return;
    onClose();
    if (row.kind === "line") {
      if (active) onOpen(active, row.line);
    } else onOpen(row.hit.path, line ?? undefined);
  };

  return (
    <dialog ref={ref} className={styles.quick} onClose={onClose} aria-label={t("title")}>
      <input
        className={styles.quickInput}
        autoFocus
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        placeholder={t("placeholder")}
        value={input}
        onChange={(e) => {
          setInput(e.target.value);
          setIndex(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") {
            e.preventDefault();
            setIndex((i) => Math.min(i + 1, rows.length - 1));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setIndex((i) => Math.max(i - 1, 0));
          } else if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            pick(rows[index]);
          }
        }}
        aria-label={t("title")}
        role="combobox"
        aria-expanded="true"
        aria-controls="quick-open-list"
        aria-activedescendant={rows[index] ? `qo-${index}` : undefined}
      />
      <ul id="quick-open-list" className={styles.quickList} role="listbox">
        {search.error && <li className={styles.quickNone}>{t("error", { error: search.error.message })}</li>}
        {!search.error && rows.length === 0 && <li className={styles.quickNone}>{search.isFetching || !search.data ? t("searching") : t("none", { query })}</li>}
        {rows.map((r, i) => {
          const on = i === index;
          if (r.kind === "line")
            return (
              <li key="line" role="presentation">
                <button id={`qo-${i}`} role="option" aria-selected={on} className={on ? styles.quickOn : styles.quickItem} onClick={() => pick(r)}>
                  <span className={styles.quickName}>{t("goLine", { line: r.line })}</span>
                  <span className={styles.quickDir}>{active ? baseName(active) : ""}</span>
                </button>
              </li>
            );
          const name = baseName(r.hit.path);
          const dir = dirName(r.hit.path);
          const offset = r.hit.path.length - name.length;
          const header = r.recent && i === 0 ? t("recent") : null;
          return (
            <li key={r.hit.path} role="presentation">
              {header && <span className={styles.quickGroup}>{header}</span>}
              <button id={`qo-${i}`} role="option" aria-selected={on} className={on ? styles.quickOn : styles.quickItem} title={r.hit.path} onMouseMove={() => setIndex(i)} onClick={() => pick(r)}>
                <span className={styles.quickName}>
                  {marked(name, r.hit.positions, [...r.hit.path.slice(0, offset)].length).map((part, j) => (part.on ? <mark key={j}>{part.text}</mark> : <span key={j}>{part.text}</span>))}
                </span>
                <span className={styles.quickDir}>
                  {marked(dir, r.hit.positions).map((part, j) => (part.on ? <mark key={j}>{part.text}</mark> : <span key={j}>{part.text}</span>))}
                </span>
                {r.hit.change && <span className={`${styles.mark} ${styles[`mark_${r.hit.change}`]}`}>{LETTER[r.hit.change]}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <div className={styles.quickFoot}>
        <span>
          <Kbd>↑↓</Kbd> <Kbd>↵</Kbd>
        </span>
        <span>{t("hint")}</span>
      </div>
    </dialog>
  );
}
