import type { Token } from "marked";
import { useState, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Truncate } from "../../shared/ui";
import styles from "./Fields.module.css";
import type { Fields as FieldRows } from "./tableLayout";

const text: Dict<"more" | "shown"> = {
  en: { more: "Show {n} more", shown: "{shown} of {total}" },
  ko: { more: "{n}개 더 보기", shown: "{total}개 중 {shown}개" },
};

const FIRST = 30;
const STEP = 300;

type Props = {
  fields: FieldRows;
  /** How many rows to mount when the caller holds the rest of a long table itself. */
  rows?: number;
  label: string;
  inline: (tokens: Token[]) => ReactNode;
};

/**
 * Named things with their type as a list, one row each: the name, its type, then only what is known about it as short
 * tags (a key, a link to what it points at, a default). A row with nothing more to say is just the name and the type.
 */
export function Fields({ fields, rows, label, inline }: Props) {
  const t = useT(text);
  const [asked, setAsked] = useState(FIRST);
  const shown = rows ?? asked;
  const left = fields.rows.length - shown;
  return (
    <>
      <div className={styles.list} role="list" aria-label={label} data-doc-fields>
        {fields.rows.slice(0, shown).map((row, r) => (
          <div key={r} className={styles.row} role="listitem">
            <span className={styles.name} title={row.name}>
              <Truncate middle>{row.name}</Truncate>
            </span>
            <span className={styles.kind} title={row.kind}>
              <Truncate middle>{row.kind}</Truncate>
            </span>
            {row.facts && <span className={styles.facts}>{inline(row.facts.tokens)}</span>}
          </div>
        ))}
      </div>
      {left > 0 && (
        <div className={styles.more}>
          <span>{t("shown", { shown: shown.toLocaleString(), total: fields.rows.length.toLocaleString() })}</span>
          <button type="button" className={styles.moreButton} onClick={() => setAsked(shown + STEP)}>
            {t("more", { n: Math.min(STEP, left).toLocaleString() })}
          </button>
        </div>
      )}
    </>
  );
}
