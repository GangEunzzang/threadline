/** What was typed and not yet saved, kept in this browser profile so a crash or a closed window never loses it. */
export type Draft = { text: string; at: number };

const key = (repo: string, path: string) => `threadline.docs.draft:${repo}:${path}`;

export function readDraft(repo: string, path: string): Draft | null {
  try {
    const raw = localStorage.getItem(key(repo, path));
    const d = raw ? (JSON.parse(raw) as Draft) : null;
    return d && typeof d.text === "string" && typeof d.at === "number" ? d : null;
  } catch {
    return null;
  }
}

export function writeDraft(repo: string, path: string, text: string): void {
  try {
    localStorage.setItem(key(repo, path), JSON.stringify({ text, at: Date.now() } satisfies Draft));
  } catch {
    // Storage is full or off: saving to the file is still tried.
  }
}

export function clearDraft(repo: string, path: string): void {
  localStorage.removeItem(key(repo, path));
}

/** The same hash the service gives a doc's text: FNV-1a over its UTF-8 bytes. */
export function contentHash(text: string): string {
  let h = 0xcbf29ce484222325n;
  for (const b of new TextEncoder().encode(text)) h = ((h ^ BigInt(b)) * 0x100000001b3n) & 0xffffffffffffffffn;
  return h.toString(16).padStart(16, "0");
}

/** The address of `to` as a link written in `from`, both paths from the repository's root. */
export function relativeLink(from: string, to: string): string {
  const a = from.split("/").slice(0, -1);
  const b = to.split("/");
  let same = 0;
  while (same < a.length && same < b.length - 1 && a[same] === b[same]) same++;
  const up = a.length - same;
  const rest = b.slice(same).join("/");
  return up === 0 ? `./${rest}` : `${"../".repeat(up)}${rest}`;
}

/** The latest value of something a long-lived object needs to call, such as a prop of the component that made it. */
export function latest<T>(first: T): { get: () => T; set: (next: T) => void } {
  let value = first;
  return { get: () => value, set: (next) => void (value = next) };
}
