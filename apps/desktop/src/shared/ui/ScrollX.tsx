import { useEffect, useRef, useState, type ReactNode } from "react";
import styles from "./ui.module.css";

/** Something wider than its place, such as a table: it scrolls inside itself, and the side with more to see fades out. */
export function ScrollX({ className = "", label, fade = "mask", children }: { className?: string; label: string; /** `none` leaves the fade to the caller, which reads `data-more`. */ fade?: "mask" | "none"; children: ReactNode }) {
  const root = useRef<HTMLDivElement>(null);
  const [over, setOver] = useState(false);
  useEffect(() => {
    const el = root.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const read = () => {
      const hidden = el.scrollWidth - el.clientWidth;
      const more = hidden <= 1 ? "" : `${el.scrollLeft > 1 ? "start " : ""}${el.scrollLeft < hidden - 1 ? "end" : ""}`.trim();
      if (el.dataset.more !== more) el.dataset.more = more;
      setOver(hidden > 1);
    };
    const sizes = new ResizeObserver(read);
    sizes.observe(el);
    if (el.firstElementChild) sizes.observe(el.firstElementChild);
    el.addEventListener("scroll", read, { passive: true });
    return () => {
      sizes.disconnect();
      el.removeEventListener("scroll", read);
    };
  }, []);
  return (
    <div ref={root} className={`${styles.scrollX} ${fade === "mask" ? styles.scrollFade : ""} ${className}`} data-scroll-x {...(over ? { tabIndex: 0, role: "group", "aria-label": label } : {})}>
      {children}
    </div>
  );
}
