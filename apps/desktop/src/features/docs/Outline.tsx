import { Icon } from "@threadline/ui";
import { useEffect, useRef, useState, useSyncExternalStore, type RefObject } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { longDocHeadings, type DocHeading } from "./DocMarkdown";
import styles from "./Outline.module.css";

const text: Dict<"onThisPage" | "earlier" | "later"> = {
  en: { onThisPage: "On this page", earlier: "{n} earlier", later: "{n} more" },
  ko: { onThisPage: "이 문서의 목차", earlier: "앞에 {n}개 더", later: "뒤에 {n}개 더" },
};

const HEADINGS = "h1, h2, h3, h4, h5, h6";
/** A heading counts as reached once it is this close to the top of the pane; a jump leaves it above that line. */
const REACHED = 140;
const FROM = 3;
const ALL_LEVELS_UP_TO = 150;
const WINDOW = 60;

type Entry = DocHeading & { el?: Element };

/** Inside something with headings of its own, such as a database or a card between the doc's paragraphs. */
const apart = (el: Element, body: Element) => {
  const box = el.closest("[role='region'], section");
  return !!box && body.contains(box);
};

/** The headings on screen, in order: what a short doc, a Notion or Confluence page and the open editor all have in common. */
function read(body: Element): Entry[] {
  return Array.from(body.querySelectorAll<HTMLElement>(HEADINGS))
    .filter((el) => el.offsetParent !== null && !apart(el, body))
    .map((el, i) => ({ id: el.id || `at-${i}`, level: Number(el.tagName[1]), text: (el.textContent ?? "").replace(/\s+/g, " ").trim(), el }))
    .filter((h) => h.text !== "");
}

const same = (a: Entry[], b: Entry[]) => a.length === b.length && a.every((h, i) => h.id === b[i]?.id && h.text === b[i]?.text && h.level === b[i]?.level);

/** The outline without the doc's own title, two levels deep, or three when two are too few; a doc with very many headings keeps its top level only. */
export function outlineRows(all: DocHeading[]): (DocHeading & { depth: number })[] {
  const list = all[0]?.level === 1 && all.filter((h) => h.level === 1).length === 1 ? all.slice(1) : all;
  const deepest = [...new Set(list.map((h) => h.level))].sort((a, b) => a - b).slice(0, 3);
  const levels = list.filter((h) => deepest.slice(0, 2).includes(h.level)).length >= FROM ? deepest.slice(0, 2) : deepest;
  const rows = list.filter((h) => levels.includes(h.level)).map((h) => ({ ...h, depth: levels.indexOf(h.level) }));
  const kept = rows.length > ALL_LEVELS_UP_TO ? rows.filter((h) => h.depth === 0) : rows;
  return kept.length >= FROM ? kept : [];
}

type Row = DocHeading & { depth: number };
type State = { rows: Row[]; active: string | null };

/** The outline of the doc on screen, kept outside the screen's own state: passing a heading draws the outline again and nothing else. */
export function createOutline() {
  let state: State = { rows: [], active: null };
  let picked: string | null = null;
  let mounted: Entry[] = [];
  const listeners = new Set<() => void>();
  const set = (rows: Row[], active: string | null) => {
    if (rows === state.rows && active === state.active) return;
    state = { rows, active };
    for (const f of listeners) f();
  };
  return {
    get: () => state,
    subscribe: (f: () => void) => {
      listeners.add(f);
      return () => void listeners.delete(f);
    },
    /** Marks the heading picked as the current one, also when the doc is too short to bring it to the top. */
    pick: (id: string): Element | null => {
      picked = id;
      set(state.rows, id);
      return mounted.find((h) => h.id === id)?.el ?? null;
    },
    /** Follows the doc in `root`. A `source` long enough to mount in pieces lists its headings itself; any other doc's are read from the page, so they stay right while it is edited. */
    follow: (root: HTMLElement, source: string | null) => {
      const known = source === null ? null : longDocHeadings(source);
      let rows = known ? outlineRows(known) : [];
      let at = new Map(rows.map((h, i) => [h.id, i]));
      let frame = 0;
      let stale = true;
      picked = null;
      mounted = [];
      set(rows, rows[0]?.id ?? null);
      const settle = () => {
        frame = 0;
        if (stale) {
          stale = false;
          const body = root.querySelector("[data-doc-body]");
          const now = body ? read(body) : [];
          if (!known && !same(now, mounted)) {
            rows = outlineRows(now);
            at = new Map(rows.map((h, i) => [h.id, i]));
          }
          mounted = now;
        }
        if (rows.length === 0) return set(rows, null);
        const line = root.getBoundingClientRect().top + REACHED;
        let [lo, hi] = [0, mounted.length];
        while (lo < hi) {
          const mid = (lo + hi) >> 1;
          if ((mounted[mid]?.el?.getBoundingClientRect().top ?? 0) <= line) lo = mid + 1;
          else hi = mid;
        }
        const atEnd = root.scrollHeight - root.clientHeight > 4 && root.scrollTop + root.clientHeight >= root.scrollHeight - 2;
        let now: string | null = null;
        for (let i = (atEnd ? mounted.length : lo) - 1; i >= 0 && !now; i--) if (at.has(mounted[i]?.id ?? "")) now = mounted[i]?.id ?? null;
        if (!now) {
          const first = mounted.find((h) => at.has(h.id));
          now = rows[Math.max(0, (first ? (at.get(first.id) ?? 0) : 0) - (known && lo === 0 && root.scrollTop > 0 ? 1 : 0))]?.id ?? null;
        }
        set(rows, picked ?? now);
      };
      const ask = () => (frame ||= window.requestAnimationFrame(settle));
      const moved = () => {
        picked = null;
      };
      const changes = new MutationObserver(() => {
        stale = true;
        ask();
      });
      changes.observe(root, { childList: true, subtree: true, characterData: true });
      root.addEventListener("scroll", ask, { passive: true });
      for (const type of ["wheel", "touchmove", "keydown", "pointerdown"] as const) root.addEventListener(type, moved, { passive: true });
      ask();
      return () => {
        window.cancelAnimationFrame(frame);
        changes.disconnect();
        root.removeEventListener("scroll", ask);
        for (const type of ["wheel", "touchmove", "keydown", "pointerdown"] as const) root.removeEventListener(type, moved);
      };
    },
  };
}
export type OutlineStore = ReturnType<typeof createOutline>;

/** Keeps `store` in step with the doc in `pane`; shows nothing itself. */
export function OutlineWatcher({ store, pane, source, docKey }: { store: OutlineStore; pane: RefObject<HTMLElement | null>; source: string | null; docKey: string }) {
  useEffect(() => (pane.current ? store.follow(pane.current, source) : undefined), [store, pane, source, docKey]);
  return null;
}

type Props = { store: OutlineStore; onPick: (id: string) => void };

function List({ rows, active, onPick }: State & Pick<Props, "onPick">) {
  const t = useT(text);
  const root = useRef<HTMLOListElement>(null);
  const at = Math.max(0, rows.findIndex((r) => r.id === active));
  const from = rows.length > WINDOW * 2 ? Math.max(0, at - WINDOW) : 0;
  const to = rows.length > WINDOW * 2 ? Math.min(rows.length, at + WINDOW) : rows.length;
  useEffect(() => {
    const list = root.current;
    const row = list?.querySelector<HTMLElement>("[aria-current]");
    if (!list || !row) return;
    const top = row.getBoundingClientRect().top - list.getBoundingClientRect().top;
    if (top < 24 || top > list.clientHeight - 48) list.scrollTop += top - list.clientHeight / 3;
  }, [active]);
  return (
    <ol ref={root} className={styles.list}>
      {from > 0 && <li className={styles.rest}>{t("earlier", { n: from.toLocaleString() })}</li>}
      {rows.slice(from, to).map((r) => (
        <li key={r.id}>
          <button type="button" className={styles.row} data-depth={r.depth} aria-current={r.id === active ? "location" : undefined} title={r.text} onClick={() => onPick(r.id)}>
            <span className={styles.rowText}>{r.text}</span>
          </button>
        </li>
      ))}
      {to < rows.length && <li className={styles.rest}>{t("later", { n: (rows.length - to).toLocaleString() })}</li>}
    </ol>
  );
}

/** What the doc is made of, beside it: its headings, with the one being read marked. */
export function Outline({ store, onPick }: Props) {
  const t = useT(text);
  const { rows, active } = useSyncExternalStore(store.subscribe, store.get);
  if (rows.length === 0) return null;
  return (
    <nav className={styles.outline} aria-label={t("onThisPage")} data-outline>
      <span className={styles.title}>{t("onThisPage")}</span>
      <List rows={rows} active={active} onPick={onPick} />
    </nav>
  );
}

/** The outline where there is no room beside the doc: a line above it that opens. */
export function OutlineFold({ store, onPick }: Props) {
  const t = useT(text);
  const { rows, active } = useSyncExternalStore(store.subscribe, store.get);
  const [open, setOpen] = useState(false);
  if (rows.length === 0) return null;
  return (
    <nav className={styles.fold} aria-label={t("onThisPage")}>
      <button type="button" className={styles.foldHead} aria-expanded={open} onClick={() => setOpen(!open)}>
        <Icon name="chev" size={12} />
        {t("onThisPage")}
        <span className={styles.foldCount}>{rows.length.toLocaleString()}</span>
      </button>
      {open && <List rows={rows} active={active} onPick={(id) => (setOpen(false), onPick(id))} />}
    </nav>
  );
}
