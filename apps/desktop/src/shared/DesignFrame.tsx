import { useLayoutEffect, useRef } from "react";
import styles from "./DesignFrame.module.css";

const WIDTH = 1280;

/** Designs are drawn for a 1280px window; this keeps that layout and scales it to the box. */
export function DesignFrame({ html, title, large, error }: { html: string | undefined; title: string; large?: boolean; error?: string }) {
  const box = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = box.current;
    if (!el) return;
    const apply = () => el.style.setProperty("--design-scale", String(el.clientWidth / WIDTH));
    apply();
    const observer = new ResizeObserver(apply);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return (
    <div ref={box} className={large ? styles.large : styles.thumb}>
      {error && <p className={styles.note}>{error}</p>}
      {html != null && <iframe className={styles.frame} srcDoc={html} sandbox="" title={title} tabIndex={large ? 0 : -1} />}
    </div>
  );
}
