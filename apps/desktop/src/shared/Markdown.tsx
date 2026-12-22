import { useMemo } from "react";
import { withoutBlocks } from "./agentText";
import { parseMarkdown, type Inline } from "./parseMarkdown";
import styles from "./Markdown.module.css";

function Spans({ parts }: { parts: Inline[] }) {
  return (
    <>
      {parts.map((p, i) => (p.kind === "code" ? <code key={i}>{p.text}</code> : p.kind === "strong" ? <strong key={i}>{p.text}</strong> : <span key={i}>{p.text}</span>))}
    </>
  );
}

export function Markdown({ text }: { text: string }) {
  const blocks = useMemo(() => parseMarkdown(withoutBlocks(text)), [text]);
  return (
    <div className={styles.md} data-selectable>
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
                {b.items.map((it, j) => (
                  <li key={j} data-depth={b.depths[j] || undefined}><Spans parts={it} /></li>
                ))}
              </List>
            );
          }
        }
      })}
    </div>
  );
}
