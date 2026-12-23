import type { Table } from "@threadline/api-client";
import { useT } from "../../../shared/i18n";
import { domainText } from "./domainText";
import styles from "./Domains.module.css";
import { BOW, diagram, NODE_H } from "./model";

/** The domain's tables and what they point at, as boxes and lines. */
export function Relations({ tables }: { tables: Table[] }) {
  const t = useT(domainText);
  const d = diagram(tables);
  if (d.edges.length === 0) return null;
  const pad = 8;
  return (
    <figure className={styles.diagram}>
      <figcaption className={styles.label}>{t("relations")}</figcaption>
      <div className={styles.diagramScroll}>
        <svg width={d.width + pad * 2} height={d.height + pad * 2} viewBox={`${-pad} ${-pad} ${d.width + pad * 2} ${d.height + pad * 2}`} role="img" aria-label={t("relations")}>
          {d.edges.map((e, i) => {
            const back = e.x2 <= e.x1;
            const bend = back ? BOW : (e.x2 - e.x1) / 2;
            const path = back ? `M ${e.x1} ${e.y1} C ${e.x1 - bend} ${e.y1}, ${e.x2 - bend} ${e.y2}, ${e.x2} ${e.y2}` : `M ${e.x1} ${e.y1} C ${e.x1 + bend} ${e.y1}, ${e.x2 - bend} ${e.y2}, ${e.x2} ${e.y2}`;
            return <path key={i} d={path} className={styles.edge} data-kind={e.kind} />;
          })}
          {d.nodes.map((n) => (
            <g key={`${n.own}-${n.name}`}>
              <rect x={n.x} y={n.y} width={n.w} height={NODE_H} rx={6} className={n.own ? styles.node : styles.nodeOut} />
              <text x={n.x + 10} y={n.y + NODE_H / 2 + 4} className={styles.nodeText}>
                {n.name}
              </text>
            </g>
          ))}
        </svg>
      </div>
      {d.more + d.unrelated > 0 && <p className={styles.muted}>{[d.more > 0 && t("relationsMore", { n: d.more }), d.unrelated > 0 && t("unrelated", { n: d.unrelated })].filter(Boolean).join(" ")}</p>}
    </figure>
  );
}
