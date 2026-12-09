import styles from "./Settings.module.css";

export function Toggle({ on, onChange, label, disabled }: { on: boolean; onChange: (v: boolean) => void; label: string; disabled?: boolean }) {
  return <button role="switch" aria-checked={on} aria-label={label} className={on ? styles.switchOn : styles.switch} disabled={disabled} onClick={() => onChange(!on)} />;
}
