import { withoutBlocks } from "./agentText";

/**
 * Agent or spec text for a place that shows plain text only (a row title, a tooltip, a notification):
 * the words without code fences, backticks, emphasis marks, bullets, task boxes, heading marks or link targets.
 */
export function plainText(markdown: string, { oneLine = true }: { oneLine?: boolean } = {}): string {
  const lines = withoutBlocks(markdown)
    .replace(/\r\n/g, "\n")
    .replace(/```[^\n]*\n?/g, "")
    .split("\n")
    .map((line) =>
      line
        .replace(/^\s*#{1,6}\s+/, "")
        .replace(/^\s*>\s?/, "")
        .replace(/^\s*(?:[-*+]|\d+\.)\s+/, "")
        .replace(/^\[[ xX]\]\s+/, "")
        .replace(/!?\[([^\]]*)\]\([^)]*\)/g, "$1")
        .replace(/`([^`]+)`/g, "$1")
        .replace(/\*\*([^*]+)\*\*/g, "$1")
        .replace(/~~([^~]+)~~/g, "$1")
        .replace(/(?<![\w*])\*(?![\s*])([^*\n]*[^\s*])\*(?![\w*])/g, "$1")
        .replace(/(?<![\w_])_(?![\s_])([^_\n]*[^\s_])_(?![\w_])/g, "$1")
        .replace(/^\|?\s*:?-{2,}:?\s*(\|\s*:?-{2,}:?\s*)*\|?$/, "")
        .trimEnd(),
    );
  const text = lines.join("\n").replace(/\n{3,}/g, "\n\n").trim();
  return oneLine ? text.replace(/\s+/g, " ") : text;
}
