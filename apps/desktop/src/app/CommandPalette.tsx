import { useEffect, useMemo, useRef, useState } from "react";
import styles from "./CommandPalette.module.css";
import { filterCommands, type Command } from "./palette";

export function CommandPalette({ commands, onClose }: { commands: Command[]; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const results = useMemo(() => filterCommands(commands, query).slice(0, 30), [commands, query]);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  const run = (c: Command | undefined) => {
    if (!c) return;
    onClose();
    c.run();
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-label="Command palette">
      <input
        className={styles.input}
        autoFocus
        autoComplete="off"
        autoCorrect="off"
        spellCheck={false}
        placeholder="Jump to a feature, page or action…"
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
        aria-label="Search commands"
        role="combobox"
        aria-expanded="true"
        aria-controls="palette-list"
        aria-activedescendant={results[index] ? `cmd-${results[index].id}` : undefined}
      />
      <ul id="palette-list" className={styles.list} role="listbox">
        {results.length === 0 && <li className={styles.none}>Nothing matches “{query}”.</li>}
        {results.map((c, i) => {
          const header = results[i - 1]?.group !== c.group ? c.group : null;
          return (
            <li key={c.id} role="presentation">
              {header && <span className={styles.group}>{header}</span>}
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
        <span>↑↓ to move</span>
        <span>Enter to open</span>
        <span>Esc to close</span>
      </div>
    </dialog>
  );
}
