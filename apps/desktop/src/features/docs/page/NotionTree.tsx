import type { NotionView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useMemo, useState } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { WorkspaceMark } from "../../../shared/notion";
import { isImageIcon, notionTree, pathTo, type TreeNode } from "./notion";
import styles from "./Tree.module.css";

const text: Dict<"notion" | "collapse" | "expand" | "changed" | "pages" | "pagesOne"> = {
  en: { notion: "Notion", collapse: "Collapse {name}", expand: "Expand {name}", changed: "Differs from Notion", pages: "{n} pages", pagesOne: "1 page" },
  ko: { notion: "Notion", collapse: "{name} 접기", expand: "{name} 펼치기", changed: "Notion과 달라요", pages: "문서 {n}개", pagesOne: "문서 1개" },
};

const OPEN = "threadline.docs.notion.open";

function useOpen() {
  const [open, setOpen] = useState<Set<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem(OPEN) ?? "[]") as string[]);
    } catch {
      return new Set();
    }
  });
  const toggle = (key: string) => {
    const next = new Set(open);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    localStorage.setItem(OPEN, JSON.stringify([...next]));
    setOpen(next);
  };
  return { open, toggle };
}

function NodeIcon({ node }: { node: TreeNode }) {
  if (node.icon && isImageIcon(node.icon)) return <img className={styles.iconImg} src={node.icon} alt="" width={14} height={14} />;
  if (node.icon) return <span className={styles.emoji}>{node.icon}</span>;
  return <Icon name={node.database ? "stack" : "docs"} size={14} />;
}

function Nodes({ nodes, depth, selected, database, onOpen, onDatabase, isOpen, toggle }: { nodes: TreeNode[]; depth: number; selected: string | null; database: string | null; onOpen: (path: string) => void; onDatabase: (id: string) => void; isOpen: (key: string) => boolean; toggle: (key: string) => void }) {
  const t = useT(text);
  return (
    <>
      {nodes.map((n) => {
        const on = n.path ? selected === n.path : database === n.database;
        const open = n.children.length > 0 && isOpen(n.key);
        return (
          <li key={n.key}>
            <div className={`${styles.row} ${on ? styles.on : ""}`} data-depth={Math.min(depth, 6)}>
              {n.children.length > 0 ? (
                <button className={styles.twist} aria-expanded={open} aria-label={t(open ? "collapse" : "expand", { name: n.title })} onClick={() => toggle(n.key)}>
                  <Icon name="chev" size={12} />
                </button>
              ) : (
                <span className={styles.twistGap} aria-hidden />
              )}
              <button className={styles.open} aria-current={on} title={n.title} onClick={() => (n.path ? onOpen(n.path) : n.database && onDatabase(n.database))}>
                <span className={styles.icon} aria-hidden>
                  <NodeIcon node={n} />
                </span>
                <span className={styles.title}>{n.title}</span>
                {n.changed && (
                  <span className={styles.changed} title={t("changed")}>
                    <span className={styles.srOnly}>{t("changed")}</span>
                  </span>
                )}
              </button>
            </div>
            {open && (
              <ul>
                <Nodes nodes={n.children} depth={depth + 1} selected={selected} database={database} onOpen={onOpen} onDatabase={onDatabase} isOpen={isOpen} toggle={toggle} />
              </ul>
            )}
          </li>
        );
      })}
    </>
  );
}

/** The workspace's picked pages and databases as Notion nests them: workspace → pages → sub-pages, beside the repository's own docs. */
export function NotionTree({ view, selected, database, onOpen, onDatabase }: { view: NotionView; selected: string | null; database: string | null; onOpen: (path: string) => void; onDatabase: (id: string) => void }) {
  const t = useT(text);
  const tree = useMemo(() => notionTree(view), [view]);
  const { open, toggle } = useOpen();
  // The way down to the open page is always open; anything else opens and closes by hand, top level open to start with.
  const trail = useMemo(() => new Set(pathTo(tree, (n) => (n.path ? n.path === selected : n.database === database)) ?? []), [tree, selected, database]);
  const top = useMemo(() => new Set(tree.map((n) => n.key)), [tree]);
  const isOpen = (key: string) => trail.has(key) || (top.has(key) ? !open.has(key) : open.has(key));
  if (tree.length === 0) return null;
  const workspace = view.connection.workspace || t("notion");
  return (
    <section className={styles.section} aria-label={t("notion")}>
      <h2 className={styles.head}>
        <WorkspaceMark name={view.connection.workspace} icon={view.connection.icon} small />
        <span className={styles.workspace}>{workspace}</span>
        <span className={styles.count}>{t.plural(view.docs.length, "pagesOne", "pages")}</span>
      </h2>
      <ul className={styles.tree}>
        <Nodes nodes={tree} depth={0} selected={selected} database={database} onOpen={onOpen} onDatabase={onDatabase} isOpen={isOpen} toggle={toggle} />
      </ul>
    </section>
  );
}
