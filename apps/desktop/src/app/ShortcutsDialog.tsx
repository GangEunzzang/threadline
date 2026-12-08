import { Kbd } from "@threadline/ui";
import { useEffect, useRef } from "react";
import styles from "./ShortcutsDialog.module.css";

const SHORTCUTS: [string, string[]][] = [
  ["Jump to anything", ["⌘", "K"]],
  ["New feature", ["⌘", "N"]],
  ["All features", ["⌘", "1"]],
  ["Go back", ["⌘", "["]],
  ["Open a repository", ["⌘", "O"]],
  ["Send a message", ["Enter"]],
  ["New line in a message", ["Shift", "Enter"]],
  ["Start a spec", ["⌘", "Enter"]],
  ["Show this list", ["⌘", "/"]],
];

export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby="shortcuts-title">
      <h2 id="shortcuts-title" className={styles.title}>
        Keyboard shortcuts
      </h2>
      <dl className={styles.list}>
        {SHORTCUTS.map(([label, keys]) => (
          <div key={label} className={styles.row}>
            <dt>{label}</dt>
            <dd>
              {keys.map((k) => (
                <Kbd key={k}>{k}</Kbd>
              ))}
            </dd>
          </div>
        ))}
      </dl>
      <form method="dialog" className={styles.foot}>
        <button className={styles.done}>Done</button>
      </form>
    </dialog>
  );
}
