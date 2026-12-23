import { useState } from "react";
import { CallerRows } from "../../../entities/api-links";
import { Source } from "../../../entities/source";
import { useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { SidePanel } from "../../../shared/ui";
import { useEndpoint } from "./api";
import { domainText } from "./domainText";
import styles from "./Domains.module.css";

/** One endpoint: where it is handled, who may call it, what it takes and returns, and what calls it. */
export function EndpointPanel({ repo, domain, method, path, file, onClose }: { repo: string; domain: string; method: string; path: string; file?: string; onClose: () => void }) {
  const t = useT(domainText);
  const go = useRoute((s) => s.go);
  const detail = useEndpoint(repo, domain, method, path, file);
  const [at, setAt] = useState<{ path: string; line: number } | null>(null);
  const e = detail.data?.endpoint;
  const shown = at ?? (e ? { path: e.file, line: e.line } : null);
  return (
    <SidePanel title={t("endpoint")} onClose={onClose} className={styles.panel}>
      <div className={styles.panelBody} role="group" aria-label={`${method} ${path}`}>
        <div className={styles.panelRoute}>
          <span className={styles.method} data-method={method}>
            {method}
          </span>
          <code className={styles.panelPath}>{path}</code>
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
              {detail.data.callers.length === 0 ? <p className={styles.muted}>{t("callersNone")}</p> : <CallerRows callers={detail.data.callers} />}
            </section>
          </>
        )}
      </div>
    </SidePanel>
  );
}
