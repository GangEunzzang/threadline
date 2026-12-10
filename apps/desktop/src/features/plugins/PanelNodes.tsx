import type { UiNode } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import styles from "./Plugins.module.css";

const TONE = { normal: styles.text, muted: styles.textMuted, good: styles.textGood, bad: styles.textBad } as const;

/** Draws a plugin's panel from its declared nodes; nothing a plugin sends is run or rendered as markup. */
export function PanelNodes({ nodes, onCommand, busy }: { nodes: UiNode[]; onCommand: (command: string) => void; busy: boolean }) {
  const stats = (from: number) => {
    const run: Extract<UiNode, { type: "stat" }>[] = [];
    for (let i = from; i < nodes.length && nodes[i]?.type === "stat"; i++) run.push(nodes[i] as Extract<UiNode, { type: "stat" }>);
    return run;
  };
  return (
    <div className={styles.nodes}>
      {nodes.map((n, i) => {
        switch (n.type) {
          case "heading":
            return (
              <h3 key={i} className={styles.heading}>
                {n.text}
              </h3>
            );
          case "text":
            return (
              <p key={i} className={TONE[n.tone]}>
                {n.text}
              </p>
            );
          case "stat":
            if (nodes[i - 1]?.type === "stat") return null;
            return (
              <dl key={i} className={styles.stats}>
                {stats(i).map((s, j) => (
                  <div key={j} className={styles.stat}>
                    <dt className={styles.statLabel}>{s.label}</dt>
                    <dd className={styles.statValue}>{s.value}</dd>
                  </div>
                ))}
              </dl>
            );
          case "list":
            return (
              <ul key={i} className={styles.list}>
                {n.items.map((item, j) => (
                  <li key={j} className={styles.item}>
                    <span className={styles.itemText}>
                      <span className={styles.itemTitle}>{item.title}</span>
                      {item.meta && <span className={styles.itemMeta}>{item.meta}</span>}
                    </span>
                    {item.badge && <Badge>{item.badge}</Badge>}
                  </li>
                ))}
              </ul>
            );
          case "button":
            return (
              <div key={i}>
                <Button onClick={() => onCommand(n.command)} disabled={busy}>
                  {n.label}
                </Button>
              </div>
            );
          case "divider":
            return <hr key={i} className={styles.divider} />;
        }
      })}
    </div>
  );
}
