import { Icon, type IconName } from "@threadline/ui";
import { memo, useEffect, useMemo, useRef, useState, type KeyboardEvent, type PointerEvent as ReactPointerEvent } from "react";
import { useStore } from "zustand";
import { useT, type Dict } from "../../../shared/i18n";
import type { Editor } from "./editor";
import { layerChildren, layerRows, type LayerRow } from "./model/layers";
import { contains, el, isVoid, parentOf } from "./model/source";
import styles from "./Panels.module.css";

const text: Dict<"layers" | "empty" | "hide" | "show" | "lock" | "unlock" | "rename" | "expand" | "collapse" | "count" | "hint"> = {
  en: {
    layers: "Layers",
    empty: "This design has no layers yet.",
    hide: "Hide {name}",
    show: "Show {name}",
    lock: "Lock {name}",
    unlock: "Unlock {name}",
    rename: "Rename {name}",
    expand: "Open {name}",
    collapse: "Close {name}",
    count: "{n}",
    hint: "Drag to reorder or move into another layer. Double-click a name to rename it.",
  },
  ko: {
    layers: "레이어",
    empty: "아직 레이어가 없어요.",
    hide: "{name} 숨기기",
    show: "{name} 보이기",
    lock: "{name} 잠그기",
    unlock: "{name} 잠금 풀기",
    rename: "{name} 이름 바꾸기",
    expand: "{name} 펼치기",
    collapse: "{name} 접기",
    count: "{n}",
    hint: "끌어서 순서를 바꾸거나 다른 레이어 안으로 이동. 이름을 두 번 눌러 변경.",
  },
};

const TEXT_TAGS = new Set(["p", "span", "h1", "h2", "h3", "h4", "h5", "h6", "label", "b", "strong", "em", "i", "small", "a", "li", "blockquote", "code"]);

function iconFor(row: LayerRow): IconName {
  if (row.tag === "img" || row.tag === "picture" || row.tag === "svg" || row.tag === "canvas" || row.tag === "video") return "image";
  if (row.children === 0 && TEXT_TAGS.has(row.tag)) return "type";
  return "box";
}

type Drop = { id: number; where: "before" | "after" | "inside" };

const Row = memo(function Row({ row, selected, drop, renaming, editor, onRename, t }: { row: LayerRow; selected: boolean; drop: Drop["where"] | null; renaming: boolean; editor: Editor; onRename: (id: number | null) => void; t: ReturnType<typeof useT<keyof (typeof text)["en"]>> }) {
  const [name, setName] = useState(row.name);
  const cancelled = useRef(false);
  return (
    <div
      role="treeitem"
      aria-level={row.depth + 1}
      aria-selected={selected}
      aria-expanded={row.children > 0 ? row.open : undefined}
      data-layer={row.id}
      className={`${styles.layer} ${selected ? styles.layerOn : ""} ${row.hidden ? styles.layerHidden : ""} ${drop ? styles[`drop_${drop}`] : ""}`}
      ref={(n) => void n?.style.setProperty("--depth", String(row.depth))}
    >
      {row.children > 0 ? (
        <button className={styles.twist} tabIndex={-1} aria-label={t(row.open ? "collapse" : "expand", { name: row.name })} onClick={(e) => (e.stopPropagation(), editor.setOpen(row.id, !row.open))}>
          <Icon name={row.open ? "down" : "chev"} size={12} />
        </button>
      ) : (
        <span className={styles.twist} />
      )}
      <span className={styles.layerIcon}>
        <Icon name={iconFor(row)} size={12} />
      </span>
      {renaming ? (
        <input
          className={styles.layerInput}
          autoFocus
          aria-label={t("rename", { name: row.name })}
          value={name}
          onChange={(e) => setName(e.target.value)}
          onFocus={(e) => e.target.select()}
          onClick={(e) => e.stopPropagation()}
          onPointerDown={(e) => e.stopPropagation()}
          onBlur={() => {
            if (!cancelled.current && name.trim() !== row.name) editor.rename(row.id, name);
            onRename(null);
          }}
          onKeyDown={(e) => {
            e.stopPropagation();
            if (e.nativeEvent.isComposing) return;
            if (e.key === "Enter") e.currentTarget.blur();
            else if (e.key === "Escape") {
              cancelled.current = true;
              onRename(null);
            }
          }}
        />
      ) : (
        <span className={styles.layerName} title={row.name}>
          {row.name}
        </span>
      )}
      <span className={styles.layerActions}>
        <button className={`${styles.layerAct} ${row.locked ? styles.layerActOn : ""}`} tabIndex={-1} aria-pressed={row.locked} aria-label={t(row.locked ? "unlock" : "lock", { name: row.name })} title={t(row.locked ? "unlock" : "lock", { name: row.name })} onClick={(e) => (e.stopPropagation(), editor.toggleLocked(row.id))}>
          <Icon name={row.locked ? "lock" : "unlock"} size={12} />
        </button>
        <button className={`${styles.layerAct} ${row.hidden ? styles.layerActOn : ""}`} tabIndex={-1} aria-pressed={row.hidden} aria-label={t(row.hidden ? "show" : "hide", { name: row.name })} title={t(row.hidden ? "show" : "hide", { name: row.name })} onClick={(e) => (e.stopPropagation(), editor.toggleHidden(row.id))}>
          <Icon name={row.hidden ? "eyeOff" : "eyes"} size={12} />
        </button>
      </span>
    </div>
  );
}, same);

function same(a: { row: LayerRow; selected: boolean; drop: Drop["where"] | null; renaming: boolean; editor: Editor }, b: typeof a): boolean {
  if (a.selected !== b.selected || a.drop !== b.drop || a.renaming !== b.renaming || a.editor !== b.editor) return false;
  return (Object.keys(a.row) as (keyof LayerRow)[]).every((k) => a.row[k] === b.row[k]);
}

/** The design's element tree: select, open, reorder, move into another layer, hide, lock and rename. */
export function LayersPanel({ editor }: { editor: Editor }) {
  const t = useT(text);
  const doc = useStore(editor.store, (s) => s.doc);
  const open = useStore(editor.store, (s) => s.open);
  const selection = useStore(editor.store, (s) => s.selection);
  const rows = useMemo(() => layerRows(doc, open), [doc, open]);
  const [renaming, setRenaming] = useState<number | null>(null);
  const [drop, setDrop] = useState<Drop | null>(null);
  const tree = useRef<HTMLDivElement>(null);
  const dragging = useRef<{ ids: number[]; x: number; y: number; moved: boolean } | null>(null);

  useEffect(() => {
    const first = selection[0];
    if (first == null) return;
    tree.current?.querySelector(`[data-layer="${first}"]`)?.scrollIntoView({ block: "nearest" });
  }, [selection]);

  const rowAt = (target: EventTarget | null) => {
    const node = (target as HTMLElement | null)?.closest<HTMLElement>("[data-layer]");
    return node ? { id: Number(node.dataset.layer), node } : null;
  };

  const onPointerDown = (e: ReactPointerEvent<HTMLDivElement>) => {
    if (e.button !== 0 || (e.target as HTMLElement).closest("button, input")) return;
    const hit = rowAt(e.target);
    if (!hit) {
      editor.select([]);
      return;
    }
    if (e.shiftKey || e.metaKey || e.ctrlKey) editor.toggleSelect(hit.id);
    else if (!selection.includes(hit.id)) editor.select([hit.id]);
    const ids = editor.state.selection.includes(hit.id) ? editor.state.selection : [hit.id];
    dragging.current = { ids, x: e.clientX, y: e.clientY, moved: false };
  };

  const onPointerMove = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = dragging.current;
    if (!d) return;
    if (!d.moved && Math.hypot(e.clientX - d.x, e.clientY - d.y) < 4) return;
    if (!d.moved) e.currentTarget.setPointerCapture(e.pointerId);
    d.moved = true;
    const hit = rowAt(document.elementFromPoint(e.clientX, e.clientY));
    if (!hit || d.ids.some((id) => id === hit.id || contains(editor.doc, id, hit.id))) {
      setDrop(null);
      return;
    }
    const r = hit.node.getBoundingClientRect();
    const at = (e.clientY - r.top) / r.height;
    const node = el(editor.doc, hit.id);
    const canHold = !!node && node.opaque == null && !isVoid(node.tag);
    const where: Drop["where"] = at < 0.28 ? "before" : at > 0.72 || !canHold ? "after" : "inside";
    setDrop((old) => (old?.id === hit.id && old.where === where ? old : { id: hit.id, where }));
  };

  const onPointerUp = (e: ReactPointerEvent<HTMLDivElement>) => {
    const d = dragging.current;
    dragging.current = null;
    if (e.currentTarget.hasPointerCapture(e.pointerId)) e.currentTarget.releasePointerCapture(e.pointerId);
    const target = drop;
    setDrop(null);
    if (!d) return;
    if (!d.moved) {
      const hit = rowAt(document.elementFromPoint(e.clientX, e.clientY));
      if (hit && !e.shiftKey && !e.metaKey && !e.ctrlKey && selection.length > 1) editor.select([hit.id]);
      return;
    }
    if (!target) return;
    if (target.where === "inside") {
      editor.move(d.ids, target.id, null);
      editor.setOpen(target.id, true);
      return;
    }
    const parent = parentOf(editor.doc, target.id);
    if (!parent) return;
    const list = layerChildren(parent).filter((c) => !d.ids.includes(c.id));
    const at = list.findIndex((c) => c.id === target.id);
    editor.move(d.ids, parent.id, target.where === "before" ? target.id : (list[at + 1]?.id ?? null));
  };

  const onKeyDown = (e: KeyboardEvent<HTMLDivElement>) => {
    if ((e.target as HTMLElement).closest("input")) return;
    const at = rows.findIndex((r) => r.id === selection[0]);
    const row = rows[at];
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      const next = rows[at < 0 ? 0 : Math.max(0, Math.min(rows.length - 1, at + (e.key === "ArrowDown" ? 1 : -1)))];
      if (next) editor.select([next.id]);
    } else if (e.key === "ArrowRight" && row) {
      if (row.children > 0 && !row.open) editor.setOpen(row.id, true);
      else if (rows[at + 1]?.parent === row.id) editor.select([rows[at + 1]!.id]);
    } else if (e.key === "ArrowLeft" && row) {
      if (row.open && row.children > 0) editor.setOpen(row.id, false);
      else if (row.parent != null && rows.some((r) => r.id === row.parent)) editor.select([row.parent]);
    } else if (e.key === "F2" && row) setRenaming(row.id);
    else return;
    e.preventDefault();
    e.stopPropagation();
  };

  return (
    <section className={styles.layers} aria-label={t("layers")}>
      <header className={styles.head}>
        <h3 className={styles.title}>{t("layers")}</h3>
        <span className={styles.headCount}>{t("count", { n: rows.length })}</span>
      </header>
      <div
        ref={tree}
        className={styles.tree}
        role="tree"
        aria-label={t("layers")}
        aria-multiselectable
        aria-describedby="layers-hint"
        tabIndex={0}
        onPointerDown={onPointerDown}
        onPointerMove={onPointerMove}
        onPointerUp={onPointerUp}
        onPointerCancel={onPointerUp}
        onPointerLeave={() => {
          if (!dragging.current?.moved) dragging.current = null;
        }}
        onDoubleClick={(e) => {
          const hit = rowAt(document.elementFromPoint(e.clientX, e.clientY));
          if (hit && !(e.target as HTMLElement).closest("button")) setRenaming(hit.id);
        }}
        onKeyDown={onKeyDown}
      >
        <span id="layers-hint" className="tl-sr-only">
          {t("hint")}
        </span>
        {rows.length === 0 && <p className={styles.none}>{t("empty")}</p>}
        {rows.map((row) => (
          <Row key={row.id} row={row} selected={selection.includes(row.id)} drop={drop?.id === row.id ? drop.where : null} renaming={renaming === row.id} editor={editor} onRename={setRenaming} t={t} />
        ))}
      </div>
    </section>
  );
}
