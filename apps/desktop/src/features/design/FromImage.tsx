import type { DesignRound, DesignVariant, FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { useT } from "../../shared/i18n";
import { COMMANDS } from "../../shared/keymap";
import { imageTitle, setWaitingImage, useImageDesign, waitingImage } from "../../shared/imageDesign";
import { useDesignImage } from "./api";
import { DesignFrame } from "./DesignFrame";
import { imageText } from "./imageText";
import styles from "./ImageDesign.module.css";

/** The image kept for this feature before its design step opened, with the way to rebuild it. */
export function WaitingImage({ repo, feature, ready }: { repo: string; feature: FeatureView; ready: boolean }) {
  const t = useT(imageText);
  const open = useImageDesign((s) => s.open);
  const [path, setPath] = useState(() => waitingImage(repo, feature.id));
  const image = useDesignImage(repo, feature.id, path);
  if (!path) return null;
  const forget = () => {
    setWaitingImage(repo, feature.id, null);
    setPath(null);
  };
  return (
    <div className={styles.waiting} role="status" data-waiting-image>
      {image.data ? <img className={styles.waitingThumb} src={image.data} alt={t("imageAlt")} /> : <span className={styles.waitingThumb} aria-hidden />}
      <span className={styles.waitingText}>
        <span className={styles.dropTitle}>
          {ready && !image.isError && <span className={styles.youDot} aria-hidden />}
          {image.isError ? t("goneTitle") : t("waitingTitle")}
        </span>
        <span className={styles.dropHelp}>{image.isError ? t("goneBody") : ready ? t("waitingBody") : t("waitingSpec")}</span>
      </span>
      <span className={styles.waitingActions}>
        <Button kind="ghost" onClick={forget}>
          {t("remove")}
        </Button>
        {ready && !image.isError && (
          <Button kind="primary" icon={<Icon name="agents" size={13} />} onClick={() => open({ image: { name: imageTitle(path, t("screenshot")), path }, feature: feature.id })}>
            {t("rebuild")}
          </Button>
        )}
      </span>
    </div>
  );
}

/** While the agent rebuilds: the image it works from, beside the options as they appear. */
export function RebuildingStrip({ repo, feature, round }: { repo: string; feature: FeatureView; round: DesignRound }) {
  const t = useT(imageText);
  const image = useDesignImage(repo, feature.id, round.source);
  return (
    <div className={styles.strip} role="status">
      {image.data ? <img className={styles.waitingThumb} src={image.data} alt={t("imageAlt")} /> : <span className={styles.waitingThumb} aria-hidden />}
      <span className={styles.pulse} aria-hidden />
      <span>{t("rebuilding")}</span>
    </div>
  );
}

type Mode = "side" | "overlay";

const OVERLAY_KEY = `Key${COMMANDS.find((c) => c.id === "designOverlay")?.keys ?? "O"}`;

/** The image a round started from beside what the agent rebuilt, or one over the other with a slider between them. */
export function SourceCompare({ repo, feature, round, variant, onEdit }: { repo: string; feature: FeatureView; round: DesignRound; variant: DesignVariant; onEdit?: () => void }) {
  const t = useT(imageText);
  const image = useDesignImage(repo, feature.id, round.source);
  const [mode, setMode] = useState<Mode>("side");
  const [mix, setMix] = useState(50);
  const onion = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    onion.current?.style.setProperty("--onion", String(mix / 100));
  }, [mix, mode]);
  const can = !!image.data;
  useEffect(() => {
    if (!can) return;
    const key = (e: KeyboardEvent) => {
      const el = e.target as HTMLElement | null;
      const typing = !!el && (el.isContentEditable || el.tagName === "TEXTAREA" || el.tagName === "SELECT" || (el.tagName === "INPUT" && (el as HTMLInputElement).type !== "range"));
      if (typing || e.defaultPrevented || e.metaKey || e.ctrlKey || e.altKey || e.code !== OVERLAY_KEY || document.querySelector("dialog[open]")) return;
      e.preventDefault();
      setMode((m) => (m === "side" ? "overlay" : "side"));
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, [can]);
  const frame = <DesignFrame repo={repo} id={feature.id} path={variant.path} title={variant.title} version={feature.updated_ms} large />;
  return (
    <section className={styles.result} aria-label={t("resultTitle")} data-source-compare>
      <div className={styles.resultHead}>
        <div className={styles.resultText}>
          <h3 className={styles.resultTitle}>{t("resultTitle")}</h3>
          <span className={styles.dropHelp}>{t("resultLead")}</span>
        </div>
        {image.data && (
          <span className={styles.segment} role="radiogroup" aria-label={t("mode")}>
            {(["side", "overlay"] as const).map((m) => (
              <button key={m} type="button" role="radio" aria-checked={mode === m} aria-keyshortcuts="O" className={mode === m ? styles.segOn : styles.seg} onClick={() => setMode(m)}>
                {t(m)}
              </button>
            ))}
          </span>
        )}
        {onEdit && (
          <Button kind="primary" title={t("editTitle")} icon={<Icon name="edit" size={13} />} onClick={onEdit}>
            {t("editThis")}
          </Button>
        )}
      </div>
      {mode === "side" || !image.data ? (
        <div className={styles.pair}>
          <figure className={styles.cell}>
            <figcaption className={styles.caption}>{t("image")}</figcaption>
            <div className={styles.shotBox}>{image.data ? <img className={styles.shot} src={image.data} alt={t("imageAlt")} /> : image.isError ? <p className={styles.gone}>{t("sourceGone")}</p> : null}</div>
          </figure>
          <figure className={styles.cell}>
            <figcaption className={styles.caption}>
              {t("design")} · {variant.title}
            </figcaption>
            {frame}
          </figure>
        </div>
      ) : (
        <>
          <div ref={onion} className={`${styles.shotBox} ${styles.onion}`}>
            <div className={styles.onionUnder} />
            <div className={styles.onionDesign}>{frame}</div>
            <img className={styles.onionImage} src={image.data} alt={t("imageAlt")} />
          </div>
          <label className={styles.mix}>
            <span>{t("mixImage")}</span>
            <input className={styles.range} type="range" min={0} max={100} value={mix} aria-label={t("mix")} onChange={(e) => setMix(Number(e.target.value))} />
            <span>{t("mixDesign")}</span>
          </label>
        </>
      )}
    </section>
  );
}
