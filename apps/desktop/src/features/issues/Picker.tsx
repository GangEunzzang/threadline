import { Icon } from "@threadline/ui";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import styles from "./Issues.module.css";

export type Option = { id: string; label: string; mark?: ReactNode; hint?: string };

type Props = {
  title: string;
  placeholder: string;
  empty: string;
  options: Option[];
  selected: string[];
  /** Several can be on at once; Enter and a click toggle, Esc closes. */
  multi?: boolean;
  onPick: (id: string) => void;
  onClose: () => void;
};

/** Linear's command menu for one property: type to filter, ↑↓ and Enter to pick, a digit for the first nine. */
export function Picker({ title, placeholder, empty, options, selected, multi, onPick, onClose }: Props) {
  const [q, setQ] = useState("");
  const shown = useMemo(() => {
    const needle = q.trim().toLowerCase();
    return needle ? options.filter((o) => o.label.toLowerCase().includes(needle)) : options;
  }, [options, q]);
  const [at, setAt] = useState(() => Math.max(0, options.findIndex((o) => selected.includes(o.id))));
  const input = useRef<HTMLInputElement>(null);
  const list = useRef<HTMLDivElement>(null);
  const before = useRef<Element | null>(null);
  useEffect(() => {
    before.current = document.activeElement;
    input.current?.focus();
    return () => {
      if (before.current instanceof HTMLElement && before.current.isConnected) before.current.focus();
    };
  }, []);
  useEffect(() => {
    list.current?.querySelector('[data-at="true"]')?.scrollIntoView({ block: "nearest" });
  }, [at]);
  const index = Math.min(at, Math.max(0, shown.length - 1));
  const pick = (o: Option | undefined) => {
    if (!o) return;
    onPick(o.id);
    if (!multi) onClose();
  };
  return (
    <div className={styles.pickerLayer} onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className={styles.picker} role="dialog" aria-label={title}>
        <input
          ref={input}
          className={styles.pickerInput}
          value={q}
          placeholder={placeholder}
          aria-label={title}
          role="combobox"
          aria-expanded="true"
          aria-controls="issue-picker-list"
          onChange={(e) => {
            setQ(e.target.value);
            setAt(0);
          }}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === "ArrowDown" || e.key === "ArrowUp") {
              e.preventDefault();
              setAt((index + (e.key === "ArrowDown" ? 1 : shown.length - 1)) % Math.max(1, shown.length));
            } else if (e.key === "Enter") {
              e.preventDefault();
              pick(shown[index]);
            } else if (e.key === "Escape") {
              e.preventDefault();
              e.stopPropagation();
              onClose();
            } else if (!q && /^[1-9]$/.test(e.key) && shown[Number(e.key) - 1]) {
              e.preventDefault();
              pick(shown[Number(e.key) - 1]);
            }
          }}
        />
        <div ref={list} id="issue-picker-list" className={styles.pickerList} role="listbox" aria-label={title} aria-multiselectable={multi || undefined}>
          {shown.length === 0 && <p className={styles.pickerEmpty}>{empty}</p>}
          {shown.map((o, i) => {
            const on = selected.includes(o.id);
            return (
              <button key={o.id} type="button" role="option" aria-selected={on} data-at={i === index} className={i === index ? `${styles.pickerItem} ${styles.pickerAt}` : styles.pickerItem} onMouseEnter={() => setAt(i)} onClick={() => pick(o)}>
                <span className={styles.pickerMark}>{o.mark}</span>
                <span className={styles.pickerLabel}>{o.label}</span>
                {o.hint && <span className={styles.pickerHint}>{o.hint}</span>}
                <span className={styles.pickerCheck}>{on && <Icon name="check" size={14} />}</span>
                {!q && i < 9 && <span className={styles.pickerKey}>{i + 1}</span>}
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
}
