import type { Token } from "marked";
import { useState, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Truncate } from "../../shared/ui";
import styles from "./Endpoints.module.css";
import { loneToken, type Routes } from "./tableLayout";

const text: Dict<"more" | "shown"> = {
  en: { more: "Show {n} more", shown: "{shown} of {total} endpoints" },
  ko: { more: "{n}개 더 보기", shown: "엔드포인트 {total}개 중 {shown}개" },
};

const FIRST = 60;
const STEP = 300;

type Props = {
  routes: Routes;
  /** How many rows to mount when the caller holds the rest of a long table itself. */
  rows?: number;
  label: string;
  inline: (tokens: Token[]) => ReactNode;
  link: (href: string, title: string | null | undefined, children: ReactNode) => ReactNode;
};

/**
 * A table of endpoints as a list, one row each: the method, the whole path on one line (cut in the middle when it
 * can't fit, whole on hover), then what the row says about it, beside the path in a wide pane and under it in a narrow one.
 */
/** A name cut in the middle for the eye, whole for a screen reader and for anything that reads the text. */
function Name({ text }: { text: string }) {
  return (
    <>
      <span className={styles.whole}>{text}</span>
      <span className={styles.cut} aria-hidden>
        <Truncate middle>{text}</Truncate>
      </span>
    </>
  );
}

export function Endpoints({ routes, rows, label, inline, link }: Props) {
  const t = useT(text);
  const [asked, setAsked] = useState(FIRST);
  const shown = rows ?? asked;
  const left = routes.rows.length - shown;
  return (
    <>
    <div className={styles.list} role="list" aria-label={label} data-doc-endpoints>
      {routes.rows.slice(0, shown).map((row, r) => {
        const path = <Name text={row.path.text} />;
        const rest = row.rest.filter((c) => c.text.trim() !== "");
        return (
          <div key={r} className={styles.row} role="listitem">
            <span className={styles.method} data-method={row.method}>
              {row.method}
            </span>
            <span className={styles.path} title={row.path.text}>
              {row.path.href ? link(row.path.href, row.path.text, path) : path}
            </span>
            {rest.length > 0 && (
              <span className={styles.rest} data-cells={rest.length}>
                {rest.map((c, j) => {
                  const lone = loneToken(c.tokens);
                  const name = lone && <Name text={lone.text} />;
                  return (
                    <span key={j} className={styles.cell}>
                      {!lone ? inline(c.tokens) : lone.kind === "link" && lone.href ? link(lone.href, lone.title ?? lone.text, name) : <code className={styles.name}>{name}</code>}
                    </span>
                  );
                })}
              </span>
            )}
          </div>
        );
      })}
    </div>
    {left > 0 && (
      <div className={styles.more}>
        <span>{t("shown", { shown: shown.toLocaleString(), total: routes.rows.length.toLocaleString() })}</span>
        <button type="button" className={styles.moreButton} onClick={() => setAsked(shown + STEP)}>
          {t("more", { n: Math.min(STEP, left).toLocaleString() })}
        </button>
      </div>
    )}
    </>
  );
}
