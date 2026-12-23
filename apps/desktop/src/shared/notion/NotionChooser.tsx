import type { NotionSharedItem } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useId, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { useNotionActions, useNotionShared } from "./api";
import { ItemIcon } from "./ItemIcon";
import { pagesIn, partly, sharedTree, toggled, type SharedNode } from "./tree";
import styles from "./Notion.module.css";

const text: Dict<
  | "title" | "help" | "search" | "all" | "page" | "database" | "rows" | "rowsOne" | "expand" | "collapse" | "loading" | "empty" | "none" | "more" | "cancel"
  | "read" | "readOne" | "readNone" | "readDbs" | "starting" | "some"
> = {
  en: {
    title: "Choose what to read",
    help: "Only what you tick is read into Docs and shown to agents. Everything else stays in Notion. Unticking a page leaves out the pages under it.",
    search: "Search pages and databases",
    all: "Select all shared",
    page: "Page",
    database: "Database",
    rows: "Database · {n} rows",
    rowsOne: "Database · 1 row",
    expand: "Show the pages under {name}",
    collapse: "Hide the pages under {name}",
    loading: "Asking Notion what is shared…",
    empty: "Nothing is shared with the integration yet. In Notion: ••• → Connections → add it.",
    none: "Nothing matches “{q}”.",
    more: "Only the first 1,000 shared pages and databases are listed.",
    cancel: "Cancel",
    read: "Read {n} pages",
    readOne: "Read 1 page",
    readNone: "Read",
    readDbs: "Read what is ticked",
    starting: "Starting…",
    some: "Some of the pages under it are ticked",
  },
  ko: {
    title: "읽을 문서 고르기",
    help: "선택한 것만 문서 화면으로 읽고 에이전트에게 보여 줘요. 나머지는 Notion에만 있어요. 문서의 선택을 풀면 그 아래 문서도 빠져요.",
    search: "문서와 데이터베이스 검색",
    all: "공유된 것 모두 선택",
    page: "문서",
    database: "데이터베이스",
    rows: "데이터베이스 · 행 {n}개",
    rowsOne: "데이터베이스 · 행 1개",
    expand: "{name} 아래 문서 보기",
    collapse: "{name} 아래 문서 숨기기",
    loading: "Notion에 공유된 문서를 물어보는 중…",
    empty: "아직 통합과 공유된 문서가 없어요. Notion에서 ••• → 연결 → 통합 추가.",
    none: "“{q}”와(과) 맞는 것이 없어요.",
    more: "공유된 문서와 데이터베이스 중 처음 1,000개만 보여요.",
    cancel: "취소",
    read: "문서 {n}개 읽기",
    readOne: "문서 1개 읽기",
    readNone: "읽기",
    readDbs: "선택한 것 읽기",
    starting: "시작하는 중…",
    some: "아래 문서 중 일부만 선택됨",
  },
};

function Rows({ nodes, depth, ticked, open, onTick, onOpen }: { nodes: SharedNode[]; depth: number; ticked: ReadonlySet<string>; open: ReadonlySet<string>; onTick: (n: SharedNode) => void; onOpen: (id: string) => void }) {
  const t = useT(text);
  return (
    <>
      {nodes.map((n) => {
        const i = n.item;
        const on = ticked.has(i.id);
        const mixed = partly(ticked, n);
        const shown = n.children.length > 0 && open.has(i.id);
        return (
          <li key={i.id}>
            <div className={styles.treeRow} data-depth={Math.min(depth, 5)}>
              {n.children.length > 0 ? (
                <button type="button" className={styles.treeTwist} aria-expanded={shown} aria-label={t(shown ? "collapse" : "expand", { name: i.title })} onClick={() => onOpen(i.id)}>
                  <Icon name="chev" size={12} />
                </button>
              ) : (
                <span className={styles.treeTwist} aria-hidden />
              )}
              <button type="button" role="checkbox" aria-checked={mixed ? "mixed" : on} aria-label={i.title} title={mixed ? t("some") : undefined} className={styles.pick} onClick={() => onTick(n)}>
                <span className={styles.box}>{mixed ? <Icon name="minus" size={12} /> : on && <Icon name="check" size={12} />}</span>
                <span className={styles.treeIcon} aria-hidden>
                  <ItemIcon icon={i.icon} fallback={i.kind === "database" ? "stack" : "docs"} />
                </span>
                <span className={styles.pickTitle}>{i.title}</span>
                <span className={styles.kindTag}>{i.kind === "database" ? t.plural(i.rows, "rowsOne", "rows") : t("page")}</span>
              </button>
            </div>
            {shown && (
              <ul className={styles.picks}>
                <Rows nodes={n.children} depth={depth + 1} ticked={ticked} open={open} onTick={onTick} onOpen={onOpen} />
              </ul>
            )}
          </li>
        );
      })}
    </>
  );
}

/** Everything shared with the integration as Notion nests it, ticked as it is read now (all of it before the first read). Only what stays ticked is read. */
export function NotionChooser({ repo, onClose }: { repo: string; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const shared = useNotionShared(repo);
  const actions = useNotionActions(repo);
  const [query, setQuery] = useState("");
  const [ticked, setTicked] = useState<ReadonlySet<string> | null>(null);
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const items: NotionSharedItem[] = useMemo(() => shared.data?.items ?? [], [shared.data]);
  const tree = useMemo(() => sharedTree(items), [items]);
  const now = ticked ?? new Set(items.filter((i) => i.picked).map((i) => i.id));
  const q = query.trim().toLowerCase();
  const found = q ? items.filter((i) => i.title.toLowerCase().includes(q)).map((item) => ({ item, children: [] as SharedNode[] })) : tree;
  const node = (hit: SharedNode) => (q ? (sharedNode(tree, hit.item.id) ?? hit) : hit);
  const pages = pagesIn(items, now);
  const everything = items.length > 0 && now.size === items.length;
  return (
    <dialog ref={ref} className={styles.dialog} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {t("title")}
        </h2>
        <p className={styles.help}>{t("help")}</p>
      </div>
      <div className={styles.dialogBody}>
        <label className={styles.searchBox}>
          <Icon name="search" size={14} />
          <input className={styles.searchInput} type="search" autoFocus value={query} placeholder={t("search")} aria-label={t("search")} onChange={(e) => setQuery(e.target.value)} />
        </label>
        {shared.isPending && <p className={styles.empty}>{t("loading")}</p>}
        {shared.error && <Notice>{shared.error.message}</Notice>}
        {shared.data?.issue && <Notice>{shared.data.issue.message}</Notice>}
        {shared.data && !shared.data.issue && items.length === 0 && <p className={styles.empty}>{t("empty")}</p>}
        {items.length > 0 && !q && (
          <div className={styles.treeRow}>
            <button type="button" role="checkbox" aria-checked={everything ? true : now.size > 0 ? "mixed" : false} className={`${styles.pick} ${styles.pickAll}`} onClick={() => setTicked(everything ? new Set() : new Set(items.map((i) => i.id)))}>
              <span className={styles.box}>{everything ? <Icon name="check" size={12} /> : now.size > 0 && <Icon name="minus" size={12} />}</span>
              <span className={styles.pickTitle}>{t("all")}</span>
            </button>
          </div>
        )}
        {q && found.length === 0 && items.length > 0 && <p className={styles.empty}>{t("none", { q: query.trim() })}</p>}
        <ul className={styles.picks} role="group" aria-label={t("title")}>
          <Rows nodes={found} depth={0} ticked={now} open={open} onTick={(n) => setTicked(toggled(now, node(n)))} onOpen={(i) => setOpen(new Set(open.has(i) ? [...open].filter((x) => x !== i) : [...open, i]))} />
        </ul>
        {shared.data?.more && <p className={styles.help}>{t("more")}</p>}
        {actions.pick.error && <Notice onDismiss={() => actions.pick.reset()}>{actions.pick.error.message}</Notice>}
      </div>
      <div className={styles.dialogFoot}>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={now.size === 0 || actions.pick.isPending} onClick={() => actions.pick.mutate([...now], { onSuccess: () => ref.current?.close() })}>
          {actions.pick.isPending ? t("starting") : now.size === 0 ? t("readNone") : pages === 0 ? t("readDbs") : t.plural(pages, "readOne", "read")}
        </Button>
      </div>
    </dialog>
  );
}

function sharedNode(nodes: SharedNode[], id: string): SharedNode | null {
  for (const n of nodes) {
    if (n.item.id === id) return n;
    const hit = sharedNode(n.children, id);
    if (hit) return hit;
  }
  return null;
}
