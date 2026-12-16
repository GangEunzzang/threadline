import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureMap, type MapArea, type MapScreen } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { mergeAreas, moveScreen, renameArea, renameScreen, treeRows } from "./mapTree";
import styles from "./MapEditor.module.css";

const text: Dict<
  | "title" | "help" | "drafted" | "json" | "done" | "discard" | "save" | "saving" | "saved" | "areaName" | "screenName" | "moveTo" | "newArea"
  | "newAreaName" | "merge" | "mergeLabel" | "screens" | "screen" | "kind_detail" | "kind_modal" | "kind_tab" | "rename" | "dropHere"
> = {
  en: {
    title: "Edit map",
    help: "Rename screens and areas, drag a screen to another area, or merge two areas. Changes save as you go, and drafting again keeps them.",
    drafted: "Drafted from the code: {screens} screens in {areas} areas. Tidy it up, then save. Screens you renamed or moved keep their place.",
    json: "Edit as JSON",
    done: "Done",
    discard: "Discard",
    save: "Save map",
    saving: "Saving…",
    saved: "Saved",
    areaName: "Area name",
    screenName: "Screen name",
    moveTo: "Move {screen} to area",
    newArea: "New area…",
    newAreaName: "New area name",
    merge: "Merge into…",
    mergeLabel: "Merge {area} into",
    screens: "{n} screens",
    screen: "{n} screen",
    kind_detail: "Detail",
    kind_modal: "Modal",
    kind_tab: "Tab",
    rename: "Rename {name}",
    dropHere: "Drop to move here",
  },
  ko: {
    title: "지도 고치기",
    help: "화면·영역 이름 바꾸기, 화면을 다른 영역으로 끌어 옮기기, 두 영역 합치기. 바로 저장되고 다시 그려도 유지",
    drafted: "코드에서 그린 지도: 영역 {areas}개, 화면 {screens}개. 정리한 뒤 저장. 이름을 바꾸거나 옮긴 화면은 그대로 유지",
    json: "JSON으로 고치기",
    done: "완료",
    discard: "버리기",
    save: "지도 저장",
    saving: "저장 중…",
    saved: "저장됨",
    areaName: "영역 이름",
    screenName: "화면 이름",
    moveTo: "{screen}을(를) 옮길 영역",
    newArea: "새 영역…",
    newAreaName: "새 영역 이름",
    merge: "다른 영역에 합치기…",
    mergeLabel: "{area}을(를) 합칠 영역",
    screens: "화면 {n}개",
    screen: "화면 {n}개",
    kind_detail: "상세",
    kind_modal: "모달",
    kind_tab: "탭",
    rename: "{name} 이름 바꾸기",
    dropHere: "여기로 옮기기",
  },
};

const DRAG = "application/x-threadline-screen";
const NEW = "\u0000new";

function Editable({ value, label, onCommit, className }: { value: string; label: string; onCommit: (v: string) => void; className?: string }) {
  const [editing, setEditing] = useState(false);
  const [draft, setDraft] = useState(value);
  const input = useRef<HTMLInputElement>(null);
  useEffect(() => {
    if (editing) input.current?.select();
  }, [editing]);
  const commit = () => {
    setEditing(false);
    if (draft.trim() && draft.trim() !== value) onCommit(draft.trim());
    else setDraft(value);
  };
  const key = (e: KeyboardEvent<HTMLInputElement>) => {
    if (e.nativeEvent.isComposing) return;
    if (e.key === "Enter") commit();
    if (e.key === "Escape") {
      setDraft(value);
      setEditing(false);
    }
  };
  if (editing) return <input ref={input} className={`${styles.input} ${className ?? ""}`} aria-label={label} value={draft} onChange={(e) => setDraft(e.target.value)} onBlur={commit} onKeyDown={key} />;
  return (
    <button
      type="button"
      className={`${styles.editable} ${className ?? ""}`}
      aria-label={label}
      title={value}
      onClick={() => {
        setDraft(value);
        setEditing(true);
      }}
    >
      <span className={styles.editableText}>{value}</span>
      <span className={styles.pencil} aria-hidden>
        <Icon name="edit" size={12} />
      </span>
    </button>
  );
}

function MergeMenu({ area, others, onMerge }: { area: string; others: string[]; onMerge: (into: string) => void }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => !wrap.current?.contains(e.target as Node) && setOpen(false);
    const esc = (e: globalThis.KeyboardEvent) => e.key === "Escape" && setOpen(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);
  if (others.length === 0) return null;
  return (
    <div className={styles.menuWrap} ref={wrap}>
      <Button kind="ghost" aria-haspopup="menu" aria-expanded={open} onClick={() => setOpen(!open)}>
        {t("merge")}
      </Button>
      {open && (
        <div className={styles.menu} role="menu" aria-label={t("mergeLabel", { area })}>
          {others.map((o) => (
            <button
              key={o}
              type="button"
              role="menuitem"
              className={styles.menuItem}
              onClick={() => {
                setOpen(false);
                onMerge(o);
              }}
            >
              {o}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

function ScreenLine({ screen, depth, parent, area, areas, onChange }: { screen: MapScreen; depth: number; parent: MapScreen | null; area: string; areas: string[]; onChange: (f: (m: FeatureMap) => FeatureMap) => void }) {
  const t = useT(text);
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");
  const kind = screen.kind && screen.kind !== "page" ? screen.kind : null;
  return (
    <li
      className={styles.row}
      data-depth={depth}
      draggable
      onDragStart={(e) => {
        e.dataTransfer.setData(DRAG, screen.id);
        e.dataTransfer.effectAllowed = "move";
      }}
    >
      <span className={styles.grip} aria-hidden>
        <Icon name="stack" size={12} />
      </span>
      <span className={styles.nameCell}>
        {parent && <span className={styles.crumb}>{parent.name} ›</span>}
        <Editable value={screen.name} label={t("rename", { name: screen.name })} onCommit={(v) => onChange((m) => renameScreen(m, screen.id, v))} />
      </span>
      <code className={styles.route} title={screen.route}>
        {screen.route}
      </code>
      <span className={styles.kind}>{kind ? t(`kind_${kind}`) : ""}</span>
      {naming ? (
        <input
          className={`${styles.input} ${styles.move}`}
          aria-label={t("newAreaName")}
          autoFocus
          value={name}
          onChange={(e) => setName(e.target.value)}
          onBlur={() => setNaming(false)}
          onKeyDown={(e) => {
            if (e.nativeEvent.isComposing) return;
            if (e.key === "Enter" && name.trim()) {
              setNaming(false);
              onChange((m) => moveScreen(m, screen.id, name));
            }
            if (e.key === "Escape") setNaming(false);
          }}
        />
      ) : (
        <select
          className={styles.move}
          aria-label={t("moveTo", { screen: screen.name })}
          value={area}
          onChange={(e) => {
            if (e.target.value === NEW) {
              setName("");
              setNaming(true);
            } else onChange((m) => moveScreen(m, screen.id, e.target.value));
          }}
        >
          {areas.map((a) => (
            <option key={a} value={a}>
              {a}
            </option>
          ))}
          <option value={NEW}>{t("newArea")}</option>
        </select>
      )}
    </li>
  );
}

function AreaBlock({ area, areas, onChange }: { area: MapArea; areas: string[]; onChange: (f: (m: FeatureMap) => FeatureMap) => void }) {
  const t = useT(text);
  const [over, setOver] = useState(false);
  const rows = treeRows(area.screens);
  return (
    <section
      className={styles.area}
      data-over={over || undefined}
      aria-label={area.name}
      onDragOver={(e) => {
        if (!e.dataTransfer.types.includes(DRAG)) return;
        e.preventDefault();
        setOver(true);
      }}
      onDragLeave={(e) => !e.currentTarget.contains(e.relatedTarget as Node) && setOver(false)}
      onDrop={(e) => {
        setOver(false);
        const id = e.dataTransfer.getData(DRAG);
        if (id && !area.screens.some((s) => s.id === id)) onChange((m) => moveScreen(m, id, area.name));
      }}
    >
      <header className={styles.areaHead}>
        <Editable className={styles.areaName} value={area.name} label={t("areaName")} onCommit={(v) => onChange((m) => renameArea(m, area.name, v))} />
        <span className={styles.count}>{area.screens.length === 1 ? t("screen", { n: 1 }) : t("screens", { n: area.screens.length })}</span>
        {over && <span className={styles.dropHint}>{t("dropHere")}</span>}
        <span className={styles.spacer} />
        <MergeMenu area={area.name} others={areas.filter((a) => a !== area.name)} onMerge={(into) => onChange((m) => mergeAreas(m, area.name, into))} />
      </header>
      <ul className={styles.rows}>
        {rows.map((r) => (
          <ScreenLine key={r.screen.id} screen={r.screen} depth={r.depth} parent={r.parent} area={area.name} areas={areas} onChange={onChange} />
        ))}
      </ul>
    </section>
  );
}

/** The map as areas and screens to rename, move and merge. A fresh draft is held here until it is saved. */
export function MapEditor({ repo, map, drafted, onJson, onDone }: { repo: string; map: FeatureMap; drafted: boolean; onJson: (m: FeatureMap) => void; onDone: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const [current, setCurrent] = useState(map);
  const save = useMutation({
    mutationFn: (m: FeatureMap) => call("map.save", { repo, map: m, drafted }),
    onSuccess: (v) => client.setQueryData(["map", repo], v),
  });
  const change = (f: (m: FeatureMap) => FeatureMap) => {
    const next = f(current);
    if (next === current) return;
    setCurrent(next);
    if (!drafted) save.mutate(next);
  };
  const names = current.areas.map((a) => a.name);
  const screens = current.areas.reduce((n, a) => n + a.screens.length, 0);
  return (
    <section className={styles.editor} aria-label={t("title")}>
      <div className={styles.bar}>
        <div className={styles.barText}>
          <h1 className={styles.title}>{t("title")}</h1>
          <p className={styles.help}>{drafted ? t("drafted", { screens, areas: current.areas.length }) : t("help")}</p>
        </div>
        <span className={styles.barActions}>
          {!drafted && <span className={styles.status} role="status">{save.isPending ? t("saving") : save.isSuccess ? t("saved") : ""}</span>}
          <Button kind="ghost" onClick={() => onJson(current)}>
            {t("json")}
          </Button>
          {drafted ? (
            <>
              <Button onClick={onDone}>{t("discard")}</Button>
              <Button kind="primary" disabled={save.isPending} onClick={() => save.mutate(current, { onSuccess: onDone })}>
                {save.isPending ? t("saving") : t("save")}
              </Button>
            </>
          ) : (
            <Button kind="primary" onClick={onDone}>
              {t("done")}
            </Button>
          )}
        </span>
      </div>
      {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
      {current.areas.map((a, i) => (
        <AreaBlock key={`${i}-${a.name}`} area={a} areas={names} onChange={change} />
      ))}
    </section>
  );
}
