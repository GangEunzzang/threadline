import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../i18n";
import { InlineMarkdown } from "../Markdown";
import styles from "./ui.module.css";

const words: Dict<"all" | "less"> = {
  en: { all: "Show all", less: "Show less" },
  ko: { all: "전체 보기", less: "접기" },
};

type Props = {
  /** Whose words these are, in the app's language: "Agent's report", "From the spec". */
  label: string;
  /** One passage, cut after `lines` with a way to read all of it. */
  text?: string;
  /** Rows of quoted material (a question and its answer) in place of one passage. */
  children?: ReactNode;
  lines?: 1 | 2 | 3;
  /** `line` sits under the thing it is about; `block` stands alone in a card. */
  size?: "block" | "line";
  className?: string;
};

/**
 * Words Threadline did not write: an agent's report, a stored answer, a line from a spec. A neutral well with a label saying whose they are,
 * so they never read as a title or as the app's own sentence, whatever language they are in.
 */
export function Quoted({ label, text, children, lines = 2, size = "block", className }: Props) {
  const t = useT(words);
  const body = useRef<HTMLSpanElement>(null);
  const [open, setOpen] = useState(false);
  const [cut, setCut] = useState(false);
  useLayoutEffect(() => {
    const el = body.current;
    if (!el || open) return;
    const measure = () => setCut(el.scrollHeight > el.clientHeight + 1);
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, [open, text]);
  const Tag = size === "line" ? "span" : "div";
  return (
    <Tag role="group" aria-label={label} className={[styles.quoted, size === "line" && styles.quotedLine, className].filter(Boolean).join(" ")}>
      <span className={styles.quotedLabel}>{label}</span>
      {text !== undefined ? (
        <>
          <span ref={body} className={open ? styles.quotedBody : `${styles.quotedBody} ${styles.quotedClamp}`} data-lines={lines}>
            <InlineMarkdown text={text} />
          </span>
          {cut && (
            <button type="button" className={styles.quotedMore} aria-expanded={open} onClick={() => setOpen(!open)}>
              {t(open ? "less" : "all")}
            </button>
          )}
        </>
      ) : (
        children
      )}
    </Tag>
  );
}
