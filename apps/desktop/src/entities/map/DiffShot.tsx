import type { Region } from "@threadline/api-client";
import { Shot } from "../run";
import styles from "./ScreenCompare.module.css";

function place(el: HTMLElement | null, r: Region) {
  if (!el) return;
  el.style.setProperty("--x", String(r.x));
  el.style.setProperty("--y", String(r.y));
  el.style.setProperty("--w", String(r.w));
  el.style.setProperty("--h", String(r.h));
}

/** Boxes around the changed areas, sized in fractions of the image they sit on. */
export function Regions({ regions, strong = false }: { regions: Region[]; strong?: boolean }) {
  return (
    <>
      {regions.map((r, i) => (
        <span key={i} ref={(el) => place(el, r)} className={strong ? styles.boxStrong : styles.box} aria-hidden />
      ))}
    </>
  );
}

/** A run's screenshot with the changed areas boxed on it: a top-aligned thumbnail, or as large as the stage allows. */
export function DiffShot({ repo, run, name, regions, alt, size = "thumb", strong = false }: { repo: string; run: string; name: string; regions: Region[]; alt: string; size?: "thumb" | "stage"; strong?: boolean }) {
  return (
    <span className={size === "thumb" ? styles.thumb : styles.stageShot}>
      <span className={styles.pin}>
        <Shot repo={repo} run={run} name={name} className={styles.pinImg} alt={alt} />
        <Regions regions={regions} strong={strong} />
      </span>
    </span>
  );
}
