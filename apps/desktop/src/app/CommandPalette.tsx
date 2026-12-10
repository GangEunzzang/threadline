import { useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../shared/i18n";
import styles from "./CommandPalette.module.css";
import { filterCommands, type Command } from "./palette";

const text: Dict<"palette" | "placeholder" | "jumpPlaceholder" | "search" | "none" | "move" | "open" | "close" | "Features" | "Go to" | "Actions"> = {
  en: {
    palette: "Command palette",
    placeholder: "Jump to a feature, page or action…",
    jumpPlaceholder: "Jump to a feature…",
    search: "Search commands",
    none: "Nothing matches “{query}”.",
    move: "↑↓ to move",
    open: "Enter to open",
    close: "Esc to close",
    Features: "Features",
    "Go to": "Go to",
    Actions: "Actions",
  },
  ko: {
    palette: "명령 팔레트",
    placeholder: "기능, 화면, 동작으로 바로 가기…",
    jumpPlaceholder: "기능으로 바로 가기…",
    search: "명령 검색",
    none: "“{query}”와 맞는 항목이 없어요.",
    move: "↑↓ 이동",
    open: "Enter 열기",
    close: "Esc 닫기",
    Features: "기능",
    "Go to": "이동",
    Actions: "동작",
  },
};

export function CommandPalette({ commands, only, onClose }: { commands: Command[]; only?: Command["group"]; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const results = useMemo(() => filterCommands(only ? commands.filter((c) => c.group === only) : commands, query).slice(0, 30), [commands, only, query]);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  const run = (c: Command | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-label={t("palette")}>
      <input
        className={styles.input}
        autoFocus
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        placeholder={only ? t("jumpPlaceholder") : t("placeholder")}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setIndex(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown") {
            e.preventDefault();
            setIndex((i) => Math.min(i + 1, results.length - 1));
          } else if (e.key === "ArrowUp") {
            e.preventDefault();
            setIndex((i) => Math.max(i - 1, 0));
          } else if (e.key === "Enter" && !e.nativeEvent.isComposing) {
            e.preventDefault();
            run(results[index]);
          }
        }}
        aria-label={t("search")}
        role="combobox"
        aria-expanded="true"
        aria-controls="palette-list"
        aria-activedescendant={results[index] ? `cmd-${results[index].id}` : undefined}
      />
      <ul id="palette-list" className={styles.list} role="listbox">
        {results.length === 0 && <li className={styles.none}>{t("none", { query })}</li>}
        {results.map((c, i) => {
          const header = results[i - 1]?.group !== c.group ? c.group : null;
          return (
            <li key={c.id} role="presentation">
              {header && <span className={styles.group}>{t(header)}</span>}
              <button
                id={`cmd-${c.id}`}
                role="option"
                aria-selected={i === index}
                className={i === index ? styles.itemOn : styles.item}
                onMouseMove={() => setIndex(i)}
                onClick={() => run(c)}
              >
                <span className={styles.label}>{c.label}</span>
                {c.hint && <span className={styles.hint}>{c.hint}</span>}
              </button>
            </li>
          );
        })}
      </ul>
      <div className={styles.foot}>
        <span>{t("move")}</span>
        <span>{t("open")}</span>
        <span>{t("close")}</span>
      </div>
    </dialog>
  );
}
