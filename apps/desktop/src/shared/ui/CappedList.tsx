import { useState, type ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import styles from "./ui.module.css";

const text: Dict<"more" | "less"> = {
  en: { more: "Show {n} more", less: "Show less" },
  ko: { more: "{n}개 더 보기", less: "접기" },
};

type Props<T> = {
  items: readonly T[];
  /** How many show before the list is cut. */
  limit?: number;
  /** How many more each press reveals; everything when omitted. */
  step?: number;
  render: (item: T, index: number) => ReactNode;
  as?: "ul" | "ol" | "div";
  className?: string;
  label?: string;
  /** Names the count this list is the rows of: the element that shows the number carries `data-count-of` with the same name, and the layout guard holds the two together. */
  countOf?: string;
  /** The index of an item that must be on screen (the current one): the cut moves past it. */
  reveal?: number;
};

/** A list that may be long: the first `limit` items, then "Show n more". Nothing past the cut is mounted. */
export function CappedList<T>({ items, limit = 8, step, render, as: Tag = "ul", className, label, countOf, reveal = -1 }: Props<T>) {
  const t = useT(text);
  const [asked, setShown] = useState(limit);
  const shown = Math.max(asked, reveal + 1);
  const rest = items.length - shown;
  const Row = Tag === "div" ? "div" : "li";
  return (
    <Tag className={[styles.capped, className].filter(Boolean).join(" ")} aria-label={label} data-count-list={countOf} data-count-total={countOf ? items.length : undefined}>
      {items.slice(0, shown).map(render)}
      {(rest > 0 || shown > limit) && (
        <Row className={styles.cappedMore} data-count-more={Math.max(rest, 0)}>
          {rest > 0 ? (
            <button type="button" className={styles.cappedButton} aria-expanded={false} onClick={() => setShown(step ? shown + step : items.length)}>
              {t("more", { n: (step ? Math.min(step, rest) : rest).toLocaleString() })}
            </button>
          ) : (
            <button type="button" className={styles.cappedButton} aria-expanded onClick={() => setShown(limit)}>
              {t("less")}
            </button>
          )}
        </Row>
      )}
    </Tag>
  );
}
