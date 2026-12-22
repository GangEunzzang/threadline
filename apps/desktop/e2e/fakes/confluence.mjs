// A stand-in Confluence Cloud for journeys: spaces, pages with versions and ADF bodies, the page tree, labels, attachments, CQL search,
// version conflicts, rate limiting, revoked tokens and the OAuth sign-in. The daemon reaches it through THREADLINE_CONFLUENCE_BASE; nothing reaches a real site.
import { createServer } from "node:http";
import { deflateSync } from "node:zlib";

export const EMAIL = "dana@acme.test";
export const TOKEN = "ATATT-e2e-token";
export const CLIENT = { id: "e2e-confluence-client", secret: "e2e-confluence-secret" };
const BASIC = `Basic ${Buffer.from(`${EMAIL}:${TOKEN}`).toString("base64")}`;

const text = (s, ...marks) => ({ type: "text", text: s, ...(marks.length ? { marks } : {}) });
const mark = (type, attrs) => ({ type, ...(attrs ? { attrs } : {}) });
const cell = (type, content, attrs) => ({ type, ...(attrs ? { attrs } : {}), content: content.map((c) => (typeof c === "string" ? a.p(c) : c)) });

/** ADF nodes as a journey writes them: `a.p("text")`, `a.h(2, "text")`, `a.panel("warning", [a.p("…")])`, … */
export const a = {
  text,
  mark,
  doc: (...content) => ({ version: 1, type: "doc", content }),
  p: (...parts) => ({ type: "paragraph", content: parts.map((p) => (typeof p === "string" ? text(p) : p)) }),
  h: (level, s) => ({ type: "heading", attrs: { level }, content: [text(s)] }),
  ul: (...items) => ({ type: "bulletList", content: items.map((i) => ({ type: "listItem", content: Array.isArray(i) ? i : [a.p(i)] })) }),
  ol: (...items) => ({ type: "orderedList", attrs: { order: 1 }, content: items.map((i) => ({ type: "listItem", content: Array.isArray(i) ? i : [a.p(i)] })) }),
  tasks: (...items) => ({ type: "taskList", attrs: { localId: "tasks" }, content: items.map(([s, done], i) => ({ type: "taskItem", attrs: { localId: `task-${i}`, state: done ? "DONE" : "TODO" }, content: [text(s)] })) }),
  decisions: (...items) => ({ type: "decisionList", attrs: { localId: "decisions" }, content: items.map((s, i) => ({ type: "decisionItem", attrs: { localId: `decision-${i}`, state: "DECIDED" }, content: [text(s)] })) }),
  code: (s, language) => ({ type: "codeBlock", attrs: { language }, content: [text(s)] }),
  quote: (...content) => ({ type: "blockquote", content }),
  rule: () => ({ type: "rule" }),
  panel: (panelType, content) => ({ type: "panel", attrs: { panelType }, content }),
  expand: (title, content) => ({ type: "expand", attrs: { title }, content }),
  status: (s, color) => ({ type: "status", attrs: { text: s, color, localId: s } }),
  mention: (name) => ({ type: "mention", attrs: { id: `acc-${name.toLowerCase().split(" ")[0]}`, text: `@${name}` } }),
  date: (iso) => ({ type: "date", attrs: { timestamp: String(Date.parse(iso)) } }),
  emoji: (shortName, glyph) => ({ type: "emoji", attrs: { shortName, text: glyph } }),
  card: (url) => ({ type: "inlineCard", attrs: { url } }),
  th: (content, attrs) => cell("tableHeader", content, attrs),
  td: (content, attrs) => cell("tableCell", content, attrs),
  table: (rows, attrs = {}) => ({ type: "table", attrs: { isNumberColumnEnabled: false, layout: "default", ...attrs }, content: rows.map((cells) => ({ type: "tableRow", content: cells })) }),
  image: (id, alt) => ({ type: "mediaSingle", attrs: { layout: "center" }, content: [{ type: "media", attrs: { id, type: "file", collection: "contentId-1", width: 480, height: 160, alt } }] }),
  external: (url, alt) => ({ type: "mediaSingle", attrs: { layout: "center" }, content: [{ type: "media", attrs: { type: "external", url, alt } }] }),
  file: (id) => ({ type: "mediaGroup", content: [{ type: "media", attrs: { id, type: "file", collection: "contentId-1" } }] }),
  columns: (...cols) => ({ type: "layoutSection", content: cols.map(([width, content]) => ({ type: "layoutColumn", attrs: { width }, content })) }),
  inlineMacro: (extensionKey, macroParams = {}) => ({ type: "inlineExtension", attrs: { extensionType: "com.atlassian.confluence.macro.core", extensionKey, parameters: { macroParams: Object.fromEntries(Object.entries(macroParams).map(([k, value]) => [k, { value }])) } } }),
  macro: (extensionKey, macroParams = {}, title) => ({ type: "extension", attrs: { extensionType: "com.atlassian.confluence.macro.core", extensionKey, text: title, parameters: { macroParams: Object.fromEntries(Object.entries(macroParams).map(([k, value]) => [k, { value }])) }, layout: "default" } }),
};

function crc32(buf) {
  let c = ~0;
  for (const b of buf) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = (c >>> 1) ^ (0xedb88320 & -(c & 1));
  }
  return ~c >>> 0;
}

/** A real PNG drawn here, so no picture is kept in the repository: bars on a soft ground, like a small chart. */
export function png(w = 480, h = 160) {
  const raw = Buffer.alloc((w * 3 + 1) * h);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const bar = Math.floor(x / 40);
      const top = h - 20 - ((bar * 37) % 100) - 20;
      const inBar = x % 40 > 8 && x % 40 < 32 && y > top && y < h - 20;
      const [r, g, b] = inBar ? [94, 106, 210] : y >= h - 20 && y < h - 19 ? [200, 204, 214] : [244, 245, 248];
      raw.set([r, g, b], y * (w * 3 + 1) + 1 + x * 3);
    }
  }
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head.set([8, 2, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(raw)), chunk("IEND", Buffer.alloc(0))]);
}

export async function startConfluence() {
  const spaces = new Map();
  const pages = new Map();
  const files = new Map();
  const comments = new Map();
  const seen = [];
  const people = { "acc-dana": "Dana Kim", "acc-lee": "Lee Park" };
  const state = { revoked: false, limit: 0, retryAfter: 1, seq: 0, pageSize: 250, codes: new Set(), site: "https://acme.atlassian.net" };

  const api = {
    state,
    seen,
    pages,
    addSpace(key, name) {
      const id = String(9000 + ++state.seq);
      spaces.set(id, { id, key, name });
      return id;
    },
    addPage(space, parent, title, adf, { labels = [], author = "acc-dana", edited = "2026-01-12T09:30:00.000Z" } = {}) {
      const id = String(1000 + ++state.seq);
      pages.set(id, { id, status: "current", title, spaceId: space, parentId: parent ?? null, parentType: parent ? "page" : null, position: state.seq * 100, version: { number: 1, createdAt: edited, authorId: author, message: "" }, adf, labels });
      return id;
    },
    /** A teammate saves a page again in Confluence. */
    edit(id, adf, { author = "acc-lee", title } = {}) {
      const p = pages.get(id);
      p.adf = adf;
      if (title) p.title = title;
      p.version = { number: p.version.number + 1, createdAt: new Date().toISOString(), authorId: author, message: "" };
    },
    attach(page, title, mediaType, bytes) {
      const id = `att${++state.seq}`;
      const fileId = `f${String(state.seq).padStart(7, "0")}-0000-4000-8000-000000000000`;
      files.set(id, { id, fileId, page, title, mediaType, bytes });
      return fileId;
    },
    remove: (id) => pages.delete(id),
    comments,
    /** A teammate comments: below the page, or on a piece of its text when `quote` is given. */
    comment(page, text, { author = "acc-lee", quote, parent, resolved = false } = {}) {
      const id = String(5000 + ++state.seq);
      const kind = parent ? comments.get(parent).kind : quote ? "inline" : "footer";
      comments.set(id, { id, kind, page, parent: parent ?? null, adf: a.doc(a.p(text)), version: { number: 1, createdAt: new Date(Date.UTC(2026, 0, 13, 9, state.seq)).toISOString(), authorId: author }, quote: quote ?? null, resolved });
      return id;
    },
    writes: () => seen.filter((r) => r.method !== "GET" && r.path !== "/wiki/api/v2/users-bulk" && r.path !== "/oauth/token"),
  };

  const webui = (p) => `/spaces/${spaces.get(p.spaceId)?.key}/pages/${p.id}/${encodeURIComponent(p.title).replaceAll("%20", "+")}`;
  const shown = (p, body) => {
    const { adf, labels, ...rest } = p;
    return { ...rest, _links: { webui: webui(p) }, ...(body ? { body: { atlas_doc_format: { representation: "atlas_doc_format", value: JSON.stringify(adf) } }, labels: { results: labels.map((l) => ({ id: l, name: l, prefix: "global" })) } } : {}) };
  };
  const spaceOut = (s) => ({ id: s.id, key: s.key, name: s.name, type: "global", status: "current", _links: { webui: `/spaces/${s.key}` } });
  const below = (id, depth = 1, out = []) => {
    for (const k of [...pages.values()].filter((p) => p.parentId === id).sort((x, y) => x.position - y.position)) {
      out.push({ id: k.id, title: k.title, type: "page", status: "current", parentId: id, depth, childPosition: k.position });
      below(k.id, depth + 1, out);
    }
    return out;
  };

  const server = createServer((req, res) => {
    const chunks = [];
    req.on("data", (c) => chunks.push(c));
    req.on("end", () => {
      const url = new URL(req.url, "http://x");
      const path = url.pathname;
      const raw = Buffer.concat(chunks).toString();
      const body = raw ? JSON.parse(raw) : {};
      seen.push({ method: req.method, path, body, auth: req.headers.authorization ?? "" });
      const send = (status, value, headers = {}) => {
        res.writeHead(status, { "content-type": "application/json", ...headers });
        res.end(JSON.stringify(value));
      };
      const missing = () => send(404, { errors: [{ status: 404, code: "NOT_FOUND", title: "Not Found", detail: null }] });
      const paged = (all) => {
        const from = Number(url.searchParams.get("cursor") ?? 0);
        const results = all.slice(from, from + state.pageSize);
        const next = from + state.pageSize < all.length ? `/wiki${path.replace(/^\/wiki/, "")}?cursor=${from + state.pageSize}` : undefined;
        send(200, { results, _links: next ? { next } : {} });
      };

      if (path === "/authorize") {
        const code = `code-${++state.seq}`;
        state.codes.add(code);
        const back = new URL(url.searchParams.get("redirect_uri"));
        back.searchParams.set("code", code);
        back.searchParams.set("state", url.searchParams.get("state"));
        res.writeHead(302, { location: back.toString() });
        return res.end();
      }
      if (path === "/oauth/token") {
        if (body.client_id !== CLIENT.id || body.client_secret !== CLIENT.secret) return send(401, { error: "invalid_client" });
        if (body.grant_type === "authorization_code" && !state.codes.delete(body.code)) return send(400, { error: "invalid_grant" });
        state.revoked = false;
        return send(200, { access_token: "e2e-access", refresh_token: "e2e-refresh", expires_in: 3600, scope: "read:page:confluence" });
      }
      const bearer = req.headers.authorization === "Bearer e2e-access";
      if (path === "/oauth/token/accessible-resources") return bearer ? send(200, [{ id: "cloud-1", name: "acme", url: state.site, scopes: ["read:page:confluence"] }]) : send(401, { message: "Unauthorized" });

      if (state.limit > 0) {
        state.limit -= 1;
        return send(429, { message: "Rate limit exceeded" }, { "retry-after": String(state.retryAfter) });
      }
      if (state.revoked || (req.headers.authorization !== BASIC && !bearer)) return send(401, { message: "Unauthorized" });

      const parts = path.replace(/^\/wiki\//, "").split("/");
      const at = (...want) => want.length === parts.length && want.every((w, i) => w === "*" || w === parts[i]);
      if (req.method === "GET" && at("rest", "api", "user", "current")) return send(200, { accountId: "acc-dana", displayName: "Dana Kim", email: EMAIL });
      if (req.method === "GET" && at("api", "v2", "spaces")) return paged([...spaces.values()].map(spaceOut));
      if (req.method === "GET" && at("api", "v2", "spaces", "*")) return spaces.has(parts[3]) ? send(200, spaceOut(spaces.get(parts[3]))) : missing();
      if (req.method === "GET" && at("api", "v2", "spaces", "*", "pages")) return spaces.has(parts[3]) ? paged([...pages.values()].filter((p) => p.spaceId === parts[3]).map((p) => shown(p, false))) : missing();
      if (req.method === "GET" && at("api", "v2", "pages")) {
        const ids = (url.searchParams.get("id") ?? "").split(",");
        return paged(ids.map((i) => pages.get(i)).filter(Boolean).map((p) => shown(p, false)));
      }
      if (req.method === "GET" && at("api", "v2", "pages", "*")) return pages.has(parts[3]) ? send(200, shown(pages.get(parts[3]), true)) : missing();
      if (req.method === "GET" && at("api", "v2", "pages", "*", "descendants")) return pages.has(parts[3]) ? paged(below(parts[3])) : missing();
      if (req.method === "GET" && at("api", "v2", "pages", "*", "attachments")) {
        return paged([...files.values()].filter((f) => f.page === parts[3]).map((f) => ({ id: f.id, status: "current", title: f.title, pageId: f.page, mediaType: f.mediaType, fileId: f.fileId, fileSize: f.bytes.length, downloadLink: `/download/attachments/${f.page}/${f.title}`, _links: { download: `/download/attachments/${f.page}/${f.title}` } })));
      }
      if (req.method === "GET" && at("rest", "api", "content", "*", "child", "attachment", "*", "download")) {
        const f = files.get(parts[6]);
        if (!f) return missing();
        res.writeHead(200, { "content-type": f.mediaType, "content-length": f.bytes.length });
        return res.end(f.bytes);
      }
      const commentOut = (c) => ({ id: c.id, status: "current", pageId: c.page, version: c.version, body: { atlas_doc_format: { representation: "atlas_doc_format", value: JSON.stringify(c.adf) } }, ...(c.kind === "inline" ? { resolutionStatus: c.resolved ? "resolved" : "open", properties: { inlineOriginalSelection: c.quote, inlineMarkerRef: `ref-${c.id}` } } : {}) });
      for (const kind of ["footer", "inline"]) {
        if (req.method === "GET" && at("api", "v2", "pages", "*", `${kind}-comments`)) return paged([...comments.values()].filter((c) => c.page === parts[3] && c.kind === kind && !c.parent).map(commentOut));
        if (req.method === "GET" && at("api", "v2", `${kind}-comments`, "*", "children")) return paged([...comments.values()].filter((c) => c.parent === parts[3]).map(commentOut));
        if (req.method === "GET" && at("api", "v2", `${kind}-comments`, "*")) return comments.has(parts[3]) ? send(200, commentOut(comments.get(parts[3]))) : missing();
        if (req.method === "POST" && at("api", "v2", `${kind}-comments`)) {
          const above = body.parentCommentId ? comments.get(body.parentCommentId) : null;
          if (body.parentCommentId && !above) return missing();
          const id = String(5000 + ++state.seq);
          comments.set(id, { id, kind, page: above?.page ?? body.pageId, parent: above?.id ?? null, adf: JSON.parse(body.body.value), version: { number: 1, createdAt: new Date().toISOString(), authorId: "acc-dana" }, quote: null, resolved: false });
          return send(201, commentOut(comments.get(id)));
        }
      }
      if (req.method === "PUT" && at("api", "v2", "inline-comments", "*")) {
        const c = comments.get(parts[3]);
        if (!c) return missing();
        if (body.version?.number !== c.version.number + 1) return send(409, { errors: [{ status: 409, code: "CONFLICT", title: "Version must be incremented" }] });
        c.version = { ...c.version, number: c.version.number + 1 };
        if (typeof body.resolved === "boolean") c.resolved = body.resolved;
        return send(200, commentOut(c));
      }
      if (req.method === "POST" && at("api", "v2", "users-bulk")) return send(200, { results: (body.accountIds ?? []).filter((i) => people[i]).map((i) => ({ accountId: i, displayName: people[i] })) });
      if (req.method === "POST" && at("api", "v2", "pages")) {
        if (!spaces.has(body.spaceId)) return send(400, { errors: [{ status: 400, code: "INVALID_REQUEST_PARAMETER", title: "spaceId is required" }] });
        const id = api.addPage(body.spaceId, body.parentId ?? null, body.title, JSON.parse(body.body?.value ?? "null"), { edited: new Date().toISOString() });
        return send(200, shown(pages.get(id), true));
      }
      if (req.method === "PUT" && at("api", "v2", "pages", "*")) {
        const p = pages.get(parts[3]);
        if (!p) return missing();
        if (body.version?.number !== p.version.number + 1) return send(409, { errors: [{ status: 409, code: "CONFLICT", title: `Version must be incremented on update. Current version is: ${p.version.number}`, detail: null }] });
        p.title = body.title;
        p.adf = JSON.parse(body.body?.value ?? "null");
        p.version = { number: p.version.number + 1, createdAt: new Date().toISOString(), authorId: "acc-dana", message: body.version.message ?? "" };
        return send(200, shown(p, true));
      }
      if (req.method === "GET" && at("rest", "api", "search")) {
        const cql = url.searchParams.get("cql") ?? "";
        const word = (cql.split('"')[1] ?? "").toLowerCase();
        const label = /label\s*=\s*"?([\w-]+)/.exec(cql)?.[1];
        const results = [...pages.values()]
          .filter((p) => (label ? p.labels.includes(label) : !word || p.title.toLowerCase().includes(word) || JSON.stringify(p.adf).toLowerCase().includes(word)))
          .map((p) => ({ content: { id: p.id, type: "page", title: p.title }, title: p.title, excerpt: "", url: webui(p), resultGlobalContainer: { title: spaces.get(p.spaceId)?.name } }));
        return send(200, { results, start: 0, limit: 25, size: results.length });
      }
      return missing();
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  return { ...api, url: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

/** An engineering space the way a team keeps one: a home page, a release plan that uses most of what Confluence can draw, and runbooks below. */
export function seed(c) {
  const eng = c.addSpace("ENG", "Engineering");
  const ops = c.addSpace("OPS", "Operations");
  const home = c.addPage(eng, null, "Engineering home", a.doc(a.p("Where the team writes down how the shop is built and run."), a.h(2, "Pages"), a.macro("children")), { labels: ["home"] });
  const plan = c.addPage(eng, home, "Release plan", a.doc(), { labels: ["release", "q1"], author: "acc-lee" });
  const chart = c.attach(plan, "orders-per-week.png", "image/png", png());
  const sheet = c.attach(plan, "rollout-checklist.pdf", "application/pdf", Buffer.from("%PDF-1.4 e2e"));
  const flow = c.addPage(eng, home, "Order flow", a.doc(a.h(2, "Paid, then shipped"), a.p("An order is ", a.text("paid", a.mark("strong")), " before it is packed. Totals are computed in ", a.text("src/lib/total.ts", a.mark("code")), "."), a.tasks(["Take payment", true], ["Pack the parcel", false])), { labels: ["orders"] });
  const runbooks = c.addPage(eng, home, "Runbooks", a.doc(a.p("What to do when something breaks."), a.macro("children")));
  const rollback = c.addPage(eng, runbooks, "Rollback", a.doc(a.panel("warning", [a.p("Roll back before you debug.")]), a.code("make rollback VERSION=previous", "bash")), { labels: ["runbook"] });
  c.addPage(ops, null, "On-call", a.doc(a.p("Who is on call this week.")));
  c.pages.get(plan).adf = a.doc(
    a.macro("toc"),
    a.h(2, "Summary"),
    a.p("Checkout v2 goes out on ", a.date("2026-02-02"), ". Owner: ", a.mention("Lee Park"), " ", a.status("In progress", "blue"), " ", a.status("At risk", "yellow"), " ", a.status("Done", "green"), " ", a.emoji(":rocket:", "🚀")),
    a.p("Tracked in ", a.card("https://acme.atlassian.net/browse/ABC-123"), " and described in ", a.card(`https://acme.atlassian.net/wiki/spaces/ENG/pages/${flow}/Order+flow`), ". ", a.text("Read the runbook", a.mark("link", { href: `https://acme.atlassian.net/wiki/spaces/ENG/pages/${rollback}/Rollback` })), " first; ", a.text("this part is commented", a.mark("annotation", { id: "c1", annotationType: "inlineComment" })), " and ", a.text("this is red", a.mark("textColor", { color: "#bf2600" })), "."),
    a.panel("info", [a.p("Bulk export of orders ships in the same release.")]),
    a.panel("note", [a.p("Ask in the release channel before changing the date.")]),
    a.panel("success", [a.p("Load test passed at twice the peak.")]),
    a.panel("warning", [a.p("Freeze starts Friday. Only fixes after that.")]),
    a.panel("error", [a.p("Do not deploy during the payment provider’s maintenance window.")]),
    a.h(2, "Checklist"),
    a.tasks(["Write the plan", true], ["Dry run on staging", true], ["Announce the freeze", false]),
    a.decisions("Ship behind a flag, on for 10% first."),
    a.expand("Rollback steps", [a.ol("Turn the flag off.", "Run the rollback runbook.", [a.p("Tell support."), a.ul("Post in the channel.", "Update the status page.")])]),
    a.h(2, "Owners"),
    a.table(
      [
        [a.th(["Area"]), a.th(["Owner"]), a.th(["State"]), a.th(["Notes"])],
        [a.th(["Checkout"]), a.td([a.p(a.mention("Dana Kim"))]), a.td([a.p(a.status("Done", "green"))], { background: "#e3fcef" }), a.td(["Flag on for staff."])],
        [a.th(["Payments"], { rowspan: 2 }), a.td([a.p(a.mention("Lee Park"))]), a.td([a.p(a.status("In progress", "blue"))], { background: "#deebff" }), a.td([a.ul("Retry on timeout", "Refund path")])],
        [a.td(["Waiting on the provider’s sandbox."], { colspan: 3, background: "#fffae6" })],
      ],
      { isNumberColumnEnabled: true, layout: "full-width" },
    ),
    a.h(2, "Rollout"),
    a.columns([66.66, [a.h(3, "Stages"), a.ol("Staff", "10% of shoppers", "Everyone"), a.code("flag set checkout-v2 --percent 10", "bash")]], [33.33, [a.h(3, "Numbers"), a.image(chart, "Orders per week"), a.file(sheet)]]),
    a.quote(a.p("Ship small, watch the graphs.")),
    a.rule(),
    a.h(2, "Roadmap"),
    a.macro("roadmap", { title: "Checkout roadmap" }, "Roadmap Planner"),
    a.p("Related: ", a.inlineMacro("jira", { key: "ABC-124" })),
  );
  return { eng, ops, home, plan, flow, runbooks, rollback, chart, sheet };
}

/** What the browser does once the person approves: follow the sign-in page back to Threadline. */
export async function approve(url) {
  const first = await fetch(url, { redirect: "manual" });
  const back = first.headers.get("location");
  if (!back) throw new Error(`the sign-in page didn't send the browser back (${first.status})`);
  return (await fetch(back.replace("localhost", "127.0.0.1"))).text();
}
