// Ground truth the real-use harness works out by itself, with none of Threadline's code: what it compares the screens to.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { dirname, join, posix } from "node:path";

const SKIP = new Set([".git", "node_modules", ".venv", "venv", "env", "site-packages", "dist", "build", "out", "target", "vendor", "coverage", "__pycache__", "migrations", "versions", "threadline", ".threadline", "tests", "test", "__tests__", "e2e", "fixtures", "testdata", "static", "assets", "public", "tmp", "log", "logs", "generated", "Pods"]);
const CODE = /\.(py|js|ts|mjs|cjs|java|kt)$/;
const VERBS = ["get", "post", "put", "patch", "delete", "head", "options"];

export const git = (cwd, ...args) => execFileSync("git", args, { cwd, encoding: "utf8", stdio: ["ignore", "pipe", "pipe"], maxBuffer: 64 * 1024 * 1024 }).trim();

/** A Python file named like a test that holds some: `test_taking.py` can also be the router of a test someone takes. */
const holdsTests = (path) => /(^|\/)(test_[^/]*|[^/]*_test)\.py$/.test(path) && /\bimport pytest\b|\bfrom pytest\b|@pytest\.|\bunittest\b/.test(readFileSync(path, "utf8"));

/** Source files by path from the repository root, with their text. */
export function sources(repo) {
  const out = [];
  const walk = (dir, depth) => {
    if (depth > 14) return;
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      if (e.isDirectory()) {
        if (!SKIP.has(e.name) && !e.name.startsWith(".")) walk(join(dir, e.name), depth + 1);
      } else if (e.isFile() && CODE.test(e.name) && !/(\.test\.|\.spec\.|\.d\.ts$|^conftest\.py$)/.test(e.name) && !holdsTests(join(dir, e.name))) {
        const path = join(dir, e.name);
        if (statSync(path).size < 700_000) out.push({ rel: posix.normalize(path.slice(repo.length + 1).replaceAll("\\", "/")), text: readFileSync(path, "utf8") });
      }
    }
  };
  walk(repo, 0);
  return out;
}

/** The text between the bracket at `open` and its match, skipping strings and Python comments (only Python is read with it). */
export function balanced(text, open) {
  const pairs = { "(": ")", "[": "]", "{": "}" };
  const close = pairs[text[open]];
  if (!close) return null;
  let depth = 0;
  for (let i = open; i < text.length && i - open < 20_000; i++) {
    const c = text[i];
    if (c === '"' || c === "'") {
      const triple = text.startsWith(c.repeat(3), i);
      const q = triple ? c.repeat(3) : c;
      let j = i + q.length;
      while (j < text.length && !text.startsWith(q, j)) j += text[j] === "\\" ? 2 : 1;
      i = j + q.length - 1;
      continue;
    }
    if (c === "#") {
      const nl = text.indexOf("\n", i);
      i = nl < 0 ? text.length : nl;
      continue;
    }
    if (c === text[open]) depth++;
    else if (c === close && --depth === 0) return { inner: text.slice(open + 1, i), end: i + 1 };
  }
  return null;
}

export function splitTop(s) {
  const out = [];
  let depth = 0;
  let start = 0;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (c === '"' || c === "'") {
      let j = i + 1;
      while (j < s.length && s[j] !== c) j += s[j] === "\\" ? 2 : 1;
      i = j;
    } else if ("([{".includes(c)) depth++;
    else if (")]}".includes(c)) depth--;
    else if (c === "," && depth === 0) {
      out.push(s.slice(start, i));
      start = i + 1;
    }
  }
  out.push(s.slice(start));
  return out.map((p) => p.trim()).filter(Boolean);
}

const literal = (s) => /^[rRbBfF]{0,2}(["'`])((?:\\.|(?!\1).)*)\1/.exec(s.trim())?.[2] ?? null;
const lineAt = (text, i) => text.slice(0, i).split("\n").length;

/** The file's own string constants, those joined from others included: `_ONE = _ALL + "/{id}"`. */
function constants(text) {
  const known = new Map();
  for (let round = 0; round < 4; round++) {
    for (const m of text.matchAll(/^(\w+)\s*(?::\s*\w+\s*)?=\s*([^\n#]+)$/gm)) {
      const value = written(m[2], known);
      if (value !== null) known.set(m[1], value);
    }
  }
  return known;
}

/** What a string expression comes to, or null. */
function written(expr, known) {
  const parts = expr.split(/\s\+\s/).map((p) => p.trim());
  const values = parts.map((p) => (/^\w+$/.test(p) && known.has(p) ? known.get(p) : /^[fF]["']/.test(p) ? literal(p)?.replace(/\{\{(.*?)\}\}|\{(\w+)\}/g, (_, own, name) => (own ? `{${own}}` : (known.get(name) ?? "\0"))) : literal(p)));
  return values.every((v) => typeof v === "string" && !v.includes("\0")) ? values.join("") : null;
}

/** Every route the source declares, found by pattern alone: `{ file, line, method, route, owner }`. */
export function routeGrep(files) {
  const routes = [];
  for (const { rel, text } of files) {
    if (rel.endsWith(".py")) {
      const known = constants(text);
      const re = /^[ \t]*@?([\w.]+)\.(get|post|put|patch|delete|head|options|api_route|route|add_api_route)\(/gm;
      for (let m; (m = re.exec(text)); ) {
        const call = balanced(text, m.index + m[0].length - 1);
        if (!call) continue;
        if (!m[0].trim().startsWith("@") && m[2] !== "add_api_route") continue;
        const args = splitTop(call.inner);
        const first = args.find((a) => !/^\w+\s*=[^=]/.test(a));
        const route = written(first ?? "", known) ?? literal(args.find((a) => /^(path|rule)\s*=/.test(a))?.split("=").slice(1).join("=") ?? "") ?? "";
        const listed = args.find((a) => /^methods\s*=/.test(a));
        const methods = VERBS.includes(m[2]) ? [m[2]] : listed ? [...listed.matchAll(/["'](\w+)["']/g)].map((x) => x[1].toLowerCase()) : ["get"];
        for (const method of methods) routes.push({ file: rel, line: lineAt(text, m.index + m[0].search(/\S/)), method: method.toUpperCase(), route, owner: m[1] });
      }
    } else if (/\.(ts|js|mjs|cjs)$/.test(rel)) {
      for (const m of text.matchAll(/^[ \t]*@(Get|Post|Put|Patch|Delete|Head|Options)\(/gm)) routes.push({ file: rel, line: lineAt(text, m.index), method: m[1].toUpperCase(), route: null, owner: "" });
      if (!/@nestjs\//.test(text)) for (const m of text.matchAll(/\b(\w*[Rr]outer|app|api|server)\.(get|post|put|patch|delete)\(\s*["'`]\//g)) routes.push({ file: rel, line: lineAt(text, m.index), method: m[2].toUpperCase(), route: null, owner: m[1] });
    } else {
      for (const m of text.matchAll(/^[ \t]*@(Get|Post|Put|Patch|Delete)Mapping\b/gm)) routes.push({ file: rel, line: lineAt(text, m.index), method: m[1].toUpperCase(), route: null, owner: "" });
    }
  }
  return routes;
}

function pyImports(text) {
  const out = new Map();
  for (const m of text.matchAll(/^from\s+([\w.]+)\s+import\s+(\([^)]*\)|[^\n]+)/gm)) {
    for (const part of m[2].replace(/[()]/g, " ").split(",")) {
      const [name, alias] = part.split("#")[0].trim().split(/\s+as\s+/);
      if (name) out.set((alias ?? name).trim(), { module: m[1], name: name.trim() });
    }
  }
  for (const m of text.matchAll(/^import\s+([\w.]+)\s+as\s+(\w+)/gm)) out.set(m[2], { module: m[1], name: null });
  return out;
}

/**
 * FastAPI routers and where each is included, resolved a second way: every full prefix a router variable can have.
 * Returns `prefixes(file, var)`: a list of prefixes, or null when an include could not be followed.
 */
export function fastapiPrefixes(files) {
  const py = files.filter((f) => f.rel.endsWith(".py"));
  const byModule = new Map();
  for (const f of py) {
    const parts = f.rel.replace(/\.py$/, "").replace(/\/__init__$/, "").split("/");
    for (let i = 0; i < parts.length; i++) {
      const key = parts.slice(i).join(".");
      if (!byModule.has(key)) byModule.set(key, []);
      byModule.get(key).push(f.rel);
    }
  }
  const moduleFile = (module, from) => {
    if (module.startsWith(".")) {
      const dots = module.match(/^\.+/)[0].length;
      const dir = from.split("/").slice(0, -dots);
      const rest = module.slice(dots).replaceAll(".", "/");
      const base = [...dir, rest].filter(Boolean).join("/");
      return py.find((f) => f.rel === `${base}.py` || f.rel === `${base}/__init__.py`)?.rel ?? null;
    }
    const found = byModule.get(module);
    if (!found) return null;
    const shared = (rel) => rel.split("/").findIndex((p, i) => p !== from.split("/")[i]);
    return [...found].sort((a, b) => shared(b) - shared(a) || a.length - b.length)[0];
  };
  const routers = new Map();
  const includes = [];
  const imports = new Map();
  const key = (file, name) => `${file}\0${name}`;
  for (const { rel, text } of py) {
    imports.set(rel, pyImports(text));
    for (const m of text.matchAll(/^[ \t]*(\w+)\s*(?::\s*[\w.]+\s*)?=\s*(?:fastapi\.)?(APIRouter|FastAPI)\(/gm)) {
      const call = balanced(text, m.index + m[0].length - 1);
      const prefix = splitTop(call?.inner ?? "").find((a) => /^prefix\s*=/.test(a));
      routers.set(key(rel, m[1]), { prefix: prefix ? literal(prefix.replace(/^prefix\s*=/, "")) : "" });
    }
    for (const m of text.matchAll(/(\w+)\.include_router\(/g)) {
      const call = balanced(text, m.index + m[0].length - 1);
      if (!call) continue;
      const args = splitTop(call.inner);
      const prefix = args.find((a) => /^prefix\s*=/.test(a));
      includes.push({ file: rel, parent: m[1], child: args[0], prefix: prefix ? literal(prefix.replace(/^prefix\s*=/, "")) : "" });
    }
  }
  const resolve = (file, expr, depth = 0) => {
    if (depth > 6 || !expr) return null;
    const [head, ...rest] = expr.trim().split(".");
    if (!rest.length) {
      if (routers.has(key(file, head))) return key(file, head);
      const imp = imports.get(file)?.get(head);
      if (!imp?.name) return null;
      const from = moduleFile(imp.module, file);
      if (from) return resolve(from, imp.name, depth + 1);
      return null;
    }
    const imp = imports.get(file)?.get(head);
    if (!imp) return null;
    const module = [imp.module, imp.name, ...rest.slice(0, -1)].filter(Boolean).join(".");
    const from = moduleFile(module, file) ?? moduleFile([imp.module, ...rest.slice(0, -1)].join("."), file);
    return from ? resolve(from, rest.at(-1), depth + 1) : null;
  };
  const parents = new Map();
  const unknown = new Set();
  let unresolved = false;
  for (const inc of includes) {
    const child = resolve(inc.file, inc.child);
    const parent = resolve(inc.file, inc.parent);
    if (!child || !parent || inc.prefix === null) {
      unresolved = true;
      if (child && inc.prefix === null) unknown.add(child);
      continue;
    }
    if (!parents.has(child)) parents.set(child, []);
    parents.get(child).push({ parent, prefix: inc.prefix });
  }
  const prefixes = (k, depth = 0) => {
    const own = routers.get(k)?.prefix;
    if (own == null || unknown.has(k) || depth > 8) return null;
    const above = parents.get(k);
    if (!above) return [own];
    const out = [];
    for (const { parent, prefix } of above) {
      const up = prefixes(parent, depth + 1);
      if (!up) return null;
      for (const u of up) out.push(u + prefix + own);
    }
    return out;
  };
  return { prefixes: (file, name) => (routers.has(key(file, name)) ? prefixes(key(file, name)) : null), unresolved };
}

const normPath = (p) => "/" + p.split("/").filter(Boolean).map((s) => (/^[{:<]/.test(s) ? "{}" : s)).join("/");

/** Whether `shown` (a full path Threadline lists) is what the source at `route` says, by the second resolver. */
export function checkPath(shown, grep, resolver) {
  if (grep.route == null) return { ok: true, how: "not resolved independently" };
  const expected = resolver.prefixes(grep.file, grep.owner);
  if (expected) {
    const want = expected.map((p) => normPath(p + grep.route));
    return { ok: want.includes(normPath(shown)), how: "resolved through include_router", want };
  }
  return { ok: normPath(shown).endsWith(normPath(grep.route) === "/" ? "" : normPath(grep.route)), how: "route suffix only" };
}

const INJECTED_TYPES = ["Request", "Response", "BackgroundTasks", "WebSocket", "HTTPConnection", "SecurityScopes", "Session", "AsyncSession"];

/** Names bound at module level to a dependency: `CurrentUser = Annotated[User, Depends(...)]`, `Db = Depends(get_db)`. */
export function dependencyAliases(files) {
  const out = new Set();
  for (const { rel, text } of files) {
    if (!rel.endsWith(".py")) continue;
    for (const m of text.matchAll(/^(?:type\s+)?(\w+)\s*(?::\s*[\w.]+\s*)?=\s*(?:typing\.)?(Annotated\[|Depends\(|Security\()/gm)) {
      const call = balanced(text, m.index + m[0].length - 1);
      if (m[2] !== "Annotated[" || /\b(Depends|Security)\s*\(/.test(call?.inner ?? "")) out.add(m[1]);
    }
  }
  return out;
}

/** Classes that are request bodies: pydantic models and their subclasses. */
export function requestModels(files) {
  const classes = [];
  for (const { rel, text } of files) if (rel.endsWith(".py")) for (const m of text.matchAll(/^class\s+(\w+)\(([^)]*)\)/gm)) classes.push({ name: m[1], bases: m[2].split(",").map((b) => b.trim().split(".").pop()) });
  const models = new Set(["BaseModel"]);
  for (let grew = true; grew; ) {
    grew = false;
    for (const c of classes) {
      if (!models.has(c.name) && c.bases.some((b) => models.has(b)) && !c.bases.some((b) => /Enum$|BaseSettings/.test(b))) {
        models.add(c.name);
        grew = true;
      }
    }
  }
  return models;
}

/** A FastAPI handler's parameters split into what the framework injects and what a caller sends, read from the `def` under `line`. */
export function handlerParams(text, line, aliases, models = new Set()) {
  const from = text.split("\n").slice(0, line - 1).join("\n").length;
  const def = /\bdef\s+\w+\s*\(/g;
  def.lastIndex = from;
  const m = def.exec(text);
  if (!m) return null;
  const sig = balanced(text, m.index + m[0].length - 1);
  if (!sig) return null;
  const injected = [];
  const sent = [];
  for (const p of splitTop(sig.inner.replace(/(^|\s)#[^\n]*$/gm, ""))) {
    const name = /^\w+/.exec(p)?.[0];
    if (!name || name === "self" || p.startsWith("*") || p === "/") continue;
    const annotation = p.slice(name.length).replace(/^\s*:/, "");
    const base = /^\s*([\w.]+)/.exec(annotation)?.[1]?.split(".").pop() ?? "";
    const byDefault = /=\s*(\w+)\s*$/.exec(p)?.[1];
    if (/\b(Depends|Security)\b/.test(p) || aliases.has(base) || (byDefault && aliases.has(byDefault)) || INJECTED_TYPES.includes(base)) injected.push(name);
    else sent.push({ name, model: models.has(base) && !/\b(Query|Path|Header|Cookie|Form|File|Body)\s*\(/.test(p) });
  }
  return { injected, sent };
}

/** The generated API page, per `METHOD /path` heading: the rows of its Parameters table and its curl line. */
export function parseApiReference(md) {
  const ops = new Map();
  const parts = md.split(/^### /m).slice(1);
  for (const part of parts) {
    const head = part.split("\n", 1)[0].trim();
    if (!/^[A-Z]+ \//.test(head)) continue;
    const params = [...part.matchAll(/^\| `([^`]+)` \| (\w*) \|/gm)].map((m) => ({ name: m[1], place: m[2] }));
    const curl = /```sh\n([\s\S]*?)```/.exec(part)?.[1] ?? "";
    const list = ops.get(head) ?? [];
    list.push({ params, curl });
    ops.set(head, list);
  }
  return ops;
}

const same = (a, b) => a.toLowerCase().replaceAll("-", "_") === b.toLowerCase().replaceAll("-", "_");

/** What is wrong with one endpoint's reference entry, given the handler read independently. */
export function paramProblems(op, key, truth) {
  const problems = [];
  const path = key.split(" ")[1];
  for (const name of truth.injected) {
    if (op.params.some((p) => same(p.name, name))) problems.push(`${name} is injected by the framework but listed as a ${op.params.find((p) => same(p.name, name)).place} parameter`);
    if (new RegExp(`[?&]${name}=`).test(op.curl)) problems.push(`${name} is injected by the framework but is in the curl example`);
  }
  for (const m of path.matchAll(/\{(\w+)(?::\w+)?\}/g)) if (!op.params.some((p) => p.name === m[1] && p.place === "path")) problems.push(`path parameter ${m[1]} is missing`);
  for (const s of truth.sent) {
    const listed = op.params.find((p) => same(p.name, s.name));
    if (s.model && listed?.place === "query") problems.push(`${s.name} is a request model but listed as a query parameter`);
  }
  if (!path.startsWith("/")) problems.push("the path has no leading slash");
  return problems;
}

/** Headings of a Markdown doc as written, outside code. */
function headings(md) {
  const body = md.replace(/^---\n[\s\S]*?\n---\n/, "");
  const out = [];
  let fence = null;
  let prev = "";
  for (const raw of body.split("\n")) {
    const line = raw.replace(/^\s*(>\s*)*([-*+]\s+)?/, "");
    const f = /^(```|~~~)/.exec(line)?.[1];
    if (fence) {
      if (f === fence) fence = null;
      continue;
    }
    if (f) {
      fence = f;
      continue;
    }
    const atx = /^(#{1,6})[ \t]+(.+?)(?:[ \t]+#+)?[ \t]*$/.exec(line);
    if (atx) out.push(atx[2]);
    else if (/^(=+|-{2,})\s*$/.test(line) && prev.trim() && !/^[|<#]/.test(prev.trim())) out.push(prev.trim());
    for (const m of line.matchAll(/<h[1-6][^>]*>(.*?)<\/h[1-6]>/gi)) out.push(m[1]);
    prev = raw;
  }
  return out;
}

const shown = (h) =>
  h
    .replace(/\s*\{:?\s*#[^}]+\}\s*$/, "")
    .replace(/!\[[^\]]*\]\([^)]*\)/g, "")
    .replace(/\[([^\]]*)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]*)\]\[[^\]]*\]/g, "$1")
    .replace(/<[^>]+>/g, "")
    .replace(/`([^`]*)`/g, "$1")
    .replace(/(\*\*|~~|(?<![\p{L}\p{N}])__|__(?![\p{L}\p{N}]))/gu, "")
    .replace(/(?<![\p{L}\p{N}])[*_]|[*_](?![\p{L}\p{N}])/gu, "")
    .replace(/&amp;/g, "&")
    .trim();

/** Ids a renderer could give a heading: GitHub's, and the looser ones of the common site generators. */
function slugs(h) {
  const text = shown(h);
  const lower = text.toLowerCase();
  const github = lower.replace(/[^\p{L}\p{M}\p{Nd}\p{Pc}\- ]/gu, "").replaceAll(" ", "-");
  const collapsed = github.replace(/-+/g, "-");
  const ascii = lower.normalize("NFKD").replace(/[^\x00-\x7f]/g, "").replace(/[^\w\s-]/g, "").trim().replace(/[-\s]+/g, "-");
  const unicode = lower.replace(/[^\p{L}\p{N}_\s-]/gu, "").trim().replace(/[-\s]+/g, "-");
  const vite = lower.normalize("NFKD").replace(/[\u0300-\u036f]/g, "").normalize("NFC").replace(/[\s~`!@#$%^&*()\-_+=[\]{}|\\;:"'“”‘’<>,.?/]+/g, "-").replace(/^-+|-+$/g, "");
  const it = lower.trim().split(/\s+/).join("-");
  const unnumbered = [...lower].slice([...lower].findIndex((c) => /\p{L}/u.test(c))).join("").replace(/[^\p{L}\p{N}_.\- ]/gu, "").replaceAll(" ", "-");
  return [github, collapsed, ascii, unicode, /^\d/.test(vite) ? `_${vite}` : vite, it, unnumbered];
}

/** Whether `anchor` names a heading or an explicit id of the Markdown text, under any renderer's rules. */
export function anchorResolves(md, anchor) {
  let want = anchor;
  try {
    want = decodeURIComponent(anchor);
  } catch {
    /* keep it as written */
  }
  want = want.toLowerCase();
  if (!want || want === "top") return true;
  const seen = new Map();
  const ids = new Set();
  for (const h of headings(md)) {
    const explicit = /\{:?\s*#([^\s}]+)/.exec(h)?.[1];
    if (explicit) ids.add(explicit.toLowerCase());
    slugs(h).forEach((s, rule) => {
      const k = `${rule}\0${s}`;
      const n = seen.get(k) ?? 0;
      seen.set(k, n + 1);
      ids.add(n === 0 ? s : `${s}-${n}`);
      if (n > 0) ids.add(`${s}_${n}`);
    });
  }
  for (const m of md.matchAll(/\b(?:id|name)=["']([^"']+)["']/g)) ids.add(m[1].toLowerCase());
  return ids.has(want);
}

function existsExactly(root, rel) {
  let dir = root;
  for (const part of rel.split("/").filter(Boolean)) {
    if (!existsSync(dir) || !statSync(dir).isDirectory() || !readdirSync(dir).includes(part)) return false;
    dir = join(dir, part);
  }
  return true;
}

/**
 * A second opinion on one link the docs check calls broken: `{ broken, why }`.
 * `read(rel)` gives a doc's text wherever the record keeps it; `roots` are the folders a path may be under.
 */
export function verifyBrokenLink(finding, roots, read) {
  const [rawPath, anchor] = finding.target.split("#");
  let path = rawPath.split("?")[0];
  try {
    path = decodeURIComponent(path);
  } catch {
    /* keep it as written */
  }
  const rel = path ? posix.normalize(posix.join(dirname(finding.doc), path)) : finding.doc;
  if (rel.startsWith("..")) return { broken: true, why: "points outside the repository" };
  const candidates = [rel, `${rel}.md`, `${rel}.mdx`, `${rel}/index.md`, `${rel}/README.md`];
  const found = candidates.find((c) => roots.some((r) => existsExactly(r, c)));
  if (!found) return { broken: true, why: "no such file" };
  if (!finding.anchor) return { broken: false, why: `${found} is there` };
  const text = read(found);
  if (text == null) return { broken: true, why: "the target could not be read" };
  return anchorResolves(text, anchor ?? "") ? { broken: false, why: `#${anchor} is a heading of ${found}` } : { broken: true, why: "no such heading" };
}

/** Top-level bullets under `## Done when` in a spec: what counts as one item. */
export function doneWhenItems(spec) {
  const section = /^## Done when[^\n]*\n([\s\S]*?)(?=^## |\s*$(?![\s\S]))/m.exec(spec)?.[1] ?? "";
  return section.split("\n").filter((l) => /^[-*] /.test(l)).map((l) => l.replace(/^[-*] (\[[ x]\] )?/, "").trim());
}

/** Agent instruction files at their usual places. */
export function ruleFiles(repo) {
  const names = ["AGENTS.md", "CLAUDE.md", "CLAUDE.local.md", "GEMINI.md", ".claude/CLAUDE.md", ".claude/CLAUDE.local.md", ".github/copilot-instructions.md", ".cursorrules", ".windsurfrules"];
  return names.filter((n) => existsExactly(repo, n));
}

/** Changes git sees in the main checkout: what a private record must leave empty. */
export function dirty(repo) {
  return git(repo, "status", "--porcelain").split("\n").filter(Boolean);
}
