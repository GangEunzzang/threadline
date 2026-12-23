import { useQuery } from "@tanstack/react-query";
import { call } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useMemo, useState } from "react";
import { highlightLines, languageOf } from "../../shared/highlight";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Source.module.css";

const text: Dict<"source" | "loading" | "showAll" | "showLess"> = {
  en: { source: "Source", loading: "Loading…", showAll: "Show all {n} lines", showLess: "Show fewer lines" },
  ko: { source: "소스", loading: "불러오는 중…", showAll: "{n}줄 모두 보기", showLess: "줄여서 보기" },
};

const PREVIEW = 24;
const BEFORE = 6;

const scopeClass = (scopes: string[]) =>
  scopes
    .flatMap((s) => s.split(" "))
    .map((s) => styles[`hl_${s}`])
    .filter(Boolean)
    .join(" ");

export function useSource(repo: string, path: string | null, line: number) {
  return useQuery({ queryKey: ["domain-source", repo, path ?? "", line], queryFn: () => call("domains.source", { repo, path: path ?? "", line }), enabled: !!path, retry: false, staleTime: 30_000 });
}

/** A stretch of a file, with the line asked for marked. */
export function Source({ repo, path, line }: { repo: string; path: string; line: number }) {
  const t = useT(text);
  const source = useSource(repo, path, line);
  const [all, setAll] = useState(false);
  const parts = useMemo(() => (source.data ? highlightLines(source.data.lines.join("\n"), languageOf(path)) : null), [source.data, path]);
  if (source.error) return <Notice>{source.error.message}</Notice>;
  if (!source.data) return <p className={styles.muted}>{t("loading")}</p>;
  const start = source.data.start;
  const lines = source.data.lines;
  const long = lines.length > PREVIEW + 4;
  const from = long && !all ? Math.max(0, Math.min(line - start - BEFORE, lines.length - PREVIEW)) : 0;
  const shown = long && !all ? lines.slice(from, from + PREVIEW) : lines;
  return (
    <div className={styles.source} role="region" aria-label={`${t("source")}: ${path}`}>
      <div className={styles.sourceHead}>
        <Icon name="files" size={12} />
        <code className={styles.sourcePath} title={`${path}:${line}`}>
          {path}:{line}
        </code>
      </div>
      <pre className={styles.code}>
        {shown.map((text, n) => {
          const i = from + n;
          const part = parts?.[i];
          return (
            <span key={i} className={styles.codeLine} data-at={start + i === line || undefined}>
              <span className={styles.lineNo}>{start + i}</span>
              <code>{part ? part.map((p, k) => (p.scopes.length ? <span key={k} className={scopeClass(p.scopes)}>{p.text}</span> : p.text)) : text || " "}</code>
            </span>
          );
        })}
      </pre>
      {long && (
        <button className={styles.more} aria-expanded={all} onClick={() => setAll(!all)}>
          <Icon name={all ? "up" : "down"} size={12} />
          {all ? t("showLess") : t("showAll", { n: lines.length })}
        </button>
      )}
    </div>
  );
}
