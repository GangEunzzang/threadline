import { Icon } from "@threadline/ui";
import { memo, useEffect, useRef } from "react";
import { useStore } from "zustand";
import { useT, type Dict } from "../../../shared/i18n";
import styles from "./Assembly.module.css";
import type { ProgressStore } from "./progress";

const text: Dict<"assembling" | "assemblingOne" | "waiting" | "layers" | "layersOf" | "none" | "written" | "writtenOne"> = {
  en: {
    assembling: "Assembling · {n} of {total} layers",
    assemblingOne: "Assembling · {n} of {total} layer",
    waiting: "Waiting for the first layer",
    layers: "Layers",
    layersOf: "Layers of {key}",
    none: "No layers yet",
    written: "{n} layers",
    writtenOne: "{n} layer",
  },
  ko: {
    assembling: "조립 중 · 레이어 {total}개 중 {n}개",
    assemblingOne: "조립 중 · 레이어 {total}개 중 {n}개",
    waiting: "첫 레이어 대기 중",
    layers: "레이어",
    layersOf: "{key} 레이어",
    none: "아직 레이어 없음",
    written: "레이어 {n}개",
    writtenOne: "레이어 {n}개",
  },
};

/** “Assembling · 14 of 32 layers” and the layer that just landed. */
export function AssemblyCaption({ progress, className }: { progress: ProgressStore; className?: string }) {
  const t = useT(text);
  const shown = useStore(progress, (s) => s.shown);
  const total = useStore(progress, (s) => s.total);
  const name = useStore(progress, (s) => (s.shown > 0 ? (s.names[s.shown - 1] ?? "") : ""));
  const settled = useStore(progress, (s) => s.ended && s.total > 0 && s.shown === s.total);
  if (settled) {
    return (
      <span className={`${styles.caption} ${className ?? ""}`} role="status" data-assembly-caption>
        <span className={styles.settled}>
          <Icon name="check" size={12} />
        </span>
        <span className={styles.quiet}>{t.plural(total, "writtenOne", "written", { n: total })}</span>
      </span>
    );
  }
  return (
    <span className={`${styles.caption} ${className ?? ""}`} role="status" data-assembly-caption>
      <span className={styles.pulse} aria-hidden />
      <span className={styles.count}>{total === 0 ? t("waiting") : t.plural(total, "assemblingOne", "assembling", { n: shown, total })}</span>
      {name && (
        <span className={styles.current} title={name}>
          {name}
        </span>
      )}
    </span>
  );
}

const Row = memo(function Row({ name, depth, current }: { name: string; depth: number; current: boolean }) {
  return (
    <li className={styles.layer} aria-current={current ? "true" : undefined} ref={(n) => void n?.style.setProperty("--depth", String(Math.min(depth, 6)))} title={name}>
      {name}
    </li>
  );
});

/** The layers that are on the page so far, the newest at the bottom and in view. */
export function AssemblyLayers({ progress, label, fill }: { progress: ProgressStore; label?: string; fill?: boolean }) {
  const t = useT(text);
  const count = useStore(progress, (s) => s.shown);
  const names = useStore(progress, (s) => s.names);
  const depths = useStore(progress, (s) => s.depths);
  const shown = Math.min(count, names.length);
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    const el = list.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [shown]);
  return (
    <section className={`${styles.layers} ${fill ? styles.fill : ""}`} aria-label={label ? t("layersOf", { key: label }) : t("layers")}>
      {label && <h4 className={styles.layersKey}>{label}</h4>}
      <ol ref={list} className={styles.layerList} data-scrolls>
        {shown === 0 && <li className={styles.layerNone}>{t("none")}</li>}
        {names.slice(0, shown).map((name, i) => (
          <Row key={i} name={name} depth={depths[i] ?? 0} current={i === shown - 1} />
        ))}
      </ol>
    </section>
  );
}
