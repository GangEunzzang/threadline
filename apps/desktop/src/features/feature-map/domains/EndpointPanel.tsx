import { Icon } from "@threadline/ui";
import { useMemo, useState } from "react";
import { highlightLines, languageOf } from "../../../shared/highlight";
import { useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { useEndpoint, useSource } from "./api";
import { domainText } from "./domainText";
import styles from "./Domains.module.css";

const scopeClass = (scopes: string[]) =>
  scopes
    .flatMap((s) => s.split(" "))
    .map((s) => styles[`hl_${s}`])
    .filter(Boolean)
    .join(" ");

/** A stretch of a file, with the line asked for marked. */
export function Source({ repo, path, line }: { repo: string; path: string; line: number }) {
  const t = useT(domainText);
  const source = useSource(repo, path, line);
  const parts = useMemo(() => (source.data ? highlightLines(source.data.lines.join("\n"), languageOf(path)) : null), [source.data, path]);
  if (source.error) return <Notice>{source.error.message}</Notice>;
  if (!source.data) return <p className={styles.muted}>{t("loading")}</p>;
  const start = source.data.start;
  return (
    <div className={styles.source} role="region" aria-label={`${t("source")}: ${path}`}>
      <div className={styles.sourceHead}>
        <Icon name="files" size={12} />
        <code className={styles.sourcePath} title={`${path}:${line}`}>
          {path}:{line}
        </code>
      </div>
      <pre className={styles.code}>
        {source.data.lines.map((text, i) => (
          <span key={i} className={styles.codeLine} data-at={start + i === line || undefined}>
            <span className={styles.lineNo}>{start + i}</span>
            <code>{parts?.[i] ? parts[i].map((p, k) => (p.scopes.length ? <span key={k} className={scopeClass(p.scopes)}>{p.text}</span> : p.text)) : text || " "}</code>
          </span>
        ))}
      </pre>
    </div>
  );
}

/** One endpoint: where it is handled, who may call it, what it takes and returns, and what calls it. */
export function EndpointPanel({ repo, method, path, onClose }: { repo: string; method: string; path: string; onClose: () => void }) {
  const t = useT(domainText);
  const go = useRoute((s) => s.go);
  const detail = useEndpoint(repo, method, path);
  const [at, setAt] = useState<{ path: string; line: number } | null>(null);
  const e = detail.data?.endpoint;
  const shown = at ?? (e ? { path: e.file, line: e.line } : null);
  return (
    <aside className={styles.panel} aria-label={`${method} ${path}`}>
      <div className={styles.panelHead}>
        <span className={styles.method} data-method={method}>
          {method}
        </span>
        <code className={styles.panelPath} title={path}>
          {path}
        </code>
        <button className={styles.iconButton} aria-label={t("close")} onClick={onClose}>
          <Icon name="x" size={14} />
        </button>
      </div>
      {detail.error && <Notice>{detail.error.message}</Notice>}
      {!detail.data && !detail.error && <p className={styles.muted}>{t("loading")}</p>}
      {detail.data && e && (
        <>
          {e.summary && <p className={styles.summaryLine}>{e.summary}</p>}
          {e.spec === "spec_only" && <p className={styles.muted}>{t("specOnly")}</p>}
          {e.spec === "unlisted" && <p className={styles.muted}>{t("unlisted")}</p>}
          <dl className={styles.facts}>
            <dt>{t("handler")}</dt>
            <dd>
              <button className={styles.fileLink} onClick={() => setAt({ path: e.file, line: e.line })} aria-current={shown?.path === e.file && shown.line === e.line ? "true" : undefined}>
                <code>{e.handler || e.file}</code>
                <span className={styles.muted}>
                  {e.file}:{e.line}
                </span>
              </button>
              {detail.data.siblings > 0 && <span className={styles.muted}>{t("siblings", { n: detail.data.siblings })}</span>}
            </dd>
            {e.auth.length > 0 && (
              <>
                <dt>{t("guard")}</dt>
                <dd className={styles.chips}>
                  {e.auth.map((a) => (
                    <code key={a} className={styles.chip}>
                      {a}
                    </code>
                  ))}
                </dd>
              </>
            )}
            {detail.data.models.map((m) => (
              <div key={`${m.role}-${m.name}`} className={styles.factRow}>
                <dt>{m.role === "request" ? t("request") : t("response")}</dt>
                <dd>
                  {m.file ? (
                    <button className={styles.fileLink} onClick={() => setAt({ path: m.file ?? "", line: m.line })} aria-current={shown?.path === m.file && shown.line === m.line ? "true" : undefined}>
                      <code>{m.name}</code>
                      <span className={styles.muted}>
                        {m.file}:{m.line}
                      </span>
                    </button>
                  ) : (
                    <>
                      <code>{m.name}</code> <span className={styles.muted}>{t("notFound")}</span>
                    </>
                  )}
                </dd>
              </div>
            ))}
            {detail.data.docs.length > 0 && (
              <>
                <dt>{t("mentionedIn")}</dt>
                <dd className={styles.docLinks}>
                  {detail.data.docs.map((d) => (
                    <button key={d.path} className={styles.link} onClick={() => go({ name: "docs", path: d.path })}>
                      {d.title}
                    </button>
                  ))}
                </dd>
              </>
            )}
          </dl>
          {shown && e.spec !== "spec_only" && <Source repo={repo} path={shown.path} line={shown.line} />}
          <section className={styles.callers} aria-label={t("calledBy")}>
            <h3 className={styles.label}>{t("calledBy")}</h3>
            {detail.data.callers.length === 0 ? (
              <p className={styles.muted}>{t("callersNone")}</p>
            ) : (
              <ul className={styles.rows}>
                {detail.data.callers.map((c) => (
                  <li key={`${c.repo}-${c.file}-${c.line}`} className={styles.row}>
                    <span className={styles.rowTitle}>{c.name}</span>
                    <code className={styles.rowMeta}>
                      {c.repo} · {c.file}:{c.line}
                    </code>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </>
      )}
    </aside>
  );
}
