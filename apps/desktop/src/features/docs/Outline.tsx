import { Icon } from "@threadline/ui";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import type { DocHeading } from "./DocMarkdown";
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

/**
 * The headings of the doc in `pane` and the one being read. `known` lists them for a doc that mounts in pieces;
 * for any other they are read from the page, so the outline is right while the doc is edited too.
 */
export function useOutline(pane: HTMLElement | null, known: DocHeading[] | null, docKey: string, enabled: boolean) {
  const [found, setFound] = useState<{ key: string; list: Entry[] }>({ key: "", list: [] });
  const [active, setActive] = useState<string | null>(null);
  const picked = useRef<string | null>(null);
  const rows = useMemo(() => (enabled ? outlineRows(known ?? (found.key === docKey ? found.list : [])) : []), [enabled, known, found, docKey]);
  const shown = useRef(rows);

  useEffect(() => {
    shown.current = rows;
  }, [rows]);

  useEffect(() => {
    const root = pane;
    if (!root || !enabled) return;
    picked.current = null;
    let mounted: Entry[] = [];
    let frame = 0;
    let stale = true;
    const settle = () => {
      frame = 0;
      if (stale) {
        stale = false;
        const body = root.querySelector("[data-doc-body]");
        mounted = body ? read(body) : [];
        if (!known) setFound((f) => (f.key === docKey && same(f.list, mounted) ? f : { key: docKey, list: mounted }));
      }
      const line = root.getBoundingClientRect().top + REACHED;
      let [lo, hi] = [0, mounted.length];
      while (lo < hi) {
        const mid = (lo + hi) >> 1;
        if ((mounted[mid]?.el?.getBoundingClientRect().top ?? 0) <= line) lo = mid + 1;
        else hi = mid;
      }
      const list = shown.current;
      const at = new Map(list.map((h, i) => [h.id, i]));
      const atEnd = root.scrollHeight - root.clientHeight > 4 && root.scrollTop + root.clientHeight >= root.scrollHeight - 2;
      let now: string | null = null;
      for (let i = (atEnd ? mounted.length : lo) - 1; i >= 0 && !now; i--) if (at.has(mounted[i]?.id ?? "")) now = mounted[i]?.id ?? null;
      if (!now) {
        const first = mounted.find((h) => at.has(h.id));
        now = list[Math.max(0, (first ? (at.get(first.id) ?? 0) : 0) - (known && lo === 0 && root.scrollTop > 0 ? 1 : 0))]?.id ?? null;
      }
      setActive(picked.current ?? now);
    };
    const ask = () => (frame ||= window.requestAnimationFrame(settle));
    const moved = () => {
      picked.current = null;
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
  }, [pane, known, docKey, enabled]);

  /** Marks the heading picked as the current one, also when the doc is too short to bring it to the top. */
  const pick = useCallback(
    (id: string): Element | null => {
      picked.current = id;
      setActive(id);
      return found.list.find((h) => h.id === id)?.el ?? null;
    },
    [found],
  );
  return { rows, active: rows.some((r) => r.id === active) ? active : (rows[0]?.id ?? null), pick };
}

type Props = { rows: (DocHeading & { depth: number })[]; active: string | null; onPick: (id: string) => void };

function List({ rows, active, onPick }: Props) {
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
export function Outline(props: Props) {
  const t = useT(text);
  if (props.rows.length === 0) return null;
  return (
    <nav className={styles.outline} aria-label={t("onThisPage")} data-outline>
      <span className={styles.title}>{t("onThisPage")}</span>
      <List {...props} />
    </nav>
  );
}

/** The outline where there is no room beside the doc: a line above it that opens. */
export function OutlineFold({ rows, active, onPick }: Props) {
  const t = useT(text);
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
