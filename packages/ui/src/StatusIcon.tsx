import type { KnotState } from "./Thread";
import styles from "./StatusIcon.module.css";

function pie(progress: number): string {
  const p = Math.min(Math.max(progress, 0), 0.999);
  const a = p * 2 * Math.PI;
  const x = 8 + 3.5 * Math.sin(a);
  const y = 8 - 3.5 * Math.cos(a);
  return `M8 8V4.5A3.5 3.5 0 ${p > 0.5 ? 1 : 0} 1 ${x.toFixed(2)} ${y.toFixed(2)}Z`;
}

/** Linear-style status glyph: a ring that fills as the feature moves through its stages. */
export function StatusIcon({ state, progress = 0, size = 14, label }: { state: KnotState; progress?: number; size?: number; label?: string }) {
  const a11y = label ? { role: "img", "aria-label": label } : { "aria-hidden": true as const };
  return (
    <svg width={size} height={size} viewBox="0 0 16 16" fill="none" className={`${styles.icon} ${styles[state]}`} {...a11y}>
      {state === "done" || state === "failed" ? (
        <>
          <circle cx="8" cy="8" r="6.5" fill="currentColor" />
          <path d={state === "done" ? "M5.3 8.2l1.8 1.8 3.6-3.9" : "M5.8 5.8l4.4 4.4M10.2 5.8l-4.4 4.4"} stroke="var(--tl-panel)" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" />
        </>
      ) : (
        <>
          <circle cx="8" cy="8" r="6" stroke="currentColor" strokeWidth="1.5" strokeDasharray={state === "waiting" || state === "skipped" ? "2.2 2" : undefined} />
          {progress > 0 && state !== "waiting" && state !== "skipped" && <path d={pie(progress)} fill="currentColor" />}
        </>
      )}
    </svg>
  );
}
