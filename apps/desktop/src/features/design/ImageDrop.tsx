import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState, type DragEvent } from "react";
import { useT } from "../../shared/i18n";
import { fileDataUrl, firstImage, imageProblem, imageTitle, type ImageSource } from "../../shared/imageDesign";
import { Notice } from "../../shared/Notice";
import { imageText } from "./imageText";
import styles from "./ImageDesign.module.css";

type Picked = Extract<ImageSource, { dataUrl: string }>;

/** Reads the image a person pasted, dropped or chose, or says in words why it can't be used. */
export function useImageIntake(onImage: (image: Picked) => void) {
  const t = useT(imageText);
  const [problem, setProblem] = useState<string | null>(null);
  const take = (file: File | null, fallback: string) => {
    if (!file) return setProblem(t("notImage"));
    const why = imageProblem(file);
    if (why) return setProblem(t(why));
    setProblem(null);
    fileDataUrl(file).then(
      (dataUrl) => onImage({ name: imageTitle(file.name, fallback), dataUrl }),
      () => setProblem(t("unreadable")),
    );
  };
  return { problem, clear: () => setProblem(null), take };
}

/** Pasting an image anywhere on the page starts from it, unless the person is typing text. */
export function usePasteImage(on: boolean, take: (file: File | null, fallback: string) => void, fallback: string) {
  const latest = useRef(take);
  useEffect(() => {
    latest.current = take;
  });
  useEffect(() => {
    if (!on) return;
    const paste = (e: ClipboardEvent) => {
      const data = e.clipboardData;
      if (e.defaultPrevented || !data || data.getData("text/plain")) return;
      const image = firstImage(Array.from(data.files));
      if (!image) return;
      e.preventDefault();
      latest.current(image, fallback);
    };
    document.addEventListener("paste", paste);
    return () => document.removeEventListener("paste", paste);
  }, [on, fallback]);
}

function useDropZone(take: (file: File | null, fallback: string) => void, fallback: string) {
  const [over, setOver] = useState(false);
  return {
    over,
    handlers: {
      onDragOver: (e: DragEvent) => {
        if (!Array.from(e.dataTransfer.types).includes("Files")) return;
        e.preventDefault();
        setOver(true);
      },
      onDragLeave: () => setOver(false),
      onDrop: (e: DragEvent) => {
        e.preventDefault();
        setOver(false);
        take(firstImage(Array.from(e.dataTransfer.files)), fallback);
      },
    },
  };
}

function FileInput({ id, onFile }: { id: string; onFile: (file: File) => void }) {
  return (
    <input
      id={id}
      className={styles.file}
      type="file"
      accept="image/png,image/jpeg,image/webp,image/gif"
      tabIndex={-1}
      aria-hidden
      onChange={(e) => {
        const file = e.target.files?.[0];
        e.target.value = "";
        if (file) onFile(file);
      }}
    />
  );
}

/** A quiet row in the Design step: paste, drop or choose an image and the dialog opens with it. */
export function ImageDropRow({ onImage, paste }: { onImage: (image: Picked) => void; paste: boolean }) {
  const t = useT(imageText);
  const intake = useImageIntake(onImage);
  const drop = useDropZone(intake.take, t("screenshot"));
  usePasteImage(paste, intake.take, t("pasted"));
  const input = useRef<HTMLDivElement>(null);
  return (
    <>
      <div ref={input} className={`${styles.drop} ${drop.over ? styles.dropOver : ""}`} data-image-drop {...drop.handlers}>
        <span className={styles.dropTile}>
          <Icon name="image" size={16} />
        </span>
        <span className={styles.dropText}>
          <span className={styles.dropTitle}>{drop.over ? t("dropHere") : t("dropTitle")}</span>
          <span className={styles.dropHelp}>{t("dropHelp")}</span>
        </span>
        <FileInput id="design-image-file" onFile={(f) => intake.take(f, t("screenshot"))} />
        <Button onClick={() => input.current?.querySelector("input")?.click()}>{t("choose")}</Button>
      </div>
      {intake.problem && <Notice onDismiss={intake.clear}>{intake.problem}</Notice>}
    </>
  );
}

/** The image side of the dialog: what was picked, or the place to paste, drop or choose one. */
export function ImageStage({ image, onImage }: { image: ImageSource | null; onImage: (image: Picked | null) => void }) {
  const t = useT(imageText);
  const intake = useImageIntake(onImage);
  const drop = useDropZone(intake.take, t("screenshot"));
  usePasteImage(true, intake.take, t("pasted"));
  const box = useRef<HTMLDivElement>(null);
  const choose = () => box.current?.querySelector("input")?.click();
  const src = image && "dataUrl" in image ? image.dataUrl : null;
  return (
    <>
      <div ref={box} className={`${styles.stage} ${src ? styles.stageFilled : ""} ${drop.over ? styles.dropOver : ""}`} data-image-drop {...drop.handlers}>
        <FileInput id="design-image-file-dialog" onFile={(f) => intake.take(f, t("screenshot"))} />
        {src ? (
          <img className={styles.preview} src={src} alt={t("imageAlt")} />
        ) : (
          <div className={styles.stageEmpty}>
            <span className={styles.dropTile}>
              <Icon name="image" size={16} />
            </span>
            <span className={styles.dropTitle}>{drop.over ? t("dropHere") : t("dropTitle")}</span>
            <span className={styles.dropHelp}>{t("dropHelp")}</span>
            <Button onClick={choose}>{t("choose")}</Button>
          </div>
        )}
      </div>
      {src && (
        <div className={styles.stageBar}>
          <span className={styles.stageName}>{image?.name}</span>
          <Button kind="ghost" onClick={choose}>
            {t("replace")}
          </Button>
        </div>
      )}
      {intake.problem && <Notice onDismiss={intake.clear}>{intake.problem}</Notice>}
    </>
  );
}
