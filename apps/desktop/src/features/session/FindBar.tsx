import { Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { clearPaint, findRanges, paint } from "./find";
import styles from "./Composer.module.css";

const text: Dict<"label" | "placeholder" | "count" | "none" | "prev" | "next" | "close"> = {
  en: { label: "Find in chat", placeholder: "Find in chat", count: "{at} of {total}", none: "No results", prev: "Previous match", next: "Next match", close: "Close" },
  ko: { label: "대화에서 찾기", placeholder: "대화에서 찾기", count: "{total}개 중 {at}", none: "결과 없음", prev: "이전 결과", next: "다음 결과", close: "닫기" },
};

/** ⌘F in the chat: highlights every match in the thread and steps through them. */
export function FindBar({ scope, version, onClose }: { scope: RefObject<HTMLElement | null>; version: unknown; onClose: () => void }) {
  const t = useT(text);
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [ranges, setRanges] = useState<Range[]>([]);
  const [current, setCurrent] = useState(0);

  useEffect(() => {
    input.current?.focus();
    input.current?.select();
    return clearPaint;
  }, []);

  useLayoutEffect(() => {
    const root = scope.current;
    const found = root ? findRanges(root, query) : [];
    // eslint-disable-next-line react-hooks/set-state-in-effect -- matches come from the rendered thread, readable only after render
    setRanges(found);
    setCurrent((c) => (found.length === 0 ? 0 : Math.min(c, found.length - 1)));
  }, [query, scope, version]);

  useLayoutEffect(() => {
    paint(ranges, current);
    const at = ranges[current];
    const el = at?.startContainer.parentElement;
    el?.scrollIntoView({ block: "center" });
  }, [ranges, current]);

  const step = (by: number) => ranges.length && setCurrent((c) => (c + by + ranges.length) % ranges.length);

  return (
    <div className={styles.find} role="search" aria-label={t("label")} data-find-skip>
      <Icon name="search" size={13} />
      <input
        ref={input}
        className={styles.findInput}
        value={query}
        placeholder={t("placeholder")}
        aria-label={t("label")}
        onChange={(e) => {
          setQuery(e.target.value);
          setCurrent(0);
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing || e.keyCode === 229) return;
          if (e.key === "Enter") {
            e.preventDefault();
            step(e.shiftKey ? -1 : 1);
          } else if (e.key === "Escape") {
            e.preventDefault();
            e.stopPropagation();
            onClose();
          }
        }}
      />
      <span className={styles.findCount} aria-live="polite">
        {query.trim() ? (ranges.length ? t("count", { at: current + 1, total: ranges.length }) : t("none")) : ""}
      </span>
      <button type="button" className={styles.iconButton} aria-label={t("prev")} title={`${t("prev")} (⇧Enter)`} disabled={ranges.length === 0} onClick={() => step(-1)}>
        <span className={styles.flip}>
          <Icon name="down" size={12} />
        </span>
      </button>
      <button type="button" className={styles.iconButton} aria-label={t("next")} title={`${t("next")} (Enter)`} disabled={ranges.length === 0} onClick={() => step(1)}>
        <Icon name="down" size={12} />
      </button>
      <button type="button" className={styles.iconButton} aria-label={t("close")} title={`${t("close")} (Esc)`} onClick={onClose}>
        <Icon name="x" size={12} />
      </button>
    </div>
  );
}
