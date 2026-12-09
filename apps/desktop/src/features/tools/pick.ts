import type { Box } from "../../shared/composerRefs";

export type Picked = {
  selector: string;
  tag: string;
  text: string;
  box: Box;
  scroll: { x: number; y: number };
  viewport: { width: number; height: number };
  url: string;
  /** The element drawn by the page itself, as it looks now, when the page could. */
  png: string | null;
};

/** Reads a message from the picker script in the preview; anything else is ignored. */
export function readPicked(data: unknown): Picked | null {
  if (!data || typeof data !== "object") return null;
  const d = data as Record<string, unknown>;
  const box = d.box as Box | undefined;
  const viewport = d.viewport as Picked["viewport"] | undefined;
  if (d.threadline !== "picked" || typeof d.selector !== "string" || typeof d.url !== "string" || !box || !viewport) return null;
  const num = (n: unknown) => (typeof n === "number" && Number.isFinite(n) ? Math.round(n) : 0);
  const scroll = (d.scroll as Picked["scroll"] | undefined) ?? { x: 0, y: 0 };
  return {
    selector: d.selector.slice(0, 500),
    tag: typeof d.tag === "string" ? d.tag : "",
    text: typeof d.text === "string" ? d.text.slice(0, 200) : "",
    box: { x: num(box.x), y: num(box.y), width: num(box.width), height: num(box.height) },
    scroll: { x: num(scroll.x), y: num(scroll.y) },
    viewport: { width: Math.max(1, num(viewport.width)), height: Math.max(1, num(viewport.height)) },
    url: d.url,
    png: typeof d.png === "string" && d.png.startsWith("data:image/png;base64,") ? d.png.slice("data:image/png;base64,".length) : null,
  };
}

/** The window to screenshot so the element is inside it, at the page's top-left scroll position. */
export function shotSize(p: Picked): { width: number; height: number } {
  return { width: p.viewport.width, height: Math.min(8000, Math.max(p.viewport.height, p.scroll.y + p.box.y + p.box.height + 16)) };
}

/** The part of the screenshot to keep: the element with a little room around it, inside the image. */
export function cropRect(p: Picked, image: { width: number; height: number }, pad = 12): Box {
  const x = Math.max(0, p.box.x + p.scroll.x - pad);
  const y = Math.max(0, p.box.y + p.scroll.y - pad);
  const right = Math.min(image.width, p.box.x + p.scroll.x + p.box.width + pad);
  const bottom = Math.min(image.height, p.box.y + p.scroll.y + p.box.height + pad);
  return { x, y, width: Math.max(1, right - x), height: Math.max(1, bottom - y) };
}

export async function crop(pngBase64: string, rect: Box): Promise<string> {
  const img = new Image();
  img.src = `data:image/png;base64,${pngBase64}`;
  await img.decode();
  const r = cropRect({ box: rect, scroll: { x: 0, y: 0 } } as Picked, { width: img.naturalWidth, height: img.naturalHeight }, 0);
  const canvas = document.createElement("canvas");
  canvas.width = r.width;
  canvas.height = r.height;
  canvas.getContext("2d")?.drawImage(img, r.x, r.y, r.width, r.height, 0, 0, r.width, r.height);
  return canvas.toDataURL("image/png").replace(/^data:image\/png;base64,/, "");
}
