import type { FeatureId } from "@threadline/api-client";
import { useLayoutEffect, useRef } from "react";
import { useDesignHtml } from "./api";
import styles from "./Design.module.css";

const WIDTH = 1280;

type Props = { repo: string; id: FeatureId; path: string; title: string; version: number; large?: boolean };

/** Designs are drawn for a 1280px window; this keeps that layout and scales it to the box. */
function useFitScale() {
  const ref = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const apply = () => el.style.setProperty("--design-scale", String(el.clientWidth / WIDTH));
    apply();
    const observer = new ResizeObserver(apply);
    observer.observe(el);
    return () => observer.disconnect();
  }, []);
  return ref;
}

export function DesignFrame({ repo, id, path, title, version, large }: Props) {
  const html = useDesignHtml(repo, id, path, version);
  const box = useFitScale();
  return (
    <div ref={box} className={large ? styles.large : styles.thumb}>
      {html.error && <p className={styles.frameNote}>{html.error.message}</p>}
      {html.data != null && <iframe className={styles.frame} srcDoc={html.data} sandbox="" title={title} tabIndex={large ? 0 : -1} />}
    </div>
  );
}
