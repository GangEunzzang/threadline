import type { FeatureView, Link, LinkKind } from "@threadline/api-client";

const KEY = /^[A-Za-z][A-Za-z0-9]{1,9}-\d{1,7}$/;

/** Whether typed text is one pull request or issue address, an issue key like ABC-123, or #12: worth asking the service about. */
export function pastedLink(text: string): boolean {
  const s = text.trim();
  if (!s || /\s/.test(s)) return false;
  if (/^https?:\/\/[^/]+\/.+/i.test(s)) return true;
  if (/^#\d{1,7}$/.test(s)) return true;
  return KEY.test(s) && !/^feat-/i.test(s);
}

/** An address without its scheme, for a row that has little room. */
export function shortUrl(url: string): string {
  return url.replace(/^https?:\/\/(www\.)?/i, "").replace(/\/$/, "");
}

export type Shown = { url: string; kind: LinkKind; label: string; detail: string; removable: boolean };

/** Everything a feature is tied to, in the order people look for it: its issue, its pull request, then what was attached. */
export function linksOf(f: Pick<FeatureView, "issue" | "shipped" | "references">): Shown[] {
  const out: Shown[] = [];
  if (f.issue) out.push({ url: f.issue.url, kind: "issue", label: `${f.issue.key} · ${f.issue.title}`, detail: shortUrl(f.issue.url), removable: false });
  const pr = f.shipped?.url;
  if (pr) out.push({ url: pr, kind: "pull_request", label: `#${pr.replace(/\/$/, "").split("/").pop() ?? ""}`, detail: shortUrl(pr), removable: false });
  for (const r of f.references ?? []) {
    if (out.some((o) => o.url === r.url)) continue;
    out.push({ url: r.url, kind: r.kind, label: [r.key, r.title].filter(Boolean).join(" · ") || shortUrl(r.url), detail: r.key || r.title ? shortUrl(r.url) : "", removable: true });
  }
  return out;
}

/** What a link is called in a sentence: "pull request #12", "issue ABC-123". */
export function linkName(link: Link, words: Record<LinkKind, string>): string {
  return [words[link.kind], link.key].filter(Boolean).join(" ");
}
