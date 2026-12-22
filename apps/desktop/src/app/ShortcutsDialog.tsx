import { Kbd } from "@threadline/ui";
import { useEffect, useRef } from "react";
import { useT, type Dict } from "../shared/i18n";
import { bindingOf, COMMANDS, keyCaps, useKeymap, type Scope } from "../shared/keymap";
import { commandText } from "../shared/keymapText";
import { useRoute } from "../shared/route";
import styles from "./ShortcutsDialog.module.css";

const text: Dict<"title" | "done" | "change"> = {
  en: { title: "Keyboard shortcuts", done: "Done", change: "Change shortcuts" },
  ko: { title: "키보드 단축키", done: "완료", change: "단축키 바꾸기" },
};

const SCOPES: Scope[] = ["global", "feature", "review", "designStep", "design", "replay", "terminal", "files", "composer", "commit", "map", "packs", "issues", "gate"];

export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
  const t = useT(text);
  const c = useT(commandText);
  const overrides = useKeymap((s) => s.overrides);
  const go = useRoute((s) => s.go);
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby="shortcuts-title">
      <h2 id="shortcuts-title" className={styles.title}>
        {t("title")}
      </h2>
      <div className={styles.body}>
        {SCOPES.map((scope) => (
          <section key={scope} className={styles.group}>
            <h3 className={styles.groupTitle}>{c(scope)}</h3>
            <dl className={styles.list}>
              {COMMANDS.filter((cmd) => cmd.scope === scope).map((cmd) => {
                const keys = bindingOf(cmd.id, overrides);
                return (
                  <div key={cmd.id} className={styles.row}>
                    <dt>{c(cmd.id)}</dt>
                    <dd>{keys ? keyCaps(keys).map((k, i) => <Kbd key={i}>{k}</Kbd>) : <span className={styles.off}>—</span>}</dd>
                  </div>
                );
              })}
            </dl>
          </section>
        ))}
      </div>
      <form method="dialog" className={styles.foot}>
        <button
          type="button"
          className={styles.link}
          onClick={() => {
            ref.current?.close();
            go({ name: "shortcuts" });
          }}
        >
          {t("change")}
        </button>
        <button className={styles.done} autoFocus>
          {t("done")}
        </button>
      </form>
    </dialog>
  );
}
