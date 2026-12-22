import type { NoteAnchor, NoteBox } from "@threadline/api-client";
import type { MouseEvent, ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { anchorLabel, placeIn } from "./model";
import { Placed } from "./Placed";
import styles from "./AppNotes.module.css";

const text: Dict<"pin" | "surface"> = {
  en: { pin: "Note {n}", surface: "Click an element of the page to pin a note to it" },
  ko: { pin: "{n}번 메모", surface: "페이지의 요소를 눌러 메모 남기기" },
};

export type Pin = { id: number; rect: NoteBox; sent: boolean };

const pct = (n: number) => `${n}%`;

/**
 * What annotating draws over a picture of the page: the outline of the element under the pointer, a pin per note,
 * and (as `children`) the box to write in. Rectangles are in the page's own pixels.
 */
export function NoteLayer({
  page,
  hover,
  held,
  pins = [],
  selected,
  onSelect,
  capture,
  children,
}: {
  page: { width: number; height: number };
  hover?: NoteAnchor | null;
  held?: boolean;
  pins?: Pin[];
  selected?: number | null;
  onSelect?: (id: number) => void;
  /** Takes the pointer while annotating; coordinates are in the page's pixels. */
  capture?: { onMove: (x: number, y: number) => void; onLeave: () => void; onPick: (x: number, y: number) => void };
  children?: ReactNode;
}) {
  const t = useT(text);
  const at = hover ? placeIn(hover.rect, page) : null;
  const point = (e: MouseEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    return { x: Math.round(((e.clientX - r.left) / r.width) * page.width), y: Math.round(((e.clientY - r.top) / r.height) * page.height) };
  };
  return (
    <div className={styles.layer}>
      {capture && (
        <div
          className={styles.capture}
          role="button"
          tabIndex={-1}
          aria-label={t("surface")}
          onMouseMove={(e) => {
            const p = point(e);
            capture.onMove(p.x, p.y);
          }}
          onMouseLeave={capture.onLeave}
          onClick={(e) => {
            const p = point(e);
            capture.onPick(p.x, p.y);
          }}
        />
      )}
      {hover && at && (
        <Placed className={`${styles.outline} ${held ? styles.outlineHeld : ""}`} vars={{ left: pct(at.left), top: pct(at.top), width: pct(at.width), height: pct(at.height) }} data-note-outline>
          {!held && <span className={styles.outlineTag}>{anchorLabel(hover)}</span>}
        </Placed>
      )}
      {pins.map((p) => {
        const spot = placeIn({ ...p.rect, width: Math.max(1, p.rect.width), height: Math.max(1, p.rect.height) }, page);
        if (!spot) return null;
        return (
          <Placed key={p.id} className={styles.pinSpot} vars={{ left: pct(spot.left), top: pct(spot.top) }}>
            <button type="button" className={`${styles.pin} ${p.sent ? styles.pinSent : ""} ${selected === p.id ? styles.pinOn : ""}`} aria-label={t("pin", { n: p.id })} aria-pressed={selected === p.id} onClick={() => onSelect?.(p.id)}>
              {p.id}
            </button>
          </Placed>
        );
      })}
      {children}
    </div>
  );
}
