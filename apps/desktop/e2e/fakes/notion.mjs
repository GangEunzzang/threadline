// A stand-in Notion API for journeys: pages, blocks, data sources, search, pagination, size limits, rate limiting, revoked tokens
// and the public-integration sign-in. The daemon reaches it through THREADLINE_NOTION_BASE; nothing reaches a real workspace.
import { createServer } from "node:http";

export const TOKEN = "ntn_e2e_token";
/** What a browser sign-in is given: a different token from the internal integration's, owned by the person who signed in. */
export const OAUTH_TOKEN = "ntn_e2e_oauth";
export const CLIENT = { id: "e2e-notion-client", secret: "e2e-notion-secret" };

const rich = (s, marks) => [{ type: "text", text: { content: s, link: null }, plain_text: s, href: null, annotations: { bold: false, italic: false, strikethrough: false, underline: false, code: false, color: "default", ...marks } }];

/** Blocks as a journey writes them: `p("text")`, `h(2, "text")`, `li("text", [children])`, … */
export const b = {
  p: (s) => ({ type: "paragraph", paragraph: { rich_text: rich(s) } }),
  h: (n, s) => ({ type: `heading_${n}`, [`heading_${n}`]: { rich_text: rich(s) } }),
  li: (s, children = []) => ({ type: "bulleted_list_item", bulleted_list_item: { rich_text: rich(s), children } }),
  ol: (s, children = []) => ({ type: "numbered_list_item", numbered_list_item: { rich_text: rich(s), children } }),
  todo: (s, checked = false) => ({ type: "to_do", to_do: { rich_text: rich(s), checked } }),
  code: (s, language = "plain text") => ({ type: "code", code: { rich_text: rich(s), language } }),
  callout: (s, emoji = "💡", color = "default") => ({ type: "callout", callout: { rich_text: rich(s), icon: { type: "emoji", emoji }, color } }),
  toggle: (s, children = []) => ({ type: "toggle", toggle: { rich_text: rich(s), children } }),
  image: (url, caption = "") => ({ type: "image", image: { type: "external", external: { url }, caption: caption ? rich(caption) : [] } }),
  quote: (s) => ({ type: "quote", quote: { rich_text: rich(s) } }),
  divider: () => ({ type: "divider", divider: {} }),
  bookmark: (url, caption = "") => ({ type: "bookmark", bookmark: { url, caption: caption ? rich(caption) : [] } }),
  /** A link to a page (or, with `database`, a database) elsewhere in the workspace; Notion sends only the id, never a title. */
  link: (id, database = false) => ({ type: "link_to_page", link_to_page: database ? { type: "database_id", database_id: id } : { type: "page_id", page_id: id } }),
  /** A paragraph that mentions a page, the way typing @ and a page's name does. */
  mention: (id, title) => ({ type: "paragraph", paragraph: { rich_text: [{ type: "mention", mention: { type: "page", page: { id } }, plain_text: title }] } }),
  columns: (...cols) => ({ type: "column_list", column_list: { children: cols.map((children) => ({ type: "column", column: { children } })) } }),
  /** Text in pieces: `b.text(["plain ", ["bold", { bold: true }], ["link", {}, "https://…"]])`. */
  text: (parts) => ({ type: "paragraph", paragraph: { rich_text: parts.flatMap((part) => (typeof part === "string" ? rich(part) : rich(part[0], part[1]).map((r) => (part[2] ? { ...r, text: { ...r.text, link: { url: part[2] } }, href: part[2] } : r)))) } }),
  table: (rows) => ({ type: "table", table: { table_width: rows[0].length, has_column_header: true, has_row_header: false, children: rows.map((r) => ({ type: "table_row", table_row: { cells: r.map((c) => rich(c)) } })) } }),
};

const fill = (list) =>
  (list ?? []).map((r) => {
    // A mention of a page comes back as Notion sends one: the page's id, its title as plain text, and its address.
    if (r.type === "mention") return { ...r, href: r.mention?.page?.id ? `https://www.notion.so/${r.mention.page.id.replaceAll("-", "")}` : null, annotations: { bold: false, italic: false, strikethrough: false, underline: false, code: false, color: "default" } };
    const content = r.text?.content ?? r.plain_text ?? "";
    return { type: "text", text: { content, link: r.text?.link ?? null }, plain_text: content, href: r.text?.link?.url ?? null, annotations: { bold: false, italic: false, strikethrough: false, underline: false, code: false, color: "default", ...(r.annotations ?? {}) } };
  });

export async function startNotion() {
  const pages = new Map();
  const blocks = new Map();
  const kids = new Map();
  const sources = new Map();
  const hidden = new Set();
  const views = new Map();
  const seen = [];
  const state = { revoked: false, limit: 0, retryAfter: 1, minute: Math.floor(Date.now() / 60_000), seq: 0, workspace: "Acme", codes: new Map(), signedIn: false, delay: 0, pageCap: 100, cursors: new Map() };
  const id = (p) => `${p}${String(++state.seq).padStart(7, "0")}-0000-4000-8000-000000000000`;
  const stamp = () => new Date(state.minute * 60_000).toISOString();
  const url = (i) => `https://www.notion.so/${i.replaceAll("-", "")}`;

  function insert(parent, block, after, depth = 0) {
    if (depth > 2) throw new Error("body failed validation: children nested more than two levels in one request");
    const type = block.type;
    const body = { ...(block[type] ?? {}) };
    const children = body.children ?? [];
    delete body.children;
    if (children.length > 100) throw new Error("body failed validation: children.length should be ≤ 100");
    for (const k of ["rich_text", "caption"]) {
      if (!Array.isArray(body[k])) continue;
      if (body[k].length > 100 || body[k].some((r) => [...(r.text?.content ?? "")].length > 2000)) throw new Error(`body failed validation: ${k} is over the limit`);
      body[k] = fill(body[k]);
    }
    if (Array.isArray(body.cells)) body.cells = body.cells.map(fill);
    const bid = id("c");
    blocks.set(bid, { object: "block", id: bid, type, parent, has_children: children.length > 0, [type]: body });
    const list = kids.get(parent) ?? [];
    const at = after ? list.indexOf(after) : -1;
    if (at >= 0) list.splice(at + 1, 0, bid);
    else list.push(bid);
    kids.set(parent, list);
    for (const c of children) insert(bid, c, null, depth + 1);
    return bid;
  }

  function touch(at) {
    for (let i = 0; i < 20 && at; i++) {
      const page = pages.get(at);
      if (page) return void (page.last_edited_time = stamp());
      at = blocks.get(at)?.parent;
    }
  }

  const api = {
    seen,
    state,
    pages,
    /** A page under the workspace, another page (`{ page }`) or a data source (`{ source }`). */
    /** `inside` is a block of another page (a column, a toggle): the page sits in it, and names that block as its parent, as Notion does.
     *  `icon` is an emoji, or an address: Notion's own icons are a path on its site, like `/icons/gear_pink.svg`. */
    page(title, content = [], { page, source, props, icon, cover, inside } = {}) {
      const pid = id("a");
      const parent = inside ? { type: "block_id", block_id: inside } : page ? { type: "page_id", page_id: page } : source ? { type: "data_source_id", data_source_id: source, database_id: sources.get(source)?.database } : { type: "workspace", workspace: true };
      const name = source ? "Name" : "title";
      pages.set(pid, { object: "page", id: pid, url: url(pid), last_edited_time: stamp(), in_trash: false, icon: !icon ? null : /^(\/|https?:)/.test(icon) ? { type: "external", external: { url: icon } } : { type: "emoji", emoji: icon }, cover: cover ? { type: "external", external: { url: cover } } : null, parent, properties: { ...(props ?? {}), [name]: { id: "title", type: "title", title: rich(title) } } });
      for (const c of content) insert(pid, c);
      const within = inside ?? page;
      if (within) {
        blocks.set(`ref-${pid}`, { object: "block", id: pid, type: "child_page", parent: within, has_children: false, child_page: { title } });
        kids.set(within, [...(kids.get(within) ?? []), `ref-${pid}`]);
        if (inside && blocks.get(inside)) blocks.get(inside).has_children = true;
      }
      return pid;
    },
    /** A database: on its own, or inside a page (`{ page }`). `properties` is its schema beside the title, as Notion describes one. */
    source(title, { page, properties, icon } = {}) {
      const sid = id("d");
      const database = id("b");
      sources.set(sid, { title, database, above: page ? { type: "page_id", page_id: page } : { type: "workspace", workspace: true }, properties: properties ?? {}, icon: icon ? { type: "emoji", emoji: icon } : null });
      if (page) {
        blocks.set(`ref-${database}`, { object: "block", id: database, type: "child_database", parent: page, has_children: false, child_database: { title } });
        kids.set(page, [...(kids.get(page) ?? []), `ref-${database}`]);
      }
      return sid;
    },
    /** Adds a block inside another block (a column, a toggle) and leaves the page's edit time where it was. */
    put: (parent, block) => {
      const made = insert(parent, block);
      if (blocks.get(parent)) blocks.get(parent).has_children = true;
      return made;
    },
    /** A linked view of a database inside a block of a page. Notion describes it with no data source an integration can read, or (`refuse`) answers 400 for it. */
    linked(title, parent, { refuse = false } = {}) {
      const database = id("b");
      views.set(database, refuse);
      blocks.set(`ref-${database}`, { object: "block", id: database, type: "child_database", parent, has_children: false, child_database: { title } });
      kids.set(parent, [...(kids.get(parent) ?? []), `ref-${database}`]);
      if (blocks.get(parent)) blocks.get(parent).has_children = true;
      return database;
    },
    /** A teammate rewrites a page; its edit time moves on a minute. */
    edit(pid, content) {
      state.minute += 1;
      kids.set(pid, (kids.get(pid) ?? []).filter((k) => k.startsWith("ref-")));
      for (const c of content) insert(pid, c);
      touch(pid);
    },
    hide: (i) => hidden.add(i),
    show: (i) => hidden.delete(i),
    /** The next `n` requests are answered 429 with this Retry-After. */
    limit(n, retryAfter = 1) {
      state.limit = n;
      state.retryAfter = retryAfter;
    },
    revoke: (on = true) => (state.revoked = on),
    /** The integration loses (or gets back) the capabilities to change content. */
    readOnly: (on = true) => (state.readOnly = on),
    /** Every answer takes this long, as answers over a network do. */
    slow: (ms) => (state.delay = ms),
    /** Lists come back at most this many at a time, however many were asked for; Notion may always return fewer than `page_size`. */
    pageCap: (n) => (state.pageCap = n),
    /** Requests fail as if the network were down. */
    offline: (on = true) => (state.offline = on),
    children: (pid) => (kids.get(pid) ?? []).map((k) => blocks.get(k)),
    /** A page's text, block by block, with the block type in front. */
    text(pid) {
      const walk = (i, pad) => (kids.get(i) ?? []).flatMap((k) => {
        const blk = blocks.get(k);
        const body = blk[blk.type] ?? {};
        const line = blk.type === "child_page" ? body.title : blk.type === "table_row" ? body.cells.map((c) => c.map((r) => r.plain_text).join("")).join(" | ") : (body.rich_text ?? []).map((r) => r.plain_text).join("");
        return [`${pad}${blk.type}: ${line}`, ...(blk.type === "child_page" ? [] : walk(blk.id, `${pad}  `))];
      });
      return walk(pid, "");
    },
    titleOf: (pid) => Object.values(pages.get(pid)?.properties ?? {}).find((p) => p.type === "title")?.title.map((r) => r.plain_text).join(""),
    find: (title) => [...pages.values()].find((p) => api.titleOf(p.id) === title),
    writes: () => seen.filter((r) => r.method !== "GET" && !["search", "oauth/token"].includes(r.path) && !r.path.endsWith("/query")),
  };

  // Cursors are opaque, as Notion's are: one handed out here is the only thing accepted back.
  const page_of = (list, start, size = 100) => {
    if (!Number.isInteger(size) || size < 1 || size > 100) throw new Error("body failed validation: body.page_size should be ≤ `100`");
    if (start != null && !state.cursors.has(start)) throw new Error("The start_cursor provided is invalid: " + start);
    const from = start == null ? 0 : state.cursors.get(start);
    const end = Math.min(from + Math.min(size, state.pageCap), list.length);
    let next = null;
    if (end < list.length) {
      next = id("e");
      state.cursors.set(next, end);
    }
    return { object: "list", results: list.slice(from, end), has_more: next != null, next_cursor: next };
  };

  const server = createServer((req, res) => {
    const u = new URL(req.url, "http://x");
    const path = u.pathname.replace(/^\/v1\//, "");
    let raw = "";
    req.on("data", (d) => (raw += d));
    req.on("end", () => setTimeout(() => {
      const auth = req.headers.authorization ?? "";
      seen.push({ method: req.method, path, auth, version: req.headers["notion-version"] ?? "", body: raw });
      const send = (status, value, headers = {}) => {
        res.writeHead(status, { "Content-Type": "application/json", ...headers });
        res.end(JSON.stringify(value));
      };
      const fail = (status, code, message, headers) => send(status, { object: "error", status, code, message }, headers);
      const missing = (i) => fail(404, "object_not_found", `Could not find object with ID: ${i}. Make sure the relevant pages and databases are shared with your integration.`);
      let body = {};
      try {
        body = raw ? JSON.parse(raw) : {};
      } catch {
        return fail(400, "invalid_json", "The request body could not be decoded as JSON.");
      }
      if (path === "oauth/authorize") {
        if (u.searchParams.get("client_id") !== CLIENT.id || u.searchParams.get("owner") !== "user" || u.searchParams.get("response_type") !== "code") return fail(400, "invalid_request", "bad authorize request");
        const back = new URL(u.searchParams.get("redirect_uri"));
        // Only a redirect address listed on the integration is sent to; Threadline tells people to list http://localhost:<port>/callback.
        if (back.protocol !== "http:" || back.hostname !== "localhost" || back.pathname !== "/callback") return fail(400, "invalid_request", "redirect_uri is not one the integration lists");
        const code = `code-${++state.seq}`;
        state.codes.set(code, u.searchParams.get("redirect_uri"));
        back.searchParams.set("code", code);
        back.searchParams.set("state", u.searchParams.get("state"));
        res.writeHead(302, { Location: back.toString() });
        return res.end();
      }
      if (path === "oauth/token") {
        const basic = `Basic ${Buffer.from(`${CLIENT.id}:${CLIENT.secret}`).toString("base64")}`;
        if (auth !== basic) return fail(401, "unauthorized", "invalid client");
        if (body.grant_type === "refresh_token") {
          if (body.refresh_token !== "nrt_e2e") return fail(400, "invalid_grant", "invalid refresh token");
        } else if (body.grant_type === "authorization_code") {
          const sent = state.codes.get(body.code);
          if (sent == null) return fail(400, "invalid_grant", "invalid code");
          if (sent !== body.redirect_uri) return fail(400, "invalid_grant", "redirect_uri does not match the one the code was asked for with");
          state.codes.delete(body.code);
        } else return fail(400, "invalid_request", "grant_type should be authorization_code or refresh_token");
        state.signedIn = true;
        return send(200, { access_token: OAUTH_TOKEN, token_type: "bearer", refresh_token: "nrt_e2e", bot_id: "bot-2", workspace_id: "ws-1", workspace_name: state.workspace, workspace_icon: state.workspaceIcon ?? null, owner: { type: "user", user: { object: "user", id: "user-1", type: "person", name: "Ada", avatar_url: null, person: { email: "ada@example.com" } } }, duplicated_template_id: null, request_id: id("f") });
      }
      const viaBrowser = state.signedIn && auth === `Bearer ${OAUTH_TOKEN}`;
      if (state.revoked || (auth !== `Bearer ${TOKEN}` && !viaBrowser)) return fail(401, "unauthorized", "API token is invalid.");
      if (state.offline) return req.socket.destroy();
      if (state.readOnly && req.method !== "GET" && path !== "search" && !path.endsWith("/query")) return fail(403, "restricted_resource", "Insufficient permissions for this endpoint.");
      if (state.limit > 0) {
        state.limit -= 1;
        return fail(429, "rate_limited", "You have been rate limited. Please try again in a few minutes.", { "Retry-After": String(state.retryAfter) });
      }
      const parts = path.split("/");
      const known = (i) => !hidden.has(i) && (pages.has(i) || blocks.has(i));
      try {
        // An internal integration belongs to the workspace; a public one, signed in to through the browser, to the person who signed in.
        if (req.method === "GET" && path === "users/me") {
          const owner = viaBrowser ? { type: "user", user: { object: "user", id: "user-1", type: "person", name: "Ada" } } : { type: "workspace", workspace: true };
          return send(200, { object: "user", id: viaBrowser ? "bot-2" : "bot-1", type: "bot", name: "Threadline docs", avatar_url: null, bot: { owner, workspace_id: "ws-1", workspace_name: state.workspace } });
        }
        if (req.method === "POST" && path === "search") {
          const q = (body.query ?? "").toLowerCase();
          const all = [
            ...[...pages.values()].filter((p) => !hidden.has(p.id) && !p.in_trash),
            ...[...sources.entries()].filter(([sid]) => !hidden.has(sid)).map(([sid, s]) => ({ object: "data_source", id: sid, title: rich(s.title), url: url(s.database), last_edited_time: stamp(), in_trash: false, parent: { type: "database_id", database_id: s.database }, database_parent: s.above })),
          ].filter((o) => !q || (o.object === "page" ? api.titleOf(o.id) : o.title[0].plain_text).toLowerCase().includes(q));
          if (body.sort && (body.sort.timestamp !== "last_edited_time" || !["ascending", "descending"].includes(body.sort.direction))) return fail(400, "validation_error", "body failed validation: body.sort is not a sort Notion knows");
          if (body.sort) all.sort((x, y) => (body.sort.direction === "ascending" ? 1 : -1) * x.last_edited_time.localeCompare(y.last_edited_time));
          return send(200, page_of(all, body.start_cursor, body.page_size));
        }
        if (parts[0] === "pages" && parts.length === 2 && req.method === "GET") return pages.has(parts[1]) && !hidden.has(parts[1]) ? send(200, pages.get(parts[1])) : missing(parts[1]);
        if (parts[0] === "pages" && parts.length === 2 && req.method === "PATCH") {
          const page = pages.get(parts[1]);
          if (!page || hidden.has(parts[1])) return missing(parts[1]);
          state.minute += 1;
          for (const [k, v] of Object.entries(body.properties ?? {})) page.properties[k] = { ...(page.properties[k] ?? { id: "title", type: "title" }), title: fill(v.title) };
          page.last_edited_time = stamp();
          return send(200, page);
        }
        if (req.method === "POST" && path === "pages") {
          const target = body.parent?.page_id ?? body.parent?.data_source_id;
          if (hidden.has(target) || !(pages.has(target) || sources.has(target))) return missing(target);
          const [name, prop] = Object.entries(body.properties ?? {})[0] ?? ["title", { title: [] }];
          const pid = api.page(fill(prop.title).map((r) => r.plain_text).join(""), [], body.parent.page_id ? { page: target } : { source: target });
          if (name !== "title" && name !== "Name") return fail(400, "validation_error", `${name} is not a property that exists.`);
          for (const c of body.children ?? []) insert(pid, c);
          return send(200, pages.get(pid));
        }
        if (parts[0] === "blocks" && parts[2] === "children" && req.method === "GET") {
          if (!known(parts[1])) return missing(parts[1]);
          return send(200, page_of(api.children(parts[1]), u.searchParams.get("start_cursor"), Number(u.searchParams.get("page_size") ?? 100)));
        }
        if (parts[0] === "blocks" && parts[2] === "children" && req.method === "PATCH") {
          if (!known(parts[1])) return missing(parts[1]);
          const children = body.children ?? [];
          if (children.length > 100) return fail(400, "validation_error", "body failed validation: body.children.length should be ≤ `100`");
          if (raw.length > 500 * 1024) return fail(400, "validation_error", "Request body too large.");
          state.minute += 1;
          let after = body.after ?? null;
          const made = [];
          for (const c of children) {
            const bid = insert(parts[1], c, after);
            if (after) after = bid;
            made.push(blocks.get(bid));
          }
          touch(parts[1]);
          return send(200, { object: "list", results: made, has_more: false, next_cursor: null });
        }
        if (parts[0] === "blocks" && parts.length === 2 && req.method === "GET") {
          const blk = blocks.get(parts[1]) ?? blocks.get(`ref-${parts[1]}`);
          if (!blk || hidden.has(parts[1])) return missing(parts[1]);
          const above = blk.parent;
          return send(200, { ...blk, parent: pages.has(above) ? { type: "page_id", page_id: above } : { type: "block_id", block_id: above } });
        }
        if (parts[0] === "blocks" && parts.length === 2 && req.method === "PATCH") {
          const blk = blocks.get(parts[1]);
          if (!blk) return missing(parts[1]);
          if (!body[blk.type]) return fail(400, "validation_error", "body failed validation: a block's type can't be changed");
          state.minute += 1;
          for (const [k, v] of Object.entries(body[blk.type])) blk[blk.type][k] = k === "rich_text" || k === "caption" ? fill(v) : k === "cells" ? v.map(fill) : v;
          touch(parts[1]);
          return send(200, blk);
        }
        if (parts[0] === "blocks" && parts.length === 2 && req.method === "DELETE") {
          const blk = blocks.get(parts[1]);
          if (!blk) return missing(parts[1]);
          state.minute += 1;
          kids.set(blk.parent, (kids.get(blk.parent) ?? []).filter((k) => k !== parts[1]));
          blocks.delete(parts[1]);
          touch(blk.parent);
          return send(200, { object: "block", id: parts[1], in_trash: true });
        }
        if (parts[0] === "databases" && req.method === "GET" && views.has(parts[1])) {
          if (views.get(parts[1])) return fail(400, "validation_error", "Database with ID " + parts[1] + " is a linked database. Linked databases are not supported.");
          return send(200, { object: "database", id: parts[1], data_sources: [] });
        }
        if (parts[0] === "databases" && req.method === "GET") {
          const hit = [...sources.entries()].find(([, s]) => s.database === parts[1]);
          return hit ? send(200, { object: "database", id: parts[1], data_sources: [{ id: hit[0], name: hit[1].title }] }) : missing(parts[1]);
        }
        if (parts[0] === "data_sources" && parts.length === 2 && req.method === "GET") {
          const s = sources.get(parts[1]);
          if (!s || hidden.has(parts[1])) return missing(parts[1]);
          return send(200, { object: "data_source", id: parts[1], title: rich(s.title), icon: s.icon, url: url(s.database), parent: { type: "database_id", database_id: s.database }, properties: { Name: { id: "title", name: "Name", type: "title", title: {} }, ...Object.fromEntries(Object.entries(s.properties).map(([name, p]) => [name, { id: name, name, ...p }])) } });
        }
        if (parts[0] === "data_sources" && parts[2] === "query" && req.method === "POST") {
          if (!sources.has(parts[1]) || hidden.has(parts[1])) return missing(parts[1]);
          return send(200, page_of([...pages.values()].filter((p) => p.parent.data_source_id === parts[1] && !p.in_trash), body.start_cursor, body.page_size));
        }
      } catch (e) {
        return fail(400, "validation_error", String(e.message ?? e));
      }
      fail(400, "invalid_request_url", `no route ${req.method} ${u.pathname}`);
    }, state.delay));
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  server.unref();
  return { ...api, url: `http://127.0.0.1:${server.address().port}`, close: () => server.close() };
}

/** A small team workspace: a handbook with a child page, a runbooks database with two rows, and a page for published docs. */
export function seed(notion, { file = "src/orders/export.ts" } = {}) {
  const handbook = notion.page("Team handbook", [
    b.p("How the team works on orders."),
    b.h(2, "Where to start"),
    { type: "bulleted_list_item", bulleted_list_item: { rich_text: [...rich("Read "), ...rich(file, { code: true }), ...rich(" before changing exports")], children: [b.li("Then run the checks")] } },
    b.todo("Ask for access to the staging store", true),
    b.callout("Orders are exported every night."),
    b.code("pnpm test", "shell"),
    b.table([["Step", "Owner"], ["Export", "Ada"], ["Review", "Grace"]]),
    b.toggle("More detail", [b.p("Exports go to the warehouse.")]),
  ]);
  const checklist = notion.page("Release checklist", [b.ol("Tag the release"), b.ol("Ship it")], { page: handbook });
  const runbooks = notion.source("Runbooks");
  const restart = notion.page("Restart the worker", [b.p("Run make restart and watch the queue.")], { source: runbooks, props: { Owner: { type: "rich_text", rich_text: rich("Ada") }, Status: { type: "status", status: { name: "Live" } } } });
  const rotate = notion.page("Rotate the keys", [b.p("Every quarter.")], { source: runbooks, props: { Owner: { type: "rich_text", rich_text: rich("Grace") }, Status: { type: "status", status: { name: "Draft" } } } });
  const shared = notion.page("Engineering docs", [b.p("Docs Threadline publishes for the team.")]);
  const decisions = notion.source("Decision log");
  return { handbook, checklist, runbooks, restart, rotate, shared, decisions };
}

/** A workspace that uses what Notion pages are made of: an icon and cover, toggles, callouts, columns, a bookmark, a sub-page and a database inside the page. */
export function seedPages(notion) {
  const guide = notion.page(
    "Launch guide",
    [
      b.callout("Read this before the first release.", "🚀", "blue_background"),
      b.text(["Releases go out on ", ["Tuesdays", { bold: true }], " after the ", ["checks", { code: true }], " pass. See the ", ["release notes", {}, "https://example.com/releases"], "."]),
      b.h(1, "Before you start"),
      b.todo("Ask for access to the staging store", true),
      b.todo("Read the runbook"),
      b.toggle("What if a check fails?", [b.p("Fix it on the branch and run the checks again."), b.li("Never skip a failing check")]),
      b.h(2, "Steps"),
      b.ol("Tag the release", [b.li("Use the version from the changelog", [b.li("Patch releases skip the notes")])]),
      b.ol("Watch the rollout"),
      b.quote("Slow is smooth, smooth is fast."),
      b.divider(),
      b.columns([b.h(3, "Owners"), b.li("Ada: exports"), b.li("Grace: review")], [b.h(3, "Hours"), b.p("Weekdays, 9 to 5.")]),
      b.code("pnpm release --tag v1.4.0", "shell"),
      b.table([["Stage", "Who"], ["Tag", "Ada"], ["Rollout", "Grace"]]),
      b.bookmark("https://example.com/status", "Status page"),
    ],
    { icon: "📘", cover: "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg' width='1200' height='300'><defs><linearGradient id='g' x1='0' x2='1'><stop offset='0' stop-color='%23c7c4f5'/><stop offset='1' stop-color='%23f6d2b8'/></linearGradient></defs><rect width='1200' height='300' fill='url(%23g)'/></svg>" },
  );
  const rollback = notion.page("Rollback plan", [b.p("Revert the tag and redeploy the last good build."), b.callout("Tell support first.", "⚠️", "yellow_background")], { page: guide, icon: "↩️" });
  const tasks = notion.source("Release tasks", {
    page: guide,
    icon: "✅",
    properties: {
      Status: { type: "status", status: { options: [{ name: "To do", color: "gray" }, { name: "Doing", color: "blue" }, { name: "Done", color: "green" }] } },
      Owner: { type: "rich_text", rich_text: {} },
      Points: { type: "number", number: {} },
      Area: { type: "multi_select", multi_select: { options: [{ name: "api", color: "purple" }, { name: "web", color: "orange" }] } },
      Urgent: { type: "checkbox", checkbox: {} },
    },
  });
  const task = (name, status, color, owner, points, areas, urgent, body) =>
    notion.page(name, [b.p(body)], {
      source: tasks,
      props: {
        Status: { type: "status", status: { name: status, color } },
        Owner: { type: "rich_text", rich_text: rich(owner) },
        Points: { type: "number", number: points },
        Area: { type: "multi_select", multi_select: areas.map((a) => ({ name: a, color: a === "api" ? "purple" : "orange" })) },
        Urgent: { type: "checkbox", checkbox: urgent },
      },
    });
  const rows = {
    notes: task("Write the release notes", "Doing", "blue", "Ada", 3, ["web"], false, "Collect the merged pull requests and group them."),
    tag: task("Tag v1.4.0", "To do", "gray", "Grace", 1, ["api"], true, "Run the tag script from main."),
    smoke: task("Smoke test checkout", "Done", "green", "Ada", 5, ["api", "web"], false, "Place one order end to end."),
  };
  return { guide, rollback, tasks, rows };
}

/** A workspace the size of a small team's, as someone shares it on Notion's sign-in screen: 25 pages and 7 databases, some at the top, some nested, some rows. */
export function seedTeam(notion) {
  const team = seed(notion);
  const pages = seedPages(notion);
  const notes = notion.page("Meeting notes", [b.p("One page per meeting, newest first.")], { icon: "🗒️" });
  for (let i = 1; i <= 7; i++) notion.page(`Weekly sync ${String(i).padStart(2, "0")}`, [b.h(2, "Decisions"), b.li(`Decision ${i}`), b.h(2, "Follow-ups"), b.todo(`Follow-up ${i}`)], { page: notes });
  const onboarding = notion.page("Onboarding", [b.p("Welcome to the team."), b.todo("Get access to the repository"), b.todo("Read the handbook")], { icon: "👋" });
  const glossary = notion.page("Glossary", [b.p("Words the team uses."), b.li("Export: the nightly order file")]);
  for (const title of ["Roadmap", "Bugs", "Customers", "Objectives"]) notion.source(title);
  // A wiki the way people lay one out: sub-pages inside columns and a toggle, a link to another page, and a link to one that isn't shared.
  const secret = notion.page("Private notes", [b.p("Never shared.")]);
  notion.hide(secret);
  const wiki = notion.page("Product wiki", [b.p("Start here."), b.columns([b.h(3, "Areas")], [b.h(3, "More")]), b.toggle("Older pages", []), b.link(glossary), b.link(secret)], { icon: "/icons/gear_pink.svg" });
  const [left, right] = notion.children(notion.children(wiki).find((k) => k.type === "column_list").id).map((c) => c.id);
  const billing = notion.page("Billing", [b.p("How invoices are made.")], { inside: left });
  const search = notion.page("Search", [b.p("How search ranks results.")], { inside: right });
  const archive = notion.page("Archive", [b.p("Pages kept for reference.")], { inside: notion.children(wiki).find((k) => k.type === "toggle").id });
  const accounts = notion.page("Accounts and servers", [b.p("Logins nobody should paste into a prompt.")], { page: wiki });
  notion.state.workspaceIcon = "/icons/gear_pink.svg";
  return { ...team, ...pages, notes, onboarding, glossary, wiki, billing, search, archive, accounts, secret };
}

/** What the browser does once the person approves: follow the sign-in page back to Threadline. */
export async function approve(url) {
  const first = await fetch(url, { redirect: "manual" });
  const back = first.headers.get("location");
  if (!back) throw new Error(`the sign-in page didn't send the browser back (${first.status})`);
  const page = await fetch(back.replace("localhost", "127.0.0.1"));
  return page.text();
}
