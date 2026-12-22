import { call, type NotionItem, type NotionPlace } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT, type Dict } from "../i18n";
import { useNotionSearch } from "./api";
import styles from "./Notion.module.css";

const text: Dict<"search" | "page" | "database" | "row" | "empty" | "none" | "more" | "cancel" | "add" | "addOne" | "choose" | "loading" | "shareHelp" | "picked"> = {
  en: {
    search: "Search pages and databases",
    page: "Page",
    database: "Database",
    row: "Database row",
    empty: "Nothing is shared with the integration yet.",
    none: "Nothing matches “{q}”.",
    more: "Show more",
    cancel: "Cancel",
    add: "Add {n}",
    addOne: "Add 1",
    choose: "Choose",
    loading: "Asking Notion…",
    shareHelp: "Only what is shared with the integration shows here. In Notion: ••• → Connections → add it.",
    picked: "Already added",
  },
  ko: {
    search: "문서와 데이터베이스 검색",
    page: "문서",
    database: "데이터베이스",
    row: "데이터베이스 행",
    empty: "아직 통합과 공유된 문서가 없어요.",
    none: "“{q}”와 맞는 것이 없어요.",
    more: "더 보기",
    cancel: "취소",
    add: "{n}개 추가",
    addOne: "1개 추가",
    choose: "선택",
    loading: "Notion에 물어보는 중…",
    shareHelp: "통합과 공유된 것만 보여요. Notion에서 ••• → 연결 → 통합 추가.",
    picked: "이미 추가됨",
  },
};

const place = (i: NotionItem): NotionPlace => ({ id: i.id, kind: i.kind, title: i.title, url: i.url });

/** A list of what the integration can see, with search. `multiple` picks several sources; otherwise one destination. */
export function NotionPicker({ title, multiple, taken = [], onPick, onClose }: { title: string; multiple?: boolean; taken?: string[]; onPick: (places: NotionPlace[]) => void; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const [query, setQuery] = useState("");
  const [asked, setAsked] = useState("");
  const [picked, setPicked] = useState<NotionPlace[]>([]);
  const [extra, setExtra] = useState<{ of: string; items: NotionItem[]; next: string | null | undefined }>({ of: "", items: [], next: undefined });
  const found = useNotionSearch(asked, true);
  const added = extra.of === asked ? extra : { of: asked, items: [], next: undefined };
  const next = added.next === undefined ? (found.data?.next ?? null) : added.next;
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  useEffect(() => {
    const timer = window.setTimeout(() => setAsked(query.trim()), 200);
    return () => window.clearTimeout(timer);
  }, [query]);
  const items = [...(found.data?.items ?? []), ...added.items];
  const more = async () => {
    if (!next) return;
    const page = await call("notion.search", { query: asked, cursor: next });
    setExtra({ of: asked, items: [...added.items, ...page.items], next: page.next });
  };
  const toggle = (i: NotionItem) => {
    if (!multiple) return setPicked([place(i)]);
    setPicked(picked.some((p) => p.id === i.id) ? picked.filter((p) => p.id !== i.id) : [...picked, place(i)]);
  };
  return (
    <dialog ref={ref} className={styles.dialog} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {title}
        </h2>
        <p className={styles.help}>{t("shareHelp")}</p>
      </div>
      <div className={styles.dialogBody}>
        <label className={styles.searchBox}>
          <Icon name="search" size={14} />
          <input className={styles.searchInput} type="search" autoFocus value={query} placeholder={t("search")} aria-label={t("search")} onChange={(e) => setQuery(e.target.value)} />
        </label>
        {found.isPending && <p className={styles.empty}>{t("loading")}</p>}
        {found.data?.issue && <p className={styles.empty}>{found.data.issue.message}</p>}
        {found.data && !found.data.issue && items.length === 0 && <p className={styles.empty}>{asked ? t("none", { q: asked }) : t("empty")}</p>}
        <ul className={styles.picks} role={multiple ? "group" : "radiogroup"} aria-label={title}>
          {items.map((i) => {
            const used = taken.includes(i.id);
            const on = picked.some((p) => p.id === i.id);
            return (
              <li key={i.id}>
                <button type="button" role={multiple ? "checkbox" : "radio"} aria-checked={on || used} disabled={used} className={styles.pick} onClick={() => toggle(i)}>
                  <span className={styles.box}>{(on || used) && <Icon name="check" size={12} />}</span>
                  <Icon name={i.kind === "database" ? "stack" : "docs"} size={14} />
                  <span className={styles.pickText}>
                    <span className={styles.pickTitle}>{i.title}</span>
                    <span className={styles.pickMeta}>{used ? t("picked") : i.kind === "database" ? t("database") : i.within ? t("row") : t("page")}</span>
                  </span>
                </button>
              </li>
            );
          })}
        </ul>
        {next && (
          <button className={styles.textLink} onClick={() => void more()}>
            {t("more")}
          </button>
        )}
      </div>
      <div className={styles.dialogFoot}>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          disabled={picked.length === 0}
          onClick={() => {
            onPick(picked);
            ref.current?.close();
          }}
        >
          {multiple ? t.plural(picked.length || 1, "addOne", "add") : t("choose")}
        </Button>
      </div>
    </dialog>
  );
}
