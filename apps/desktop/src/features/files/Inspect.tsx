import { Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { fit, zoomAt, type View } from "./panzoom";
import styles from "./Files.module.css";

const text: Dict<"before" | "after" | "side" | "swipe" | "only" | "divider" | "zoomIn" | "zoomOut" | "fit" | "canvas" | "compare"> = {
  en: {
    before: "Before",
    after: "After",
    side: "Side by side",
    swipe: "Swipe",
    only: "After only",
    divider: "Divider position",
    zoomIn: "Zoom in",
    zoomOut: "Zoom out",
    fit: "Fit",
    canvas: "Diagram. Drag to move, pinch or ⌘ scroll to zoom.",
    compare: "Compare with before",
  },
  ko: {
    before: "이전",
    after: "이후",
    side: "나란히",
    swipe: "밀어 보기",
    only: "이후만",
    divider: "구분선 위치",
    zoomIn: "확대",
    zoomOut: "축소",
    fit: "맞춤",
    canvas: "다이어그램 · 끌어서 이동, 핀치나 ⌘ 스크롤로 확대",
    compare: "이전과 비교",
  },
};

/** Content you can drag around and zoom; fits itself again whenever `fitKey` changes. */
export function PanZoom({ fitKey, children }: { fitKey: string; children: ReactNode }) {
  const t = useT(text);
  const box = useRef<HTMLDivElement>(null);
  const inner = useRef<HTMLDivElement>(null);
  const view = useRef<View>({ x: 0, y: 0, zoom: 1 });
  const drag = useRef<{ x: number; y: number; vx: number; vy: number } | null>(null);
  const [zoom, setZoom] = useState(1);

  const apply = (v: View) => {
    view.current = v;
    const el = inner.current;
    if (el) {
      el.style.setProperty("--pz-x", `${v.x}px`);
      el.style.setProperty("--pz-y", `${v.y}px`);
      el.style.setProperty("--pz-z", String(v.zoom));
    }
    setZoom(v.zoom);
  };
  const refit = () => {
    const b = box.current?.getBoundingClientRect();
    const el = inner.current;
    if (!b || !el) return;
    apply(fit({ width: el.offsetWidth, height: el.offsetHeight }, { width: b.width, height: b.height }));
  };
  const centre = () => {
    const b = box.current?.getBoundingClientRect();
    return { x: (b?.width ?? 0) / 2, y: (b?.height ?? 0) / 2 };
  };

  useLayoutEffect(() => {
    refit();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [fitKey]);

  useEffect(() => {
    const el = box.current;
    if (!el) return;
    const onWheel = (e: WheelEvent) => {
      e.preventDefault();
      const r = el.getBoundingClientRect();
      const v = view.current;
      if (e.ctrlKey || e.metaKey) apply(zoomAt(v, Math.exp(-e.deltaY * 0.002), { x: e.clientX - r.left, y: e.clientY - r.top }));
      else apply({ ...v, x: v.x - e.deltaX, y: v.y - e.deltaY });
    };
    el.addEventListener("wheel", onWheel, { passive: false });
    return () => el.removeEventListener("wheel", onWheel);
  }, []);

  return (
    <div
      ref={box}
      className={styles.pzBox}
      tabIndex={0}
      role="img"
      aria-label={t("canvas")}
      onPointerDown={(e) => {
        if (e.button !== 0 || (e.target as HTMLElement).closest("button")) return;
        e.currentTarget.setPointerCapture(e.pointerId);
        drag.current = { x: e.clientX, y: e.clientY, vx: view.current.x, vy: view.current.y };
      }}
      onPointerMove={(e) => {
        const d = drag.current;
        if (d) apply({ ...view.current, x: d.vx + e.clientX - d.x, y: d.vy + e.clientY - d.y });
      }}
      onPointerUp={() => (drag.current = null)}
      onPointerCancel={() => (drag.current = null)}
      onKeyDown={(e) => {
        if (e.key === "+" || e.key === "=") apply(zoomAt(view.current, 1.25, centre()));
        else if (e.key === "-") apply(zoomAt(view.current, 0.8, centre()));
        else if (e.key === "0") refit();
        else return;
        e.preventDefault();
      }}
    >
      <div ref={inner} className={styles.pzInner}>
        {children}
      </div>
      <div className={styles.pzTools}>
        <button className={styles.iconButton} aria-label={t("zoomOut")} title={t("zoomOut")} onClick={() => apply(zoomAt(view.current, 0.8, centre()))}>
          −
        </button>
        <span className={styles.pzLevel}>{Math.round(zoom * 100)}%</span>
        <button className={styles.iconButton} aria-label={t("zoomIn")} title={t("zoomIn")} onClick={() => apply(zoomAt(view.current, 1.25, centre()))}>
          <Icon name="plus" size={13} />
        </button>
        <button className={styles.pzFit} onClick={refit}>
          {t("fit")}
        </button>
      </div>
    </div>
  );
}

type Mode = "side" | "swipe" | "only";

/** A changed image next to the version the feature started from. */
export function ImageCompare({ before, after, name }: { before: string; after: string; name: string }) {
  const t = useT(text);
  const [mode, setMode] = useState<Mode>("side");
  const [split, setSplit] = useState(50);
  const stack = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    stack.current?.style.setProperty("--swipe", `${split}%`);
  }, [split, mode]);
  const modes: Mode[] = ["side", "swipe", "only"];
  return (
    <div className={styles.compare}>
      <div className={styles.compareBar}>
        <span className={styles.compareTitle}>{t("compare")}</span>
        <span className={styles.segment} role="group">
          {modes.map((m) => (
            <button key={m} aria-pressed={mode === m} className={mode === m ? styles.segOn : styles.seg} onClick={() => setMode(m)}>
              {t(m)}
            </button>
          ))}
        </span>
      </div>
      {mode === "side" && (
        <div className={styles.sideBySide}>
          <figure className={styles.figure}>
            <figcaption>{t("before")}</figcaption>
            <img className={styles.image} src={before} alt={`${name} · ${t("before")}`} />
          </figure>
          <figure className={styles.figure}>
            <figcaption>{t("after")}</figcaption>
            <img className={styles.image} src={after} alt={`${name} · ${t("after")}`} />
          </figure>
        </div>
      )}
      {mode === "swipe" && (
        <div className={styles.swipeWrap}>
          <div ref={stack} className={styles.swipe}>
            <img className={styles.swipeImg} src={before} alt={`${name} · ${t("before")}`} />
            <img className={`${styles.swipeImg} ${styles.swipeAfter}`} src={after} alt={`${name} · ${t("after")}`} />
            <span className={styles.swipeLine} aria-hidden="true" />
            <span className={`${styles.swipeTag} ${styles.swipeTagBefore}`}>{t("before")}</span>
            <span className={`${styles.swipeTag} ${styles.swipeTagAfter}`}>{t("after")}</span>
          </div>
          <input className={styles.swipeRange} type="range" min={0} max={100} value={split} aria-label={t("divider")} onChange={(e) => setSplit(Number(e.target.value))} />
        </div>
      )}
      {mode === "only" && (
        <div className={styles.imageWrap}>
          <img className={styles.image} src={after} alt={name} />
        </div>
      )}
    </div>
  );
}
