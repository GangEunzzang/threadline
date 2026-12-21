import type { Align, Box, Handle } from "./geometry";
import type { StylePatch } from "./style";

/** What the page says about an element's box, read once from its computed style. */
export type BoxInfo = {
  position: string;
  display: string;
  boxSizing: string;
  padX: number;
  padY: number;
  borderX: number;
  borderY: number;
  parentDisplay: string;
  parentDirection: string;
  flexGrow: number;
  flexBasis: string;
  /** It is as wide as its parent lets it be. */
  fills: boolean;
  /** Computed `left` and `top` in pixels, for a positioned element. */
  left: number;
  top: number;
};

export const isFree = (info: BoxInfo) => info.position === "absolute" || info.position === "fixed";
const inFlex = (info: BoxInfo) => info.parentDisplay === "flex" || info.parentDisplay === "inline-flex";
const mainIsX = (info: BoxInfo) => !info.parentDirection.startsWith("column");

const px = (n: number) => `${Math.round(n)}px`;

function size(border: number, info: BoxInfo, axis: "x" | "y"): string {
  const extra = info.boxSizing === "border-box" ? 0 : axis === "x" ? info.padX + info.borderX : info.padY + info.borderY;
  return px(Math.max(0, border - extra));
}

/** The declarations a resize writes: flex-basis for an item its row stretches, width and height otherwise, plus the corner it moved for a positioned element. */
export function resizePatch(info: BoxInfo, from: Box, to: Box, handle: Handle): StylePatch {
  const patch: StylePatch = {};
  const stretched = inFlex(info) && (info.flexGrow > 0 || (info.flexBasis !== "auto" && info.flexBasis !== "content"));
  const wide = Math.round(to.width) !== Math.round(from.width) && /[ew]/.test(handle);
  const tall = Math.round(to.height) !== Math.round(from.height) && /[ns]/.test(handle);
  const basis = (axis: "x" | "y") => stretched && (axis === "x") === mainIsX(info);
  if (wide) {
    if (basis("x")) Object.assign(patch, { "flex-basis": size(to.width, info, "x"), "flex-grow": "0" });
    else patch.width = size(to.width, info, "x");
  }
  if (tall) {
    if (basis("y")) Object.assign(patch, { "flex-basis": size(to.height, info, "y"), "flex-grow": "0" });
    else patch.height = size(to.height, info, "y");
  }
  if (isFree(info)) {
    if (Math.round(to.left) !== Math.round(from.left)) patch.left = px(info.left + to.left - from.left);
    if (Math.round(to.top) !== Math.round(from.top)) patch.top = px(info.top + to.top - from.top);
  }
  return patch;
}

/** A positioned element moved by (dx, dy). */
export function movePatch(info: BoxInfo, dx: number, dy: number): StylePatch {
  const patch: StylePatch = {};
  if (Math.round(dx) !== 0) Object.assign(patch, { left: px(info.left + dx), right: "auto" });
  if (Math.round(dy) !== 0) Object.assign(patch, { top: px(info.top + dy), bottom: "auto" });
  return patch;
}

const BLOCK: Record<string, string> = { inline: "block", "inline-block": "block", "inline-flex": "flex", "inline-grid": "grid" };

/** Lines an element in the page flow up inside its parent, by the means its layout offers; `null` when the layout has no such direction. */
export function alignPatch(info: BoxInfo, how: Align): StylePatch | null {
  const horizontal = how === "left" || how === "center" || how === "right";
  const flex = inFlex(info);
  const self = { left: "flex-start", top: "flex-start", center: "center", middle: "center", right: "flex-end", bottom: "flex-end" }[how];
  if (flex && horizontal !== mainIsX(info)) return { "align-self": self };
  if (flex || info.parentDisplay === "grid") {
    if (info.parentDisplay === "grid") return horizontal ? { "justify-self": self.replace("flex-", "") } : { "align-self": self.replace("flex-", "") };
    const [a, b] = horizontal ? ["margin-left", "margin-right"] : ["margin-top", "margin-bottom"];
    const start = how === "left" || how === "top";
    const end = how === "right" || how === "bottom";
    return { [a!]: start ? "0" : "auto", [b!]: end ? "0" : "auto" };
  }
  if (!horizontal) return null;
  const patch: StylePatch = { "margin-left": how === "left" ? "0" : "auto", "margin-right": how === "right" ? "0" : "auto" };
  const block = BLOCK[info.display];
  if (block) Object.assign(patch, { display: block, width: "fit-content" });
  else if (info.fills) patch.width = "fit-content";
  return patch;
}
