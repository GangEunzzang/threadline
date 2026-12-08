import type { KeyboardEvent } from "react";

export function isSendKey(e: KeyboardEvent<HTMLTextAreaElement>): boolean {
  if (e.key !== "Enter" || e.shiftKey || e.altKey) return false;
  if (e.nativeEvent.isComposing || e.keyCode === 229) return false;
  return true;
}
