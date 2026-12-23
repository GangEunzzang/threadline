import { Button, Kbd } from "@threadline/ui";
import { useT, type Dict } from "../shared/i18n";
import { bindingOf, COMMANDS, keyCaps, useKeymap, type Scope } from "../shared/keymap";
import { commandText } from "../shared/keymapText";
import { useRoute } from "../shared/route";
import { Dialog } from "../shared/ui";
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
  return (
    <Dialog
      title={t("title")}
      onClose={onClose}
      footer={
        <>
          <Button
            kind="ghost"
            onClick={() => {
              onClose();
              go({ name: "shortcuts" });
            }}
          >
            {t("change")}
          </Button>
          <Button onClick={onClose}>{t("done")}</Button>
        </>
      }
    >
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
    </Dialog>
  );
}
