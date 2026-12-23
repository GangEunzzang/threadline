import type { Token, Tokens } from "marked";

const METHOD = /^(GET|POST|PUT|PATCH|DELETE|HEAD|OPTIONS|ANY|WS)\s+(\S.*)$/;
const METHODS = new Set(["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "ANY", "WS"]);

const plain = (tokens: Token[]): string => tokens.map((t) => ("tokens" in t && t.tokens ? plain(t.tokens) : "text" in t ? String(t.text) : "")).join("");

export type Lone = { kind: "code" | "link" | "text"; text: string; href?: string; title?: string | null };

/** A cell that holds one name and nothing else (a code span, a link with no spaces): it can be cut in the middle instead of wrapping. */
export function loneToken(tokens: Token[]): Lone | null {
  const real = tokens.filter((t) => !(t.type === "text" && !String((t as Tokens.Text).text).trim()));
  const tok = real.length === 1 ? real[0] : undefined;
  if (!tok) return null;
  if (tok.type === "codespan") return { kind: "code", text: String((tok as Tokens.Codespan).text) };
  if (tok.type === "link") {
    const l = tok as Tokens.Link;
    const text = plain(l.tokens).trim();
    return text && !/\s/.test(text) ? { kind: "link", text, href: l.href, title: l.title } : null;
  }
  return null;
}

export type Routes = { rows: { method: string; path: Lone; rest: Tokens.TableCell[] }[] };

/**
 * A table that lists endpoints, read as method, path and what else each row says: either a method column and a path
 * column (`GET | /orders | …`) or both in the first cell (`GET /orders`). Null for any other table.
 */
export function routesOf(table: Tokens.Table): Routes | null {
  if (table.rows.length === 0) return null;
  const rows: Routes["rows"] = [];
  let split: boolean | null = null;
  for (const row of table.rows) {
    const first = row[0];
    if (!first) return null;
    const text = plain(first.tokens).trim();
    if (METHODS.has(text) && row[1]) {
      const path = loneToken(row[1].tokens) ?? { kind: "text" as const, text: plain(row[1].tokens).trim() };
      if (split === true || !path.text || /\s/.test(path.text)) return null;
      split = false;
      rows.push({ method: text, path, rest: row.slice(2) });
      continue;
    }
    const lone = loneToken(first.tokens);
    const route = lone?.kind === "code" ? METHOD.exec(lone.text) : null;
    if (!route || split === false) return null;
    split = true;
    rows.push({ method: route[1] ?? "", path: { kind: "text", text: route[2] ?? "" }, rest: row.slice(1) });
  }
  return { rows };
}

const ATTRIBUTES = new Set(["Attributes", "속성"]);

export type Fields = { rows: { name: string; kind: string; facts: Tokens.TableCell | null }[] };

/**
 * A table of named things with a type each and what else is known about them in a third column headed Attributes
 * (the columns of a database table in the generated reference). Null for any other table.
 */
export function fieldsOf(table: Tokens.Table): Fields | null {
  if (table.header.length !== 3 || table.rows.length === 0 || !ATTRIBUTES.has(plain(table.header[2]?.tokens ?? []).trim())) return null;
  const rows: Fields["rows"] = [];
  for (const row of table.rows) {
    const name = loneToken(row[0]?.tokens ?? []);
    if (name?.kind !== "code") return null;
    const kind = loneToken(row[1]?.tokens ?? []);
    const facts = row[2];
    rows.push({ name: name.text, kind: kind?.kind === "code" ? kind.text : plain(row[1]?.tokens ?? []).trim(), facts: facts && facts.text.trim() !== "" ? facts : null });
  }
  return { rows };
}
