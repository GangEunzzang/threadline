// A stand-in Notion API for journeys: pages, blocks, data sources, search, pagination, size limits, rate limiting, revoked tokens
// and the public-integration sign-in. The daemon reaches it through THREADLINE_NOTION_BASE; nothing reaches a real workspace.
import { createServer } from "node:http";

export const TOKEN = "ntn_e2e_token";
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
  columns: (...cols) => ({ type: "column_list", column_list: { children: cols.map((children) => ({ type: "column", column: { children } })) } }),
  /** Text in pieces: `b.text(["plain ", ["bold", { bold: true }], ["link", {}, "https://…"]])`. */
  text: (parts) => ({ type: "paragraph", paragraph: { rich_text: parts.flatMap((part) => (typeof part === "string" ? rich(part) : rich(part[0], part[1]).map((r) => (part[2] ? { ...r, text: { ...r.text, link: { url: part[2] } }, href: part[2] } : r)))) } }),
  table: (rows) => ({ type: "table", table: { table_width: rows[0].length, has_column_header: true, has_row_header: false, children: rows.map((r) => ({ type: "table_row", table_row: { cells: r.map((c) => rich(c)) } })) } }),
};

const fill = (list) =>
  (list ?? []).map((r) => {
    const content = r.text?.content ?? r.plain_text ?? "";
    return { type: "text", text: { content, link: r.text?.link ?? null }, plain_text: content, href: r.text?.link?.url ?? null, annotations: { bold: false, italic: false, strikethrough: false, underline: false, code: false, color: "default", ...(r.annotations ?? {}) } };
  });

export async function startNotion() {
  const pages = new Map();
  const blocks = new Map();
  const kids = new Map();
  const sources = new Map();
  const hidden = new Set();
  const seen = [];
  const state = { revoked: false, limit: 0, retryAfter: 1, minute: Math.floor(Date.now() / 60_000), seq: 0, workspace: "Acme", codes: new Set() };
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
    page(title, content = [], { page, source, props, icon, cover } = {}) {
      const pid = id("a");
      const parent = page ? { type: "page_id", page_id: page } : source ? { type: "data_source_id", data_source_id: source } : { type: "workspace", workspace: true };
      const name = source ? "Name" : "title";
      pages.set(pid, { object: "page", id: pid, url: url(pid), last_edited_time: stamp(), in_trash: false, icon: icon ? { type: "emoji", emoji: icon } : null, cover: cover ? { type: "external", external: { url: cover } } : null, parent, properties: { ...(props ?? {}), [name]: { id: "title", type: "title", title: rich(title) } } });
      for (const c of content) insert(pid, c);
      if (page) {
        blocks.set(`ref-${pid}`, { object: "block", id: pid, type: "child_page", parent: page, has_children: false, child_page: { title } });
        kids.set(page, [...(kids.get(page) ?? []), `ref-${pid}`]);
      }
      return pid;
    },
    /** A database: on its own, or inside a page (`{ page }`). `properties` is its schema beside the title, as Notion describes one. */
    source(title, { page, properties, icon } = {}) {
      const sid = id("d");
      const database = id("b");
      sources.set(sid, { title, database, properties: properties ?? {}, icon: icon ? { type: "emoji", emoji: icon } : null });
      if (page) {
        blocks.set(`ref-${database}`, { object: "block", id: database, type: "child_database", parent: page, has_children: false, child_database: { title } });
        kids.set(page, [...(kids.get(page) ?? []), `ref-${database}`]);
      }
      return sid;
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

  const page_of = (list, start, size) => {
    const from = Number(start ?? 0) || 0;
    const end = Math.min(from + size, list.length);
    return { object: "list", results: list.slice(from, end), has_more: end < list.length, next_cursor: end < list.length ? String(end) : null };
  };

  const server = createServer((req, res) => {
    const u = new URL(req.url, "http://x");
    const path = u.pathname.replace(/^\/v1\//, "");
    let raw = "";
    req.on("data", (d) => (raw += d));
    req.on("end", () => {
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
        const code = `code-${++state.seq}`;
        state.codes.add(code);
        const back = new URL(u.searchParams.get("redirect_uri"));
        back.searchParams.set("code", code);
        back.searchParams.set("state", u.searchParams.get("state"));
        res.writeHead(302, { Location: back.toString() });
        return res.end();
      }
      if (path === "oauth/token") {
        const basic = `Basic ${Buffer.from(`${CLIENT.id}:${CLIENT.secret}`).toString("base64")}`;
        if (auth !== basic) return fail(401, "unauthorized", "invalid client");
        if (!state.codes.delete(body.code)) return fail(400, "invalid_grant", "invalid code");
        return send(200, { access_token: TOKEN, token_type: "bearer", refresh_token: "nrt_e2e", bot_id: "bot-1", workspace_id: "ws-1", workspace_name: state.workspace, workspace_icon: null, owner: { type: "user" }, duplicated_template_id: null });
      }
      if (state.revoked || auth !== `Bearer ${TOKEN}`) return fail(401, "unauthorized", "API token is invalid.");
      if (state.offline) return req.socket.destroy();
      if (state.readOnly && req.method !== "GET" && path !== "search" && !path.endsWith("/query")) return fail(403, "restricted_resource", "Insufficient permissions for this endpoint.");
      if (state.limit > 0) {
        state.limit -= 1;
        return fail(429, "rate_limited", "You have been rate limited. Please try again in a few minutes.", { "Retry-After": String(state.retryAfter) });
      }
      const parts = path.split("/");
      const known = (i) => !hidden.has(i) && (pages.has(i) || blocks.has(i));
      try {
        if (req.method === "GET" && path === "users/me") return send(200, { object: "user", id: "bot-1", type: "bot", name: "Threadline docs", bot: { workspace_name: state.workspace, owner: { type: "workspace", workspace: true } } });
        if (req.method === "POST" && path === "search") {
          const q = (body.query ?? "").toLowerCase();
          const all = [
            ...[...pages.values()].filter((p) => !hidden.has(p.id) && !p.in_trash),
            ...[...sources.entries()].filter(([sid]) => !hidden.has(sid)).map(([sid, s]) => ({ object: "data_source", id: sid, title: rich(s.title), url: url(s.database), last_edited_time: stamp(), parent: { type: "database_id", database_id: s.database } })),
          ].filter((o) => !q || (o.object === "page" ? api.titleOf(o.id) : o.title[0].plain_text).toLowerCase().includes(q));
          return send(200, page_of(all, body.start_cursor, Math.min(body.page_size ?? 100, 100)));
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
          return send(200, page_of(api.children(parts[1]), u.searchParams.get("start_cursor"), Math.min(Number(u.searchParams.get("page_size") ?? 100), 100)));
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
          return send(200, page_of([...pages.values()].filter((p) => p.parent.data_source_id === parts[1] && !p.in_trash), body.start_cursor, Math.min(body.page_size ?? 100, 100)));
        }
      } catch (e) {
        return fail(400, "validation_error", String(e.message ?? e));
      }
      fail(400, "invalid_request_url", `no route ${req.method} ${u.pathname}`);
    });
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

/** What the browser does once the person approves: follow the sign-in page back to Threadline. */
export async function approve(url) {
  const first = await fetch(url, { redirect: "manual" });
  const back = first.headers.get("location");
  if (!back) throw new Error(`the sign-in page didn't send the browser back (${first.status})`);
  const page = await fetch(back.replace("localhost", "127.0.0.1"));
  return page.text();
}
