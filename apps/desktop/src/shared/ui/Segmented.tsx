import { useRef, type KeyboardEvent, type ReactNode } from "react";
import styles from "./ui.module.css";

export type SegmentedOption<V extends string> = { value: V; label: ReactNode; count?: number; title?: string; disabled?: boolean };

type Props<V extends string> = {
  label: string;
  value: V;
  options: SegmentedOption<V>[];
  onChange: (value: V) => void;
  /** `tabs` (default) switches what is shown below; `radio` picks a setting's value; `toggle` is a set of pressed buttons next to a real tab list. */
  mode?: "tabs" | "radio" | "toggle";
  disabled?: boolean;
  className?: string;
};

/** Things that take turns in the same place. One look, 28px, arrow keys move. */
export function Segmented<V extends string>({ label, value, options, onChange, mode = "tabs", disabled, className }: Props<V>) {
  const ref = useRef<HTMLDivElement>(null);
  const onKeyDown = (e: KeyboardEvent) => {
    const step = e.key === "ArrowRight" ? 1 : e.key === "ArrowLeft" ? -1 : 0;
    if (!step) return;
    const live = options.filter((o) => !o.disabled);
    const next = live[(live.findIndex((o) => o.value === value) + step + live.length) % live.length];
    if (!next) return;
    e.preventDefault();
    onChange(next.value);
    ref.current?.querySelector<HTMLElement>(`[data-value="${CSS.escape(next.value)}"]`)?.focus();
  };
  const tabs = mode === "tabs";
  const radio = mode === "radio";
  return (
    <div ref={ref} className={[styles.segmented, className].filter(Boolean).join(" ")} role={tabs ? "tablist" : radio ? "radiogroup" : "group"} aria-label={label} onKeyDown={onKeyDown}>
      {options.map((o) => {
        const on = o.value === value;
        return (
          <button
            key={o.value}
            type="button"
            className={styles.segItem}
            data-value={o.value}
            role={tabs ? "tab" : radio ? "radio" : undefined}
            aria-selected={tabs ? on : undefined}
            aria-checked={radio ? on : undefined}
            aria-pressed={tabs || radio ? undefined : on}
            tabIndex={(tabs || radio) && !on && options.some((x) => x.value === value) ? -1 : 0}
            title={o.title}
            disabled={disabled || o.disabled}
            onClick={() => onChange(o.value)}
          >
            {o.label}
            {o.count !== undefined && <span className={styles.segCount}>{o.count}</span>}
          </button>
        );
      })}
    </div>
  );
}
