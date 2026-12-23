import type { OffSystem } from "@threadline/api-client";

/** The scan stops after this many places, so a list this long may be longer. */
export const OFF_SCAN_CAP = 50;

export type OffValue = { value: string; file: string; line: number; nearest: string | null; places: number };

/** One entry per value, in the order first seen, with the first place it is used and how many places use it. */
export function offSystemValues(found: OffSystem[]): OffValue[] {
  const byValue = new Map<string, OffValue>();
  for (const o of found) {
    const key = o.value.toUpperCase();
    const have = byValue.get(key);
    if (have) have.places += 1;
    else byValue.set(key, { value: o.value, file: o.file, line: o.line, nearest: o.nearest, places: 1 });
  }
  return [...byValue.values()];
}
