import { useLayoutEffect, useRef, useState } from "react";
import { useT, type Dict } from "./i18n";
import styles from "./ImageCompare.module.css";

const text: Dict<"before" | "after" | "side" | "swipe" | "only" | "divider" | "mode" | "none" | "compare"> = {
  en: {
    before: "Before",
    after: "After",
    side: "Side by side",
    swipe: "Swipe",
    only: "After only",
    divider: "Divider position",
    mode: "How to compare",
    none: "No image",
    compare: "Compare with before",
  },
  ko: {
    before: "이전",
    after: "이후",
    side: "나란히",
    swipe: "밀어 보기",
    only: "이후만",
    divider: "구분선 위치",
    mode: "비교 방식",
    none: "이미지 없음",
    compare: "이전과 비교",
  },
};

type Mode = "side" | "swipe" | "only";

type Props = {
  before: string | null;
  after: string | null;
  name: string;
  /** Fills the space it's given (the Files tab) instead of sitting in a list (the diff). */
  fill?: boolean;
};

/** Two versions of an image: side by side, stacked with a divider to swipe, or only the new one. A missing side reads "No image". */
export function ImageCompare({ before, after, name, fill = false }: Props) {
  const t = useT(text);
  const [mode, setMode] = useState<Mode>("side");
  const [split, setSplit] = useState(50);
  const stack = useRef<HTMLDivElement>(null);
  const both = !!before && !!after;
  const shown: Mode = both ? mode : "side";
  useLayoutEffect(() => {
    stack.current?.style.setProperty("--swipe", `${split}%`);
  }, [split, shown]);
  return (
    <div className={`${styles.compare} ${fill ? styles.fill : ""}`}>
      {both && (
        <div className={styles.bar}>
          {fill && <span className={styles.title}>{t("compare")}</span>}
          <span className={styles.segment} role="radiogroup" aria-label={t("mode")}>
            {(["side", "swipe", "only"] as const).map((m) => (
              <button key={m} role="radio" aria-checked={mode === m} className={mode === m ? styles.segOn : styles.seg} onClick={() => setMode(m)}>
                {t(m)}
              </button>
            ))}
          </span>
        </div>
      )}
      {shown === "side" && (
        <div className={styles.side}>
          {(
            [
              ["before", before],
              ["after", after],
            ] as const
          ).map(([label, src]) => (
            <figure key={label} className={styles.figure}>
              <figcaption className={styles.caption}>{t(label)}</figcaption>
              {src ? <img className={styles.image} src={src} alt={`${name} · ${t(label)}`} /> : <span className={styles.none}>{t("none")}</span>}
            </figure>
          ))}
        </div>
      )}
      {shown === "swipe" && (
        <div className={styles.swipeWrap}>
          <div ref={stack} className={styles.swipe}>
            <img className={styles.image} src={before ?? undefined} alt={`${name} · ${t("before")}`} />
            <img className={`${styles.image} ${styles.swipeAfter}`} src={after ?? undefined} alt={`${name} · ${t("after")}`} />
            <span className={styles.swipeLine} aria-hidden="true" />
            <span className={`${styles.tag} ${styles.tagBefore}`}>{t("before")}</span>
            <span className={`${styles.tag} ${styles.tagAfter}`}>{t("after")}</span>
          </div>
          <input className={styles.range} type="range" min={0} max={100} value={split} aria-label={t("divider")} onChange={(e) => setSplit(Number(e.target.value))} />
        </div>
      )}
      {shown === "only" && (
        <div className={styles.only}>
          <img className={styles.image} src={after ?? undefined} alt={name} />
        </div>
      )}
    </div>
  );
}
