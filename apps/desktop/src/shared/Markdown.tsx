import { openUrl } from "@tauri-apps/plugin-opener";
import { useMemo } from "react";
import { withoutBlocks } from "./agentText";
import { useT, type Dict } from "./i18n";
import { ScrollX } from "./ui";
import { parseInline, parseMarkdown, type Inline } from "./parseMarkdown";
import styles from "./Markdown.module.css";

const text: Dict<"table"> = { en: { table: "Table" }, ko: { table: "표" } };

/** `links` is off where the text sits in a row or a button of its own: a link there shows its label. */
function Spans({ parts, links = false }: { parts: Inline[]; links?: boolean }) {
  return (
    <>
      {parts.map((p, i) =>
        p.kind === "link" ? (
          links && /^https?:\/\//i.test(p.href) ? (
            <a key={i} className={styles.link} href={p.href} title={p.href} onClick={(e) => (e.preventDefault(), void openUrl(p.href).catch(() => undefined))}>
              {p.text}
            </a>
          ) : (
            <span key={i} title={p.href}>{p.text}</span>
          )
        ) : p.kind === "code" ? <code key={i}>{p.text}</code> : p.kind === "strong" ? <strong key={i}>{p.text}</strong> : p.kind === "em" ? <em key={i}>{p.text}</em> : p.kind === "del" ? <del key={i}>{p.text}</del> : <span key={i}>{p.text}</span>,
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

/**
 * The one renderer for text an agent or a spec wrote. Use it wherever such text is shown; `plainText` where it must stay plain.
 * `reading` is for text people sit down to read, such as a spec or release notes; without it the text stays as compact as a chat.
 */
export function Markdown({ text: source, breaks, reading }: { text: string; breaks?: boolean; reading?: boolean }) {
  const t = useT(text);
  const blocks = useMemo(() => parseMarkdown(withoutBlocks(source), { breaks }), [source, breaks]);
  return (
    <div className={reading ? `${styles.md} ${styles.reading}` : styles.md} data-selectable data-breaks={breaks || undefined}>
      {blocks.map((b, i) => {
        switch (b.kind) {
          case "p":
            return <p key={i}><Spans links parts={b.inline} /></p>;
          case "h":
            return <h3 key={i} data-level={b.level}><Spans links parts={b.inline} /></h3>;
          case "hr":
            return <hr key={i} />;
          case "code":
            return <pre key={i}><code>{b.text}</code></pre>;
          case "table":
            return (
              <ScrollX key={i} className={styles.tableWrap} label={t("table")}>
                <table>
                  <thead>
                    <tr>
                      {b.head.map((c, j) => (
                        <th key={j}><Spans links parts={c} /></th>
                      ))}
                    </tr>
                  </thead>
                  <tbody>
                    {b.rows.map((r, j) => (
                      <tr key={j}>
                        {r.map((c, k) => (
                          <td key={k}><Spans links parts={c} /></td>
                        ))}
                      </tr>
                    ))}
                  </tbody>
                </table>
              </ScrollX>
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
                        <Spans links parts={it} />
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
