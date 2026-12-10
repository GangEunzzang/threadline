/** A comment's text without the HTML comments and tags bots leave in it; quote marks go too, as comments show as plain Markdown. */
export function readable(body: string): string {
  const text = body
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<\/?[a-zA-Z][^>]*>/g, "")
    .split("\n")
    .map((l) => l.replace(/^\s*(?:>\s?)+/, ""))
    .join("\n");
  return text.replace(/\n\s*\n\s*\n+/g, "\n\n").trim();
}

/** Long comments start folded. */
export function isLong(text: string): boolean {
  return text.length > 600 || text.split("\n").length > 10;
}
