import type { LinearLabel, LinearPerson, LinearState, LinearStateKind } from "@threadline/api-client";
import { useState } from "react";
import styles from "./Linear.module.css";
import { initials, safeColor } from "./model";

/** Hands a colour from Linear to CSS as `--c`; the stylesheet mixes it with the theme. */
export function tint(color: string | undefined) {
  const c = safeColor(color);
  return (el: HTMLElement | SVGElement | null) => {
    if (el && c) el.style.setProperty("--c", c);
  };
}

function pie(progress: number): string {
  const p = Math.min(Math.max(progress, 0.05), 0.95);
  const a = p * 2 * Math.PI;
  return `M8 8V4.6A3.4 3.4 0 ${p > 0.5 ? 1 : 0} 1 ${(8 + 3.4 * Math.sin(a)).toFixed(2)} ${(8 - 3.4 * Math.cos(a)).toFixed(2)}Z`;
}

/** How far through its team's started statuses a state is: In Progress half, In Review three quarters. */
export function progressOf(state: Pick<LinearState, "id" | "kind">, all: LinearState[]): number {
  const started = all.filter((s) => s.kind === "started");
  const at = started.findIndex((s) => s.id === state.id);
  return at < 0 ? 0.5 : (at + 1) / (started.length + 1);
}

/** Linear's status glyph: dashed for backlog, a ring for todo, a pie while started, filled when closed. */
export function StateIcon({ kind, color, progress = 0.5, size = 14, label }: { kind: LinearStateKind; color?: string; progress?: number; size?: number; label?: string }) {
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": true as const };
  const tinted = kind === "started" || kind === "completed" || kind === "triage";
  return (
    <svg ref={tint(tinted ? color : undefined)} width={size} height={size} viewBox="0 0 16 16" fill="none" className={tinted ? styles.stateTinted : styles.state} data-kind={kind} {...a11y}>
      {kind === "completed" || kind === "canceled" ? (
        <>
          <circle cx="8" cy="8" r="6.5" fill="currentColor" />
          <path d={kind === "completed" ? "M5.3 8.2l1.8 1.8 3.6-3.9" : "M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2"} stroke="var(--tl-panel)" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </>
      ) : (
        <>
          <circle cx="8" cy="8" r="6" stroke="currentColor" strokeWidth="1.5" strokeDasharray={kind === "backlog" ? "1.6 2.2" : undefined} strokeLinecap="round" />
          {kind === "started" && <path d={pie(progress)} fill="currentColor" />}
          {kind === "triage" && <path d="M5.5 8h5M9 6.3 10.7 8 9 9.7M7 6.3 5.3 8 7 9.7" stroke="currentColor" strokeWidth="1.3" strokeLinecap="round" strokeLinejoin="round" />}
        </>
      )}
    </svg>
  );
}

/** Linear's priority glyph: bars for low to high, a filled mark for urgent, dashes for none. */
export function PriorityIcon({ priority, size = 14, label }: { priority: number; size?: number; label?: string }) {
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": true as const };
  const bars = priority === 2 ? 3 : priority === 3 ? 2 : priority === 4 ? 1 : 0;
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" className={priority === 0 ? styles.priorityNone : styles.priority} data-priority={priority} {...a11y}>
      {priority === 1 ? (
        <>
          <rect x="1.5" y="1.5" width="13" height="13" rx="3.5" fill="currentColor" />
          <path d="M8 4.6v4.2M8 11.2v.2" stroke="var(--tl-panel)" strokeWidth="1.7" strokeLinecap="round" />
        </>
      ) : priority === 0 ? (
        [2, 6.5, 11].map((x) => <rect key={x} x={x} y="7.2" width="3" height="1.6" rx="0.8" fill="currentColor" />)
      ) : (
        [0, 1, 2].map((n) => <rect key={n} x={2 + n * 4.5} y={10 - n * 3} width="3" height={4 + n * 3} rx="1" fill="currentColor" opacity={n < bars ? 1 : 0.28} />)
      )}
    </svg>
  );
}

export function Avatar({ person, size = 18, label }: { person: LinearPerson | undefined; size?: 18 | 22; label?: string }) {
  const [broken, setBroken] = useState(false);
  const cls = `${size === 22 ? styles.avatarLg : styles.avatar} ${person ? "" : styles.avatarNone}`;
  if (person?.avatar && !broken) return <img className={cls} src={person.avatar} alt={label ?? person.name} title={person.name} onError={() => setBroken(true)} />;
  return (
    <span className={cls} title={person?.name ?? label} role="img" aria-label={label ?? person?.name}>
      {person ? initials(person.name) : ""}
    </span>
  );
}

export function LabelChip({ label, bare }: { label: LinearLabel; bare?: boolean }) {
  return (
    <span className={bare ? `${styles.label} ${styles.labelBare}` : styles.label} title={label.name}>
      <span ref={tint(label.color)} className={styles.labelDot} aria-hidden />
      <span className={styles.labelText}>{label.name}</span>
    </span>
  );
}

export function Dot({ color }: { color: string | undefined }) {
  return <span ref={tint(color)} className={styles.labelDot} aria-hidden />;
}
