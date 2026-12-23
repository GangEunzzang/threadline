import { useMemo } from "react";
import { withoutBlocks } from "./agentText";
import { parseInline, parseMarkdown, type Inline } from "./parseMarkdown";
import styles from "./Markdown.module.css";

function Spans({ parts }: { parts: Inline[] }) {
  return (
    <>
      {parts.map((p, i) =>
        p.kind === "code" ? <code key={i}>{p.text}</code> : p.kind === "strong" ? <strong key={i}>{p.text}</strong> : p.kind === "em" ? <em key={i}>{p.text}</em> : p.kind === "del" ? <del key={i}>{p.text}</del> : <span key={i}>{p.text}</span>,
      )}
    </>
  );
}

/** One line of agent or spec text inside a row, a title or a chip: code, bold and emphasis, never the raw marks. */
export function InlineMarkdown({ text, className }: { text: string; className?: string }) {
  const parts = useMemo(() => parseInline(text.replace(/\s*\n\s*/g, " ")), [text]);
  return (
    <span className={className ? `${styles.inline} ${className}` : styles.inline}>
      <Spans parts={parts} />
    </span>
  );
}

/** The one renderer for text an agent or a spec wrote. Use it wherever such text is shown; `plainText` where it must stay plain. */
export function Markdown({ text, breaks }: { text: string; breaks?: boolean }) {
  const blocks = useMemo(() => parseMarkdown(withoutBlocks(text), { breaks }), [text, breaks]);
  return (
    <div className={styles.md} data-selectable data-breaks={breaks || undefined}>
      {blocks.map((b, i) => {
        switch (b.kind) {
          case "p":
            return <p key={i}><Spans parts={b.inline} /></p>;
          case "h":
            return <h3 key={i}><Spans parts={b.inline} /></h3>;
          case "hr":
            return <hr key={i} />;
          case "code":
            return <pre key={i}><code>{b.text}</code></pre>;
          case "table":
            return (
              <div key={i} className={styles.tableWrap}>
                <table>
                  <thead>
                    <tr>
                      {b.head.map((c, j) => (
                        <th key={j}><Spans parts={c} /></th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {b.rows.map((r, j) => (
                      <tr key={j}>
                        {r.map((c, k) => (
                          <td key={k}><Spans parts={c} /></td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </div>
            );
          case "ul":
          case "ol": {
            const List = b.kind;
            return (
              <List key={i}>
                {b.items.map((it, j) => {
                  const task = b.tasks[j];
                  const mark = b.marks[j];
                  return (
                    <li key={j} data-depth={b.depths[j] || undefined} data-mark={task != null ? "task" : mark != null ? "number" : "bullet"}>
                      <span className={styles.mark} aria-hidden={task == null}>
                        {task != null ? <input type="checkbox" checked={task} readOnly disabled /> : mark != null ? `${mark}.` : "•"}
                      </span>
                      <span className={styles.item}>
                        <Spans parts={it} />
                      </span>
                    </li>
                  );
                })}
              </List>
            );
          }
        }
      })}
    </div>
  );
}
