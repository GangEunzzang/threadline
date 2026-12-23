import type { NotionView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../../../shared/i18n";
import { ItemIcon, WorkspaceMark } from "../../../shared/notion";
import { notionTree, pathTo, type TreeNode } from "./notion";
import styles from "./Tree.module.css";

const text: Dict<"notion" | "collapse" | "expand" | "changed" | "pages" | "pagesOne" | "of"> = {
  en: { notion: "Notion", collapse: "Collapse {name}", expand: "Expand {name}", changed: "Differs from Notion", pages: "{n} pages", pagesOne: "1 page", of: "Notion · {name}" },
  ko: { notion: "Notion", collapse: "{name} 접기", expand: "{name} 펼치기", changed: "Notion과 달라요", pages: "문서 {n}개", pagesOne: "문서 1개", of: "Notion · {name}" },
};

const OPEN = "threadline.docs.notion.open";

function useOpen(store: string) {
  const [open, setOpen] = useState<Set<string>>(() => {
    try {
      return new Set(JSON.parse(localStorage.getItem(store) ?? "[]") as string[]);
    } catch {
      return new Set();
    }
  });
  const toggle = (key: string) => {
    const next = new Set(open);
    if (next.has(key)) next.delete(key);
    else next.add(key);
    localStorage.setItem(store, JSON.stringify([...next]));
    setOpen(next);
  };
  return { open, toggle };
}

function NodeIcon({ node }: { node: TreeNode }) {
  return <ItemIcon icon={node.icon} fallback={node.database ? "stack" : "docs"} />;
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
              <button className={styles.open} aria-current={on} title={n.title} onClick={() => (n.path ? onOpen(n.path) : n.database ? onDatabase(n.database) : toggle(n.key))}>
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

/** Pages read from another tool as that tool nests them, under the name of the place they come from, beside the repository's own docs. */
export function PageTree({ label, name, mark, tree, count, store, selected, database, reveal = 0, onOpen, onDatabase }: { label: string; name: string; mark: ReactNode; tree: TreeNode[]; count: number; store: string; selected: string | null; database: string | null; /** Goes up each time something asks to see this section: it opens and scrolls into view. */ reveal?: number; onOpen: (path: string) => void; onDatabase: (id: string) => void }) {
  const t = useT(text);
  const { open, toggle } = useOpen(store);
  const section = useRef<HTMLElement>(null);
  const [closed, setClosed] = useState(() => localStorage.getItem(`${store}.closed`) === "1");
  const fold = (to: boolean) => {
    localStorage.setItem(`${store}.closed`, to ? "1" : "0");
    setClosed(to);
  };
  const [revealed, setRevealed] = useState(reveal);
  if (reveal !== revealed) {
    setRevealed(reveal);
    fold(false);
  }
  useEffect(() => {
    if (reveal > 0) section.current?.scrollIntoView({ block: "start" });
  }, [reveal]);
  // The way down to the open page is always open; anything else opens and closes by hand, top level open to start with.
  const trail = useMemo(() => new Set(pathTo(tree, (n) => (n.path ? n.path === selected : !!n.database && n.database === database)) ?? []), [tree, selected, database]);
  const top = useMemo(() => new Set(tree.map((n) => n.key)), [tree]);
  const isOpen = (key: string) => trail.has(key) || (top.has(key) ? !open.has(key) : open.has(key));
  if (tree.length === 0) return null;
  return (
    <section ref={section} className={styles.section} aria-label={label}>
      <h2 className={styles.head}>
        <button className={styles.fold} aria-expanded={!closed} aria-label={t(closed ? "expand" : "collapse", { name })} title={name} onClick={() => fold(!closed)}>
          <span className={styles.foldMark} aria-hidden>
            <Icon name="chev" size={12} />
          </span>
          {mark}
          <span className={styles.workspace}>{name}</span>
          <span className={styles.count}>{t.plural(count, "pagesOne", "pages")}</span>
        </button>
      </h2>
      {!closed && (
        <ul className={styles.tree}>
          <Nodes nodes={tree} depth={0} selected={selected} database={database} onOpen={onOpen} onDatabase={onDatabase} isOpen={isOpen} toggle={toggle} />
        </ul>
      )}
    </section>
  );
}

/** The workspace's picked pages and databases as Notion nests them: workspace → pages → sub-pages. */
export function NotionTree({ view, selected, database, reveal, onOpen, onDatabase }: { view: NotionView; selected: string | null; database: string | null; reveal?: number; onOpen: (path: string) => void; onDatabase: (id: string) => void }) {
  const t = useT(text);
  const tree = useMemo(() => notionTree(view), [view]);
  return <PageTree label={t("notion")} name={view.connection.workspace ? t("of", { name: view.connection.workspace }) : t("notion")} reveal={reveal} mark={<WorkspaceMark name={view.connection.workspace} icon={view.connection.icon} small />} tree={tree} count={view.docs.length} store={OPEN} selected={selected} database={database} onOpen={onOpen} onDatabase={onDatabase} />;
}
