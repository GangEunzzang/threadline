import { useLayoutEffect, useRef } from "react";
import styles from "./System.module.css";

export function Swatch({ color, large }: { color: string; large?: boolean }) {
  const ref = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    ref.current?.style.setProperty("--swatch", color);
  }, [color]);
  return <span ref={ref} className={large ? styles.swatchLarge : styles.swatch} aria-hidden />;
}
