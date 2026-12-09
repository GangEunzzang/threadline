import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "./i18n";
import styles from "./ImageCompare.module.css";

const text: Dict<"sideBySide" | "swipe" | "before" | "after" | "none" | "mode" | "position"> = {
  en: { sideBySide: "Side by side", swipe: "Swipe", before: "Before", after: "After", none: "No image", mode: "How to compare", position: "Swipe position" },
  ko: { sideBySide: "나란히", swipe: "밀어서 비교", before: "이전", after: "이후", none: "이미지 없음", mode: "비교 방식", position: "비교 위치" },
};

type Props = { before: string | null; after: string | null; name: string };

/** Two versions of an image, side by side or stacked with a handle that reveals one over the other. */
export function ImageCompare({ before, after, name }: Props) {
  const t = useT(text);
  const both = !!before && !!after;
  const [mode, setMode] = useState<"side" | "swipe">("side");
  const [pos, setPos] = useState(50);
  const stack = useRef<HTMLDivElement>(null);
  useEffect(() => {
    stack.current?.style.setProperty("--pos", `${pos}%`);
  }, [pos, mode]);
  const shown = both ? mode : "side";
  return (
    <div className={styles.compare}>
      {both && (
        <span className={styles.segment} role="radiogroup" aria-label={t("mode")}>
          {(["side", "swipe"] as const).map((m) => (
            <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? styles.segOn : styles.seg} onClick={() => setMode(m)}>
              {m === "side" ? t("sideBySide") : t("swipe")}
            </button>
          ))}
        </span>
      )}
      {shown === "side" ? (
        <div className={styles.side}>
          {(
            [
              ["before", before],
              ["after", after],
            ] as const
          ).map(([label, src]) => (
            <figure key={label} className={`${styles.figure} ${label === "before" ? styles.before : styles.after}`}>
              <figcaption className={styles.caption}>{t(label)}</figcaption>
              {src ? <img className={styles.image} src={src} alt={`${name} · ${t(label)}`} /> : <span className={styles.none}>{t("none")}</span>}
            </figure>
          ))}
        </div>
      ) : (
        <div className={styles.swipe}>
          <div className={styles.frame}>
            <div ref={stack} className={styles.stack}>
              <img className={styles.image} src={before ?? undefined} alt={`${name} · ${t("before")}`} />
              <img className={`${styles.image} ${styles.top}`} src={after ?? undefined} alt={`${name} · ${t("after")}`} />
              <span className={styles.handle} aria-hidden />
            </div>
          </div>
          <input className={styles.range} type="range" min={0} max={100} value={pos} aria-label={t("position")} onChange={(e) => setPos(Number(e.target.value))} />
        </div>
      )}
    </div>
  );
}
