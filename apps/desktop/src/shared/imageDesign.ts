import type { FeatureId } from "@threadline/api-client";
import { create } from "zustand";

/** An image a design can start from: a file on this Mac, or pixels from the clipboard, a drop or a screenshot. */
export type ImageSource = { name: string; path: string } | { name: string; dataUrl: string };

export const IMAGE_TYPES = ["png", "jpg", "jpeg", "webp", "gif"];
export const IMAGE_LIMIT = 20 * 1024 * 1024;

export type ImageProblem = "notImage" | "tooLarge" | "empty";

/** Why a dropped or pasted file can't start a design; null when it can. */
export function imageProblem(file: { name: string; type: string; size: number }): ImageProblem | null {
  const ext = file.name.includes(".") ? (file.name.split(".").pop() ?? "").toLowerCase() : "";
  const known = file.type ? /^image\/(png|jpeg|webp|gif)$/.test(file.type) : IMAGE_TYPES.includes(ext);
  if (!known) return "notImage";
  if (file.size === 0) return "empty";
  if (file.size > IMAGE_LIMIT) return "tooLarge";
  return null;
}

/** The first image among pasted or dropped items, when there is one. */
export function firstImage(files: Iterable<File>): File | null {
  for (const f of files) if (f.type.startsWith("image/") || IMAGE_TYPES.includes((f.name.split(".").pop() ?? "").toLowerCase())) return f;
  return null;
}

/** A name for the design a file starts: its own name without the extension, or "Screenshot" for pixels with none. */
export function imageTitle(name: string, fallback: string): string {
  const file = name.split(/[\\/]/).pop() ?? "";
  const stem = file.replace(/\.[a-z0-9]+$/i, "").trim();
  return !stem || /^(image|paste-\d+|design-source-\d+)$/i.test(stem) ? fallback : stem;
}

function readDataUrl(blob: Blob): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(new Error("read"));
    reader.readAsDataURL(blob);
  });
}

export const fileDataUrl = (file: Blob) => readDataUrl(file);

/** Any image the webview can draw, as PNG base64 without the `data:` head. */
export async function pngBase64(dataUrl: string): Promise<string> {
  if (dataUrl.startsWith("data:image/png;base64,")) return dataUrl.slice("data:image/png;base64,".length);
  const image = new Image();
  await new Promise<void>((resolve, reject) => {
    image.onload = () => resolve();
    image.onerror = () => reject(new Error("image"));
    image.src = dataUrl;
  });
  const canvas = document.createElement("canvas");
  canvas.width = image.naturalWidth;
  canvas.height = image.naturalHeight;
  canvas.getContext("2d")?.drawImage(image, 0, 0);
  return canvas.toDataURL("image/png").split(",")[1] ?? "";
}

const key = (repo: string, id: FeatureId) => `threadline.designImage.${repo}.${id}`;

/** The image kept for a feature whose spec isn't approved yet; it is rebuilt once the design step opens. */
export function waitingImage(repo: string, id: FeatureId): string | null {
  return localStorage.getItem(key(repo, id));
}

export function setWaitingImage(repo: string, id: FeatureId, path: string | null) {
  if (path) localStorage.setItem(key(repo, id), path);
  else localStorage.removeItem(key(repo, id));
}

type State = {
  /** The dialog is open; `image` is what it starts with, `feature` the one it is for when the place already knows. */
  request: { image: ImageSource | null; feature?: FeatureId } | null;
  open: (request?: { image?: ImageSource | null; feature?: FeatureId }) => void;
  close: () => void;
};

/** "Start a design from an image", asked for from the designs library, a map screen or the browser pane. */
export const useImageDesign = create<State>((set) => ({
  request: null,
  open: (request) => set({ request: { image: request?.image ?? null, feature: request?.feature } }),
  close: () => set({ request: null }),
}));
