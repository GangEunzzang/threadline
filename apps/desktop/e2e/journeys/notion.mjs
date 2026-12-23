import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import { approve, b, CLIENT, OAUTH_TOKEN, seed, seedPages, seedTeam, startNotion, TOKEN } from "../fakes/notion.mjs";
import { mcp, tl } from "../lib/cli.mjs";

const SHOTS = process.env.NOTION_SHOTS;

/** One stand-in workspace per journey, so what one journey writes never shows in another. */
const servers = new Map();
const serverFor = async (journey) => {
  if (!servers.has(journey)) servers.set(journey, await startNotion());
  return servers.get(journey);
};
for (const name of ["Connect Notion with a token", "Read Notion pages as docs", "Notion on a repository with few docs", "Fix what stops Notion", "Sign in to Notion with a public integration", "Publish docs to Notion with a preview", "A page changed in Notion", "Publish from a repository with few docs", "Read a Notion page as a page", "A Notion database on a repository with few docs", "Edit a Notion page in place", "Edit a Notion row on a repository with few docs", "Docs and Notion in one place", "New page on a repository with few docs", "First Notion connect reads what was shared", "First Notion connect on a repository with few docs", "Notion connected with nothing shared yet", "Pages a wiki links to come with it", "Sub-pages in every column and why one isn’t read"]) await serverFor(name);

export const env = ({ journey }) => ({ THREADLINE_NOTION_BASE: servers.get(journey)?.url ?? "http://127.0.0.1:9", THREADLINE_OAUTH_PORT: "0" });

/** Keeps a picture of the screen in both themes when NOTION_SHOTS names a folder. */
async function shots(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ["light", "dark"]) {
    await t.page.evaluate((th) => document.documentElement.setAttribute("data-theme", th), theme);
    await t.page.waitForTimeout(300); // why: the theme's colour transition has no event to wait for; only runs when NOTION_SHOTS is set
    await t.page.screenshot({ path: join(SHOTS, `${name}-${theme}.png`) });
  }
  await t.page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
}

const row = (t) => t.page.locator('[data-service="notion"]').first();
/** Puts the caret at the end of a block's text: a click at its last line's right edge, the same on every platform. */
async function caretAtEnd(locator) {
  const box = await locator.boundingBox();
  await locator.click({ position: { x: box.width - 2, y: box.height - 6 } });
}
const view = (t) => t.rpc("notion.get", { repo: t.repo });
/** The first read has ended. */
const synced = (t) => t.until(async () => {
  const v = await view(t);
  return !v.syncing && v.synced_ms && v;
}, { what: "the sync to end" });

/** Presses Sync now and waits for that read to end; the time of the last read is taken first, so an earlier one isn't mistaken for it. */
async function syncNow(t) {
  const before = (await view(t)).synced_ms;
  await t.tap(t.page.getByRole("button", { name: "Sync now" }));
  return t.until(async () => {
    const v = await view(t);
    return !v.syncing && v.synced_ms !== before && v;
  }, { what: "the sync to end" });
}

/** Presses the plan's publish button and waits for that publish to end. */
async function confirmPublish(t, name) {
  const before = (await view(t)).last_publish?.at_ms;
  await t.tap(t.page.getByRole("button", { name }));
  return t.until(async () => {
    const v = await view(t);
    return !v.publishing && v.last_publish && v.last_publish.at_ms !== before && v;
  }, { what: "the publish to end" });
}

/** Settings → Notion: the workspace, the pages read and where docs are published. */
async function openPane(t) {
  await t.nav("Settings", "Notion");
  const pane = t.page.getByRole("region", { name: "Notion", exact: true });
  await t.see(pane.getByRole("heading", { name: "Notion", exact: true }));
  await pane.scrollIntoViewIfNeeded();
}

async function connect(t) {
  const c = await t.rpc("notion.connect", { token: TOKEN });
  if (c.state !== "connected") throw new Error(JSON.stringify(c));
}

/** Connect → the way to connect. */
async function connectWith(t, way) {
  await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
  const ways = row(t).getByRole("radiogroup", { name: "How to connect" });
  await t.see(ways.getByRole("radio", { name: /^Paste an integration token/ }));
  await t.see(ways.getByRole("radio", { name: /^Sign in in the browser/ }));
  if ((await t.page.getByLabel("Integration token").count()) || (await t.page.getByLabel("OAuth client ID").count())) throw new Error("a form is open before a way to connect was picked");
  await t.tap(ways.getByRole("radio", { name: new RegExp(`^${way}`) }));
}

const chooser = (t) => t.page.getByRole("dialog", { name: "Choose what to read" });

/** In the open chooser, leaves only `titles` ticked. */
async function tickOnly(t, titles) {
  const all = chooser(t).getByRole("checkbox", { name: "Select all shared" });
  await t.see(all);
  const state = await all.getAttribute("aria-checked");
  if (state === "mixed") await t.tap(all);
  if (state !== "false") await t.tap(all);
  for (const title of titles) await t.tap(chooser(t).getByRole("checkbox", { name: title, exact: true }));
}

/** Settings → Choose pages → only `titles` → Read. */
async function pick(t, titles) {
  await t.tap(t.page.getByRole("button", { name: "Choose pages" }));
  await tickOnly(t, titles);
  await t.tap(chooser(t).getByRole("button", { name: /^Read / }));
}

const kindRow = (t, kind) => t.page.locator(`[data-kind="${kind}"]`);

/** Switches a kind on and sends it to the page or database named. */
async function sendKind(t, kind, label, place) {
  await t.tap(kindRow(t, kind).getByRole("switch", { name: `Publish ${label}` }));
  await t.tap(t.page.getByRole("radio", { name: new RegExp(`^${place}`) }));
  await t.tap(t.page.getByRole("button", { name: "Choose", exact: true }));
  await t.see(kindRow(t, kind).getByText(new RegExp(`→ ${place}$`)));
}

const commit = (t, message, what = "src") => {
  execFileSync("git", ["add", what], { cwd: t.repo });
  execFileSync("git", ["commit", "-q", "-m", message], { cwd: t.repo });
};

/** Every file below `dir` whose text holds `needle`. */
function holding(dir, needle, out = []) {
  for (const name of existsSync(dir) ? readdirSync(dir) : []) {
    const file = join(dir, name);
    const s = statSync(file, { throwIfNoEntry: false });
    if (s?.isDirectory()) holding(file, needle, out);
    else if (s?.isFile() && name !== "secrets.json" && s.size < 5_000_000 && readFileSync(file).includes(needle)) out.push(file);
  }
  return out;
}

/** Nothing of a page read from Notion is in the repository: no file, and no mention in the files Threadline keeps there. */
function leftAlone(t, title) {
  if (existsSync(join(t.repo, "threadline", "notion"))) throw new Error("the pages were written into the repository");
  const status = execFileSync("git", ["status", "--porcelain", "--untracked-files=all"], { cwd: t.repo, encoding: "utf8" });
  if (status.includes("notion")) throw new Error(`the repository has Notion files: ${status}`);
  const named = [...holding(join(t.repo, "threadline"), title), ...holding(join(t.repo, "threadline"), "threadline/notion/")];
  if (named.length) throw new Error(`a page kept on this Mac is named in ${named.join(", ")}`);
}

/** The first connect, start to finish: sign in through the browser, choose what to read in Docs, the chosen pages are read and listed, one opens and an edit goes back. */
async function firstConnect(t, fixture, shot) {
  const notion = await serverFor(t.name);
  const ids = seedTeam(notion);
  // Answers take a moment and lists come ten at a time, as from the real service; an instant, single-page stand-in hid the wait and the cursors.
  notion.slow(25);
  notion.pageCap(10);
  const tree = t.page.getByRole("region", { name: "Notion", exact: true });
  const main = t.page.getByRole("article");
  const more = t.page.locator("main").getByRole("button", { name: "More", exact: true });
  const start = t.page.locator("[data-notion-start]");
  const strip = t.page.getByRole("toolbar", { name: "Docs health" });
  const fetched = (id) => notion.seen.some((r) => r.path === `pages/${id}` || r.path === `blocks/${id}/children`);
  await t.step("Connect asks which way first, with a line on when to use each", async () => {
    await t.open(t.fixture(fixture));
    await t.nav("Docs");
    if (await start.count()) throw new Error("Docs talks about Notion before it is connected");
    await openPane(t);
    await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
    const ways = row(t).getByRole("radiogroup", { name: "How to connect" });
    await t.see(ways.getByText("Quickest when you can create an internal integration in the workspace. Only workspace owners can."));
    await t.see(ways.getByText(/^For workspaces where you can’t create internal integrations\./));
    if ((await t.page.getByLabel("Integration token").count()) || (await t.page.getByLabel("OAuth client ID").count())) throw new Error("a form is open before a way to connect was picked");
    await ways.evaluate((el) => el.scrollIntoView({ block: "center" }));
    await shots(t, `${shot}-choose`);
    await t.tap(ways.getByRole("radio", { name: /^Sign in in the browser/ }));
    await t.see(/http:\/\/localhost:\d+\/callback/);
    await ways.evaluate((el) => el.scrollIntoView({ block: "start" }));
    await shots(t, `${shot}-browser`);
  });
  await t.step("Sign in through the browser with your own OAuth client", async () => {
    await t.page.getByLabel("OAuth client ID").fill(CLIENT.id);
    await t.page.getByLabel("OAuth client secret").fill(CLIENT.secret);
    await t.tap(row(t).getByRole("button", { name: "Save and sign in" }));
    const url = await t.until(async () => {
      const u = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      return u?.includes("/v1/oauth/authorize") && u;
    }, { what: "the sign-in page to open" });
    const page = await approve(url);
    if (!page.includes("Connected")) throw new Error(`the browser page said: ${page.slice(0, 200)}`);
  });
  await t.step("Connected: the card counts what was shared and reads none of it until you choose", async () => {
    await t.see("Acme · Threadline docs · Browser sign-in", 20_000);
    await t.see("It can see 25 pages and 7 databases.");
    await t.see(row(t).getByText("Nothing is read into Docs yet"));
    await t.see(row(t).getByRole("button", { name: "Choose what to read" }));
    if ((await row(t).innerText()).includes("/icons/")) throw new Error("the workspace's icon is drawn as its address");
    const v = await view(t);
    if (v.sources.length || v.docs.length || v.syncing) throw new Error("something was read before it was chosen");
    if (!v.connection.icon?.startsWith("https://www.notion.so/icons/")) throw new Error(`the workspace icon is ${v.connection.icon}`);
    const asked = notion.seen.filter((r) => r.path !== "oauth/token" && r.path !== "oauth/authorize");
    if (!asked.length || asked.some((r) => r.auth !== `Bearer ${OAUTH_TOKEN}`)) throw new Error("a request went without the token the sign-in gave");
    if (notion.seen.filter((r) => r.path === "search" && JSON.parse(r.body).start_cursor).length < 3) throw new Error("the search wasn't followed through its cursors");
    if (asked.some((r) => r.path.startsWith("pages/") || r.path.endsWith("/children"))) throw new Error("a page's text was fetched before anything was chosen");
    await row(t).scrollIntoViewIfNeeded();
    await shots(t, `${shot}-connected`);
  });
  await t.step("Docs has one card for it; Choose what to read opens the shared pages as a tree, all ticked", async () => {
    await t.nav("Docs");
    const card = t.page.getByRole("region", { name: "Notion is connected · 25 pages and 7 databases shared" });
    await t.see(card.getByText("Nothing is read until you choose. Only the pages you tick come into Docs and are shown to agents."));
    await t.tap(more);
    await t.see(t.page.getByRole("menuitem", { name: "Notion · nothing read yet" }));
    await t.page.keyboard.press("Escape");
    const box = await card.boundingBox();
    const main = await t.page.locator("main").boundingBox();
    if (box.height > 48 || box.width < main.width - 24) throw new Error(`the line about Notion is ${Math.round(box.width)} by ${Math.round(box.height)}px beside docs`);
    await shots(t, `${shot}-docs-card`);
    await t.tap(card.getByRole("button", { name: "Choose what to read" }));
    await t.see(chooser(t).getByRole("button", { name: "Read 25 pages" }), 20_000);
    if ((await chooser(t).getByRole("checkbox", { name: "Select all shared" }).getAttribute("aria-checked")) !== "true") throw new Error("not everything is ticked to start with");
    await t.see(chooser(t).getByRole("checkbox", { name: "Runbooks", exact: true }).getByText("Database · 2 rows"));
    for (const hidden of ["Restart the worker", "Weekly sync 01", "Billing", "Accounts and servers"]) if (await chooser(t).getByRole("checkbox", { name: hidden, exact: true }).count()) throw new Error(`${hidden} is listed at the top instead of under what it sits in`);
    if ((await chooser(t).innerText()).includes("/icons/")) throw new Error("an icon is drawn as its address");
    await shots(t, `${shot}-chooser`);
  });
  await t.step("Pages inside columns and toggles sit under their page; one page is left out and the count follows", async () => {
    await t.tap(chooser(t).getByRole("button", { name: "Show the pages under Product wiki" }));
    for (const title of ["Billing", "Search", "Archive", "Accounts and servers"]) await t.see(chooser(t).getByRole("checkbox", { name: title, exact: true }));
    await t.tap(chooser(t).getByRole("checkbox", { name: "Accounts and servers", exact: true }));
    await t.see(chooser(t).getByRole("button", { name: "Read 24 pages" }));
    if ((await chooser(t).getByRole("checkbox", { name: "Product wiki", exact: true }).getAttribute("aria-checked")) !== "mixed") throw new Error("the wiki doesn't show that one of its pages is left out");
    await t.page.getByLabel("Search pages and databases").fill("weekly");
    await t.until(async () => (await chooser(t).getByRole("checkbox").count()) === 7, { what: "the search to narrow the list" });
    await t.page.getByLabel("Search pages and databases").fill("");
    await shots(t, `${shot}-chooser-one-out`);
    await t.tap(chooser(t).getByRole("button", { name: "Read 24 pages" }));
    await t.see(t.page.getByRole("status", { name: "Reading your pages from Notion…" }));
    await shots(t, `${shot}-docs-reading`);
    await t.see(tree.getByText("24 pages"), 60_000);
    if (await start.count()) throw new Error("the card is still up after the read");
    const v = await view(t);
    if (v.docs.length !== 24 || v.databases.length !== 7 || v.issue) throw new Error(`${v.docs.length} docs, ${v.databases.length} databases, ${JSON.stringify(v.issue)}`);
    if (v.docs.some((d) => d.title === "Accounts and servers") || fetched(ids.accounts)) throw new Error("the page left out was read");
    for (const title of ["Billing", "Search", "Archive", "Glossary"]) if (!v.docs.some((d) => d.title === title)) throw new Error(`${title} wasn't read`);
    if ([...holding(join(t.work, "data"), "Logins nobody should paste"), ...holding(t.repo, "Logins nobody should paste")].length) throw new Error("the text of the page left out is on this Mac");
    if (notion.writes().length) throw new Error(`reading wrote to Notion: ${JSON.stringify(notion.writes())}`);
  });
  await t.step("The pages sit in a Notion section at the top of the list, counted in the strip and in ⋯", async () => {
    await t.see(tree.getByText("Notion · Acme"));
    for (const title of ["Team handbook", "Launch guide", "Meeting notes", "Onboarding", "Runbooks", "Roadmap", "Product wiki"]) await t.see(tree.getByRole("button", { name: title, exact: true }));
    const top = (await tree.boundingBox()).y;
    const docs = (await t.page.getByRole("button", { name: fixture === "pocket" ? "Pocket" : "Shop", exact: true }).first().boundingBox()).y;
    if (top > docs) throw new Error("the Notion section is below the repository's docs");
    if ((await tree.innerText()).includes("/icons/")) throw new Error("an icon is drawn as its address");
    await t.tap(more);
    await t.see(t.page.getByRole("menuitem", { name: /^Notion · 24 pages · Synced / }));
    await t.page.keyboard.press("Escape");
    await shots(t, `${shot}-docs`);
    await t.tap(tree.getByRole("button", { name: "Collapse Notion · Acme" }));
    if (await tree.getByRole("button", { name: "Onboarding", exact: true }).count()) throw new Error("the section didn't fold");
    await t.tap(strip.getByRole("button", { name: "Notion 24" }));
    await t.see(tree.getByRole("button", { name: "Onboarding", exact: true }));
  });
  await t.step("The section's head stays put and takes a click while the list is scrolled under it", async () => {
    const size = t.page.viewportSize();
    await t.page.setViewportSize({ width: size.width, height: 420 });
    const head = tree.getByRole("button", { name: "Collapse Notion · Acme" });
    const before = (await head.boundingBox()).y;
    await tree.getByRole("button", { name: "Meeting notes", exact: true }).hover();
    await t.page.mouse.wheel(0, 120);
    await t.until(async () => (await tree.evaluate((el) => el.parentElement.scrollTop)) > 60, { what: "the docs list scrolled" });
    const after = (await head.boundingBox()).y;
    if (Math.abs(after - before) > 2) throw new Error(`the Notion head moved ${Math.round(before - after)}px with the list`);
    await t.tap(head);
    if (await tree.getByRole("button", { name: "Onboarding", exact: true }).count()) throw new Error("a click on the head while scrolled didn't fold the section");
    await t.tap(tree.getByRole("button", { name: "Expand Notion · Acme" }));
    await t.see(tree.getByRole("button", { name: "Onboarding", exact: true }));
    await t.page.setViewportSize(size);
  });
  await t.step("In the wiki, sub-pages open here; a page that wasn’t read says so and opens in Notion", async () => {
    await t.tap(tree.getByRole("button", { name: "Product wiki", exact: true }));
    await t.see(main.getByText("Start here."));
    const glossary = main.getByRole("button", { name: "Glossary", exact: true });
    await t.see(glossary);
    await t.tap(main.getByText("Older pages"));
    for (const title of ["Billing", "Search", "Archive", "Glossary"]) if (await main.getByRole("button", { name: title, exact: true }).isDisabled()) throw new Error(`${title} is a dead button`);
    for (const [name, id, why] of [[/^Accounts and servers\s*Open in Notion$/, ids.accounts, "Left out when you chose what to read."], [/^A page in Notion\s*Open in Notion$/, ids.secret, "Notion says it isn’t shared with Threadline docs."]]) {
      const link = main.getByRole("button", { name });
      if (!(await link.getAttribute("title"))?.startsWith(why)) throw new Error(`${name} doesn't say why it isn't here: ${await link.getAttribute("title")}`);
      await t.tap(link);
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (opened !== `https://www.notion.so/${id.replaceAll("-", "")}`) throw new Error(`opened ${opened}`);
    }
    await shots(t, `${shot}-wiki`);
    await t.tap(main.getByRole("button", { name: "Billing", exact: true }));
    await t.see(main.getByText("How invoices are made."));
    for (const title of ["Billing", "Search", "Archive"]) await t.see(tree.getByRole("button", { name: title, exact: true }));
  });
  await t.step("Open a page, type into a block, and the edit is in Notion", async () => {
    await t.tap(tree.getByRole("button", { name: "Onboarding", exact: true }));
    await t.see(main.getByText("Welcome to the team."));
    await t.tap(main.getByText("Welcome to the team."));
    const editor = main.getByRole("textbox", { name: "Editing Onboarding" });
    await t.until(() => editor.evaluate((el) => document.activeElement === el), { what: "the caret to be in the editor" });
    await caretAtEnd(editor.locator("p", { hasText: "Welcome to the team." }));
    await t.page.keyboard.type(" Ask anything.");
    await t.until(() => notion.text(ids.onboarding).some((l) => l.includes("Welcome to the team. Ask anything.")), { what: "the edit to reach Notion", timeout: 30_000 });
    await t.see(main.getByRole("status").filter({ hasText: /^Synced to Notion · just now$/ }), 30_000);
    const writes = notion.writes().map((r) => `${r.method} ${r.path}`);
    if (writes.length < 1 || writes.some((w) => !/^PATCH blocks\/[^/]+$/.test(w))) throw new Error(writes.join(", "));
    await shots(t, `${shot}-edited`);
  });
  await t.step("Agents get only what was chosen, and the command line says which repository it speaks of", async () => {
    const status = (await tl(t, "", ["notion", "status"])).out;
    if (!new RegExp(`Reads in ${fixture}-\\w+: .*Product wiki \\(page\\).* · 24 pages as docs`).test(status)) throw new Error(status);
    const known = await t.rpc("notion.read", { repo: t.repo, target: "Billing" });
    if (!known.markdown.includes("How invoices are made.")) throw new Error(JSON.stringify(known));
    const docs = await t.rpc("docs.get", { repo: t.repo });
    if (JSON.stringify(docs).includes("Accounts and servers")) throw new Error("the page left out is among the docs agents are briefed with");
  });
  await t.step("In Korean the same path reads in Korean", async () => {
    await t.lang("ko");
    await t.nav("문서");
    const ko = t.page.getByRole("region", { name: "Notion", exact: true });
    await t.see(ko.getByText("문서 24개"));
    await t.nav("설정", "Notion");
    await row(t).scrollIntoViewIfNeeded();
    await t.see(row(t).getByText("문서 24개가 문서 화면에 있어요"));
    await t.see(row(t).getByRole("button", { name: "문서 열기" }));
    await t.see("문서 25개, 데이터베이스 7개에 접근할 수 있어요.");
    await shots(t, `${shot}-connected-ko`);
    await t.tap(t.page.getByRole("button", { name: "문서 고르기" }));
    const dialog = t.page.getByRole("dialog", { name: "읽을 문서 고르기" });
    await t.see(dialog.getByRole("button", { name: "문서 24개 읽기" }), 20_000);
    await t.see(dialog.getByRole("checkbox", { name: "공유된 것 모두 선택" }));
    await t.see(dialog.getByRole("checkbox", { name: "Runbooks", exact: true }).getByText("데이터베이스 · 행 2개"));
    await shots(t, `${shot}-chooser-ko`);
    await t.tap(dialog.getByRole("button", { name: "취소" }));
    await t.tap(row(t).getByRole("button", { name: "연결 끊기" }));
    await t.tap(row(t).getByRole("button", { name: "연결", exact: true }));
    const ways = row(t).getByRole("radiogroup", { name: "연결 방법" });
    await t.see(ways.getByRole("radio", { name: /^통합 토큰 붙여넣기/ }));
    await t.see(ways.getByRole("radio", { name: /^브라우저에서 로그인/ }));
    await t.see(ways.getByText(/^내부 통합을 만들 수 없는 워크스페이스라면 이쪽이에요\./));
    const english = await row(t).evaluate((el) => (el.innerText.match(/[A-Za-z]{4,}/g) ?? []).filter((w) => !["Notion", "OAuth"].includes(w)));
    if (english.length) throw new Error(`English in the Korean card: ${english.join(", ")}`);
    await ways.evaluate((el) => el.scrollIntoView({ block: "center" }));
    await shots(t, `${shot}-choose-ko`);
    await t.tap(row(t).getByRole("button", { name: "닫기" }));
    await t.lang("en");
  });
  await t.step("Nothing was written into the repository", async () => {
    leftAlone(t, "Onboarding");
  });
}

/** Rewrites what the repository remembers about Notion, in the app's own store, the way an older build would have left it. */
function rewriteState(t, mine, change) {
  const stores = [];
  const walk = (dir) => {
    for (const name of readdirSync(dir)) {
      const file = join(dir, name);
      const s = statSync(file, { throwIfNoEntry: false });
      if (s?.isDirectory()) walk(file);
      else if (s?.isFile() && s.size >= 16 && readFileSync(file).subarray(0, 15).toString() === "SQLite format 3") stores.push(file);
    }
  };
  walk(join(t.work, "data"));
  let done = 0;
  for (const file of stores) {
    const db = new DatabaseSync(file);
    try {
      const rows = db.prepare("SELECT key, value FROM local_state WHERE key = 'local:notion'").all();
      for (const r of rows) {
        const state = JSON.parse(r.value);
        if (!mine(state)) continue;
        change(state);
        db.prepare("UPDATE local_state SET value = ? WHERE key = ?").run(JSON.stringify(state), r.key);
        done += 1;
      }
    } catch {
      // not the store that keeps it
    } finally {
      db.close();
    }
  }
  if (done !== 1) throw new Error(`rewrote the Notion state in ${done} stores`);
}

export default {
  "Sub-pages in every column and why one isn’t read": async (t) => {
    const notion = await serverFor(t.name);
    const wiki = notion.page("Product wiki", [b.p("Start here."), b.columns([b.h(3, "Areas")], [b.h(3, "More")])]);
    const [left, right] = notion.children(notion.children(wiki).find((k) => k.type === "column_list").id).map((c) => c.id);
    const first = ["Billing", "Search", "Exports"].map((title) => notion.page(title, [b.p(`About ${title.toLowerCase()}.`)], { inside: left }));
    // Linked views of databases sit before the second column's pages: Notion gives an integration nothing for one and an error for the other.
    notion.linked("Open tasks", right);
    notion.linked("Roadmap view", right, { refuse: true });
    const second = ["Accounts", "Reports"].map((title) => notion.page(title, [b.p(`About ${title.toLowerCase()}.`)], { inside: right }));
    for (const title of ["Invoices", "Refunds"]) notion.page(title, [b.p("Text.")], { page: first[0] });
    for (const title of ["Glossary", "Changelog"]) notion.page(title, [b.p("Text.")], { page: wiki });
    const tree = t.page.getByRole("region", { name: "Notion", exact: true });
    const main = t.page.getByRole("article");
    const read = (n) => t.until(async () => {
      const v = await view(t);
      return !v.syncing && v.docs.length === n && v;
    }, { what: `${n} pages to be read` });
    await t.step("A wiki with three sub-pages in one column and, after two linked database views, two in the other: all ten pages are read and the views are named", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: wiki, kind: "page", title: "Product wiki", url: "" }] });
      const v = await read(10);
      if (v.issue || v.skipped.map((x) => `${x.title}:${x.reason}`).join() !== "Open tasks:unreadable,Roadmap view:unreadable") throw new Error(JSON.stringify([v.issue, v.skipped]));
      await t.nav("Docs");
      await t.see(tree.getByText("10 pages"));
      for (const title of ["Billing", "Search", "Exports", "Accounts", "Reports", "Glossary", "Changelog"]) await t.see(tree.getByRole("button", { name: title, exact: true }));
      const order = notion.seen.map((r) => r.path);
      if (order.indexOf(`pages/${second[1]}`) > order.findIndex((path) => path.startsWith("pages/") && notion.titleOf(path.slice(6)) === "Invoices")) throw new Error("the second column waited for the first sub-page's own pages");
    });
    await t.step("One page is left out by choice and Notion stops sharing another: Settings, the page and the command line each say which and why", async () => {
      await openPane(t);
      await t.tap(t.page.getByRole("button", { name: "Choose pages" }));
      await t.tap(chooser(t).getByRole("button", { name: "Show the pages under Product wiki" }));
      await t.tap(chooser(t).getByRole("checkbox", { name: "Accounts", exact: true }));
      notion.hide(second[1]);
      await t.tap(chooser(t).getByRole("button", { name: "Read 9 pages" }));
      const v = await read(8);
      if (v.skipped.map((x) => `${x.title}:${x.reason}`).sort().join() !== "Accounts:left_out,Open tasks:unreadable,Reports:not_shared,Roadmap view:unreadable") throw new Error(JSON.stringify(v.skipped));
      const list = t.page.getByRole("group", { name: "4 pages found under these and not read" });
      await list.scrollIntoViewIfNeeded();
      await t.see(list.locator('[data-skipped="left_out"]').getByText("In Product wiki · Left out when you chose what to read. Tick it under Choose pages to read it."));
      await t.see(list.locator('[data-skipped="not_shared"]').getByText(/^In Product wiki · Notion says it isn’t shared with Threadline docs\./));
      await t.see(list.locator('[data-skipped="unreadable"]').filter({ hasText: "Open tasks" }).getByText(/Notion won’t hand it to an integration; a linked view of a database is like that\./));
      await shots(t, "skipped");
      const status = (await tl(t, "", ["notion", "status"])).out;
      if (!status.includes("Open tasks (under Product wiki) · Notion won't hand it to an integration: It has no data source an integration can read") || !/Roadmap view \(under Product wiki\) · Notion won't hand it to an integration: .*Linked databases are not supported/.test(status)) throw new Error(status);
      if (!status.includes("Found but not read: 4") || !status.includes("Accounts (under Product wiki) · left out when choosing what to read") || !/Reports \(under Product wiki\) · Notion says it isn't shared with the integration/.test(status)) throw new Error(status);
      const logged = readdirSync(t.work).filter((f) => f.endsWith("-daemon.log")).some((f) => readFileSync(join(t.work, f), "utf8").includes("not read: Reports (under Product wiki)"));
      if (!logged) throw new Error("the log doesn't say which page wasn't read");
      await t.nav("Docs");
      await t.tap(tree.getByRole("button", { name: "Product wiki", exact: true }));
      const hint = await main.getByRole("button", { name: /^Reports/ }).getAttribute("title");
      if (!hint?.startsWith("Notion says it isn’t shared with Threadline docs.")) throw new Error(`the link says: ${hint}`);
      const left = await main.getByRole("button", { name: /^Accounts/ }).getAttribute("title");
      if (!left?.startsWith("Left out when you chose what to read.")) throw new Error(`the link says: ${left}`);
    });
    await t.step("A sync Notion stops says so in Docs and names what it was reading; coming back to Docs tries again by itself", async () => {
      notion.limit(1000, 30);
      await t.more("Sync now");
      await t.until(async () => {
        const v = await view(t);
        return !v.syncing && v.issue?.kind === "rate_limited";
      }, { what: "the sync to be turned away" });
      const slow = t.page.getByRole("alert", { name: "Notion asked to slow down" });
      await t.see(slow.getByText("Try again in 30 seconds. What was read so far is kept."));
      await t.see(tree.getByText("8 pages"));
      const status = (await tl(t, "", ["notion", "status"])).out;
      if (!status.includes("Needs you: Notion asked to slow down. Try again in 30 seconds. (reading Product wiki)")) throw new Error(status);
      const logged = readdirSync(t.work).filter((f) => f.endsWith("-daemon.log")).some((f) => readFileSync(join(t.work, f), "utf8").includes("stopped at Product wiki: Notion asked to slow down"));
      if (!logged) throw new Error("the log doesn't say where the sync stopped");
      await shots(t, "sync-stopped");
      notion.limit(0);
      await t.nav("Rules");
      await t.nav("Docs");
      await t.until(async () => {
        const v = await view(t);
        return !v.syncing && !v.issue;
      }, { what: "the sync to be tried again by itself" });
      await t.until(async () => (await t.page.getByRole("alert", { name: "Notion asked to slow down" }).count()) === 0, { what: "the card to go once the sync went through" });
    });
    await t.step("In Korean the reasons read in Korean", async () => {
      await t.lang("ko");
      await t.nav("설정");
      const list = t.page.getByRole("group", { name: "이 문서들 아래에서 찾았지만 읽지 않은 문서 4개" });
      await list.scrollIntoViewIfNeeded();
      await t.see(list.getByText(/읽을 문서를 고를 때 뺀 문서예요\./));
      await t.see(list.getByText(/Notion이 Threadline docs와 공유되지 않았다고 해요\./));
      await shots(t, "skipped-ko");
      await t.lang("en");
    });
  },
  "Pages a wiki links to come with it": async (t) => {
    const notion = await serverFor(t.name);
    const billing = notion.page("Billing", [b.p("How invoices are made.")]);
    const search = notion.page("Search", [b.p("How search ranks results.")]);
    const notes = notion.page("Field notes", [b.p("What customers said.")]);
    const wiki = notion.page("Product wiki", [b.p("Start here."), b.columns([b.h(3, "Areas"), b.link(billing)], [b.h(3, "More"), b.mention(search, "Search"), b.text(["See the ", ["field notes", {}, `https://www.notion.so/${notes.replaceAll("-", "")}`], "."])])]);
    const tree = t.page.getByRole("region", { name: "Notion", exact: true });
    const main = t.page.getByRole("article");
    const read = (n) => t.until(async () => {
      const v = await view(t);
      return !v.syncing && v.docs.length === n && v;
    }, { what: `${n} pages to be read` });
    const reopen = async () => {
      await t.nav("Rules");
      await t.nav("Docs");
    };
    await t.step("Only the wiki is picked; the pages its columns link to, mention and link in text are read with it", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: wiki, kind: "page", title: "Product wiki", url: "" }] });
      const v = await read(4);
      if (v.docs.map((d) => d.title).sort().join() !== "Billing,Field notes,Product wiki,Search") throw new Error(JSON.stringify(v.docs.map((d) => d.title)));
      await t.nav("Docs");
      await t.see(tree.getByText("4 pages"));
      for (const title of ["Billing", "Search", "Field notes"]) await t.see(tree.getByRole("button", { name: title, exact: true }));
      await t.tap(tree.getByRole("button", { name: "Product wiki", exact: true }));
      await t.tap(main.getByRole("button", { name: "Billing", exact: true }));
      await t.see(main.getByText("How invoices are made."));
      await shots(t, "wiki-links");
    });
    await t.step("A store left by an older build, with nothing edited in Notion since: the next sync walks the wiki again and the pages come back", async () => {
      rewriteState(t, (state) => state.sources?.some((x) => x.id === wiki), (state) => {
        for (const [id, doc] of Object.entries(state.docs)) {
          if (id !== wiki) delete state.docs[id];
          else Object.assign(doc, { children: [], links: undefined, walk: undefined });
        }
      });
      if ((await view(t)).docs.length !== 1) throw new Error("the older state wasn't taken");
      const before = notion.seen.length;
      await t.rpc("notion.sync", { repo: t.repo });
      await read(4);
      if (!notion.seen.slice(before).some((r) => r.path === `blocks/${wiki}/children`)) throw new Error("the wiki wasn't walked again");
      await reopen();
      await t.see(tree.getByText("4 pages"));
    });
    await t.step("A page linked inside a column later, without the wiki’s edit time moving: Sync now finds it", async () => {
      const pricing = notion.page("Pricing", [b.p("Plans and prices.")]);
      const column = notion.children(notion.children(wiki).find((k) => k.type === "column_list").id)[0].id;
      const edited = notion.pages.get(wiki).last_edited_time;
      notion.put(column, b.link(pricing));
      if (notion.pages.get(wiki).last_edited_time !== edited) throw new Error("the stand-in moved the wiki's edit time");
      // That a sync trusting edit times misses it is in the unit test: here a page read moments ago is read once more anyway.
      await reopen();
      const before = notion.seen.length;
      await t.more("Sync now");
      await read(5);
      await t.see(tree.getByRole("button", { name: "Pricing", exact: true }), 20_000);
      for (const id of [wiki, billing, search, notes]) if (!notion.seen.slice(before).some((r) => r.path === `blocks/${id}/children`)) throw new Error("Sync now didn't walk every page again");
      if (notion.writes().length) throw new Error(`reading wrote to Notion: ${JSON.stringify(notion.writes())}`);
    });
  },
  "First Notion connect reads what was shared": (t) => firstConnect(t, "shop", "first"),
  "First Notion connect on a repository with few docs": (t) => firstConnect(t, "pocket", "first-pocket"),
  "Notion connected with nothing shared yet": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seed(notion);
    for (const id of Object.values(ids)) notion.hide(id);
    const tree = t.page.getByRole("region", { name: "Notion", exact: true });
    const reopen = async () => {
      await t.nav("Rules");
      await t.nav("Docs");
    };
    await t.step("Connected with no page shared: Docs says what to do in Notion instead of staying empty", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await t.nav("Docs");
      const card = t.page.getByRole("region", { name: "Notion is connected, but no page is shared with it yet" });
      await t.see(card.getByText(/add Threadline docs\. Sub-pages come along\. Then check again\.$/));
      await shots(t, "nothing-shared");
      await t.tap(card.getByRole("button", { name: "Check again" }));
      await t.see(card);
      if ((await view(t)).sources.length) throw new Error("something was picked with nothing shared");
    });
    await t.step("Share pages in Notion, Check again, and the same card asks what to read", async () => {
      for (const id of Object.values(ids)) notion.show(id);
      await t.tap(t.page.getByRole("region", { name: "Notion is connected, but no page is shared with it yet" }).getByRole("button", { name: "Check again" }));
      const card = t.page.getByRole("region", { name: "Notion is connected · 5 pages and 2 databases shared" });
      await t.see(card.getByText("Nothing is read until you choose. Only the pages you tick come into Docs and are shown to agents."));
      await t.tap(card.getByRole("button", { name: "Choose what to read" }));
      await t.tap(chooser(t).getByRole("button", { name: "Read 5 pages" }));
      await t.see(tree.getByText("5 pages"), 30_000);
      await t.see(tree.getByRole("button", { name: "Team handbook", exact: true }));
      if (await t.page.locator("[data-notion-start]").count()) throw new Error("the card is still up after the read");
    });
    await t.step("When Notion turns the request away, the chooser and Docs say so, with the way on", async () => {
      await t.rpc("notion.sources", { repo: t.repo, sources: [] });
      await reopen();
      const card = t.page.getByRole("region", { name: "Notion is connected · 5 pages and 2 databases shared" });
      await t.tap(card.getByRole("button", { name: "Dismiss" }));
      await reopen();
      if (await card.count()) throw new Error("the line about Notion is back after it was dismissed");
      await t.page.evaluate(() => localStorage.removeItem("threadline.notion.start.dismissed"));
      await t.page.reload();
      notion.limit(1000, 30);
      await t.tap(card.getByRole("button", { name: "Choose what to read" }));
      await t.see(chooser(t).getByRole("alert").filter({ hasText: "Notion asked to slow down. Try again in 30 seconds." }));
      if (!(await chooser(t).getByRole("button", { name: "Read", exact: true }).isDisabled())) throw new Error("Read is offered with nothing listed");
      await t.tap(chooser(t).getByRole("button", { name: "Cancel" }));
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.handbook, kind: "page", title: "Team handbook", url: "" }] });
      await t.until(async () => !(await view(t)).syncing, { what: "the read to be turned away" });
      // Coming back to Docs tries the stopped sync again by itself; with Notion still turning requests away it stops again, and only then is the card pressed.
      const asked = notion.seen.length;
      await reopen();
      await t.until(async () => notion.seen.length > asked && !(await view(t)).syncing, { what: "the sync to be tried again by itself" });
      const slow = t.page.getByRole("alert", { name: "Notion asked to slow down" });
      await t.see(slow.getByText("Try again in 30 seconds. What was read so far is kept."));
      await t.see(slow.getByRole("button", { name: "Try again" }));
      await shots(t, "first-read-slow");
      notion.limit(0);
      await t.tap(slow.getByRole("button", { name: "Try again" }));
      await t.see(tree.getByText("2 pages"), 30_000);
      if (await t.page.locator("[data-notion-start]").count()) throw new Error("the card is still up after the read");
    });
    await t.step("In Korean the card reads in Korean", async () => {
      for (const id of Object.values(ids)) notion.hide(id);
      await t.rpc("notion.sources", { repo: t.repo, sources: [] });
      await t.rpc("notion.recount");
      await t.lang("ko");
      await t.nav("문서");
      await t.see(t.page.getByRole("region", { name: "Notion에 연결됐지만 아직 공유된 문서가 없어요" }));
      await t.see(t.page.getByRole("button", { name: "다시 확인" }));
      await shots(t, "nothing-shared-ko");
      await t.lang("en");
    });
  },
  "Connect Notion with a token": async (t) => {
    const notion = await serverFor(t.name);
    seed(notion);
    await t.step("Settings → Docs shows Notion, not connected", async () => {
      await t.open(t.fixture());
      await t.nav("Settings", "Notion");
      await row(t).scrollIntoViewIfNeeded();
      await t.see(row(t).getByText("Not connected"));
      await shots(t, "settings-off");
    });
    await t.step("Connect opens the guided card", async () => {
      await connectWith(t, "Paste an integration token");
      await t.see("Create an internal integration in Notion and pick your workspace.");
      await t.see("Read content");
      await t.see(/Connections/);
      await t.tap(row(t).getByRole("button", { name: "Open Notion" }));
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (opened !== "https://www.notion.so/profile/integrations") throw new Error(`opened ${opened}`);
      if (await row(t).getByRole("button", { name: "Save", exact: true }).isEnabled()) throw new Error("Save is on before a token");
      await row(t).scrollIntoViewIfNeeded();
      await shots(t, "connect-card");
    });
    await t.step("A token Notion turns down is said so and not saved", async () => {
      await t.page.getByLabel("Integration token").fill("ntn_wrong");
      await t.tap(row(t).getByRole("button", { name: "Save", exact: true }));
      await t.see(/Notion didn’t accept that token|Notion didn't accept that token/);
      if ((await t.rpc("notion.connection")).state !== "off") throw new Error("a rejected token connected");
    });
    await t.step("The right token connects: workspace, integration and what it can see", async () => {
      await t.page.getByLabel("Integration token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Save", exact: true }));
      await t.see("Acme · Threadline docs · Integration token");
      await t.see("It can see 5 pages and 2 databases.");
      await t.tap(row(t).getByRole("button", { name: "Show", exact: true }));
      await t.see(row(t).getByText("Team handbook"));
      await t.see(row(t).getByText("Runbooks"));
      await row(t).scrollIntoViewIfNeeded();
      await shots(t, "connected");
    });
    await t.step("The token is in the secret store only: not in the repository, the app data or the log", async () => {
      const kept = [...holding(t.repo, TOKEN), ...holding(join(t.work, "data"), TOKEN), ...holding(t.work, TOKEN).filter((f) => f.endsWith(".log"))];
      if (kept.length) throw new Error(`the token is in ${kept.join(", ")}`);
      if (!notion.seen.every((r) => r.version === "2025-09-03")) throw new Error("a request went without the API version");
    });
    await t.step("Sharing one more page and checking again counts it", async () => {
      notion.page("Onboarding", [b.p("Welcome.")]);
      await t.tap(row(t).getByRole("button", { name: "Check again" }));
      await t.see("It can see 6 pages and 2 databases.");
    });
    await t.step("In Korean and dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.nav("설정", "Notion");
      await row(t).scrollIntoViewIfNeeded();
      await t.see("Acme · Threadline docs · 통합 토큰");
      await t.lang("en");
      await t.theme("light");
      await t.nav("Settings", "Notion");
    });
    await t.step("Disconnect removes it", async () => {
      await row(t).scrollIntoViewIfNeeded();
      await t.tap(row(t).getByRole("button", { name: "Disconnect" }));
      await t.see(row(t).getByText("Not connected"));
      const before = notion.seen.length;
      const found = await t.rpc("notion.search", { query: "" });
      if (found.issue?.kind !== "not_connected" || notion.seen.length !== before) throw new Error("still reaching Notion after disconnecting");
    });
  },

  "Read Notion pages as docs": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seed(notion, { file: "src/cart.js" });
    await t.step("Settings → Notion, connected, nothing picked yet", async () => {
      await t.open(t.fixture());
      await connect(t);
      await t.nav("Docs");
      await shots(t, "docs-strip");
      await openPane(t);
      await t.see("No pages picked yet. Choose the pages and databases this repository’s docs live in; nothing else is read.");
      await shots(t, "pane-empty");
    });
    await t.step("The chooser lists what the integration sees as a tree, and searches it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Choose pages" }));
      await t.see(chooser(t).getByRole("checkbox", { name: "Team handbook", exact: true }));
      await t.see(chooser(t).getByRole("checkbox", { name: "Runbooks", exact: true }).getByText("Database · 2 rows"));
      if (await chooser(t).getByRole("checkbox", { name: "Restart the worker", exact: true }).count()) throw new Error("a database's rows are listed one by one");
      if (await chooser(t).getByRole("checkbox", { name: "Release checklist", exact: true }).count()) throw new Error("a sub-page is listed beside its parent instead of under it");
      await t.tap(chooser(t).getByRole("button", { name: "Show the pages under Team handbook" }));
      await t.see(chooser(t).getByRole("checkbox", { name: "Release checklist", exact: true }));
      await t.page.getByLabel("Search pages and databases").fill("runb");
      await t.until(async () => (await chooser(t).getByRole("checkbox").count()) === 1, { what: "the search to narrow the list" });
      await t.see(chooser(t).getByRole("checkbox", { name: "Runbooks", exact: true }));
      await t.page.getByLabel("Search pages and databases").fill("");
      await tickOnly(t, []);
      const read = chooser(t).getByRole("button", { name: "Read", exact: true });
      if (!(await read.isDisabled())) throw new Error("Read is offered with nothing ticked");
      await t.tap(chooser(t).getByRole("checkbox", { name: "Team handbook", exact: true }));
      await t.tap(chooser(t).getByRole("checkbox", { name: "Runbooks", exact: true }));
      await shots(t, "picker");
      await t.tap(chooser(t).getByRole("button", { name: "Read 4 pages" }));
    });
    await t.step("The pages come in: the handbook, its sub-page and both database rows", async () => {
      const v = await synced(t);
      if (v.docs.length !== 4) throw new Error(`read ${v.docs.map((d) => d.title).join(", ")}`);
      await t.see("Page and its sub-pages · 2 pages read");
      await t.see("Database · 2 pages read");
      await t.see(/4 pages · Synced/);
      await shots(t, "pane-sources");
    });
    await t.step("They are kept on this Mac, not in the repository", async () => {
      leftAlone(t, "Team handbook");
    });
    await t.step("They are docs: listed, rendered, with where they came from", async () => {
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: "Team handbook", exact: true }).first());
      await t.see(t.page.getByRole("heading", { name: "Team handbook", level: 1 }));
      await t.see("Orders are exported every night.");
      await t.see(t.page.getByRole("cell", { name: "Grace" }));
      await t.see(/^Synced /);
      await shots(t, "doc");
      await t.tap(t.page.getByRole("button", { name: "Open in Notion" }));
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (opened !== notion.pages.get(ids.handbook).url) throw new Error(`opened ${opened}`);
    });
    await t.step("Front matter carries a database row’s properties; the docs index, search and the briefing see the pages", async () => {
      const docs = await t.rpc("docs.get", { repo: t.repo });
      const handbook = docs.docs.find((d) => d.title === "Team handbook");
      const runbook = docs.docs.find((d) => d.title === "Restart the worker");
      if (!handbook || !runbook) throw new Error(`docs: ${docs.docs.map((d) => d.path).join(", ")}`);
      if (!handbook.refs.includes("src/cart.js")) throw new Error(`the handbook's code reference wasn't linked: ${JSON.stringify(handbook.refs)}`);
      const text = await t.rpc("docs.read", { repo: t.repo, path: runbook.path });
      if (!text.includes("owner: Ada") || !text.includes("status: Live") || !text.includes("source: notion")) throw new Error(text.slice(0, 400));
      const hits = await t.rpc("docs.search", { repo: t.repo, query: "warehouse" });
      if (!hits.some((h) => h.path === handbook.path)) throw new Error(`search missed it: ${JSON.stringify(hits)}`);
      if (docs.health.total < 5) throw new Error(`health counts ${docs.health.total} docs`);
      const brief = await t.rpc("context.get", { repo: t.repo, query: "src/cart.js", budget: 4000 });
      if (!brief.docs.some((d) => d.path === handbook.path)) throw new Error(`the briefing left the handbook out: ${JSON.stringify(brief.docs)}`);
      await t.page.getByLabel("Search titles and text").fill("warehouse");
      await t.see(t.page.getByRole("button", { name: /Team handbook/ }).first());
      await t.page.getByLabel("Search titles and text").fill("");
    });
    await t.step("A teammate’s edit comes in with Sync now", async () => {
      await openPane(t);
      notion.edit(ids.checklist, [b.ol("Tag the release"), b.ol("Ship it"), b.ol("Tell the team")]);
      await syncNow(t);
      const v = await view(t);
      const text = await t.rpc("docs.read", { repo: t.repo, path: v.docs.find((d) => d.title === "Release checklist").path });
      if (!text.includes("3. Tell the team")) throw new Error(text);
    });
    await t.step("Agents read and search over the command line’s API", async () => {
      const found = await t.rpc("notion.search", { query: "restart" });
      if (found.items.map((i) => i.title).join() !== "Restart the worker") throw new Error(JSON.stringify(found));
      const page = await t.rpc("notion.read", { repo: t.repo, target: notion.pages.get(ids.rotate).url });
      if (page.title !== "Rotate the keys" || !page.markdown.includes("Every quarter.") || !page.path) throw new Error(JSON.stringify(page));
      const fresh = await t.rpc("notion.read", { target: ids.shared });
      if (!fresh.markdown.includes("Docs Threadline publishes for the team.") || fresh.path) throw new Error(JSON.stringify(fresh));
      const status = (await tl(t, "", ["notion", "status"])).out;
      if (!status.includes("Notion: connected to Acme as Threadline docs") || !/Reads in shop-\w+: Runbooks \(database\), Team handbook \(page\) · 4 pages as docs/.test(status)) throw new Error(status);
      const listed = (await tl(t, "", ["notion", "search", "rotate"])).out;
      if (!listed.includes("Rotate the keys") || !listed.startsWith("page  ")) throw new Error(listed);
      const read = (await tl(t, "", ["notion", "read", page.path])).out;
      if (!read.includes("# Rotate the keys") || !read.includes("owner: Grace")) throw new Error(read);
      const m = await mcp(t);
      const tools = (await m.request("tools/list")).tools.filter((x) => x.name.startsWith("notion_"));
      if (tools.length !== 4 || tools.some((x) => x.name !== "notion_publish" && !x.annotations?.readOnlyHint)) throw new Error(JSON.stringify(tools.map((x) => [x.name, x.annotations])));
      const hit = JSON.stringify(await m.tool("notion_search", { query: "handbook" }));
      const text = JSON.stringify(await m.tool("notion_read", { target: ids.handbook }));
      m.close();
      if (!hit.includes("Team handbook") || !text.includes("Orders are exported every night.")) throw new Error(`${hit.slice(0, 300)} ${text.slice(0, 300)}`);
      if (notion.writes().length) throw new Error(`reading wrote to Notion: ${JSON.stringify(notion.writes())}`);
    });
    await t.step("Keeping them in the repository moves them under threadline/notion; removing a source removes its pages", async () => {
      await t.tap(t.page.getByRole("switch", { name: "Keep these pages in the repository" }));
      await t.see("Written to threadline/notion/, so they can be committed.");
      await t.until(() => existsSync(join(t.repo, "threadline", "notion")) && readdirSync(join(t.repo, "threadline", "notion")).length === 4, { what: "the pages to move into the repository" });
      await t.tap(t.page.getByRole("button", { name: "Stop reading Runbooks" }));
      const v = await t.until(async () => {
        const now = await view(t);
        return !now.syncing && now.docs.length === 2 && now;
      }, { what: "the runbooks to go" });
      if (readdirSync(join(t.repo, "threadline", "notion")).filter((f) => f.endsWith(".md")).length !== 2) throw new Error("the removed source's files stayed");
      if (v.sources.length !== 1) throw new Error(JSON.stringify(v.sources));
    });
  },

  "Notion on a repository with few docs": async (t) => {
    const notion = await serverFor(t.name);
    seed(notion);
    await t.step("A sparse repository: connect from Repository setup’s Notion row", async () => {
      await t.open(t.fixture("pocket"));
      const setup = await t.rpc("repo.setup", { repo: t.repo });
      if (!setup) throw new Error("no setup report");
      await openPane(t);
      await t.see(row(t).getByText("Not connected"));
      await shots(t, "pocket-pane-off");
      await connectWith(t, "Paste an integration token");
      await t.page.getByLabel("Integration token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Save", exact: true }));
      await t.see("Acme · Threadline docs · Integration token");
    });
    await t.step("Pick the runbooks database and see its rows as docs", async () => {
      await t.see(row(t).getByText("Nothing is read into Docs yet"));
      if ((await view(t)).sources.length) throw new Error("something was read before it was chosen");
      await pick(t, ["Runbooks"]);
      const v = await t.until(async () => {
        const now = await view(t);
        return !now.syncing && now.docs.length === 2 && now;
      }, { what: "the runbooks to be read" });
      if (v.docs.length !== 2) throw new Error(JSON.stringify(v.docs.map((d) => d.title)));
      await t.see("Database · 2 pages read");
      await shots(t, "pocket-pane");
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: /Restart the worker/ }).first());
      await t.see("Run make restart and watch the queue.");
      await shots(t, "pocket-doc");
    });
    await t.step("Nothing was written into the repository", async () => {
      leftAlone(t, "Restart the worker");
    });
  },

  "Fix what stops Notion": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seed(notion);
    await t.step("Pages picked, then the workspace disconnected: the card asks to connect", async () => {
      await t.open(t.fixture());
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.handbook, kind: "page", title: "Team handbook", url: "" }, { id: ids.runbooks, kind: "database", title: "Runbooks", url: "" }] });
      await synced(t);
      await t.rpc("notion.disconnect");
      await openPane(t);
      await t.see(t.page.getByRole("heading", { name: "Connect Notion first" }));
      await shots(t, "card-not-connected");
      await t.tap(t.page.getByRole("button", { name: "Connect Notion" }));
      await t.tap(row(t).getByRole("radio", { name: /^Paste an integration token/ }));
      await t.page.getByLabel("Integration token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Save", exact: true }));
      await t.see("Acme · Threadline docs · Integration token");
    });
    await t.step("A database no longer shared: the card names it and the pages already read stay", async () => {
      notion.hide(ids.runbooks);
      await t.tap(t.page.getByRole("button", { name: "Sync now" }));
      await t.see(t.page.getByRole("heading", { name: "“Runbooks” isn’t shared with the integration" }));
      await t.see(/Connections → add Threadline docs/);
      if ((await view(t)).docs.length !== 4) throw new Error("pages of the unshared database were dropped");
      await shots(t, "card-not-shared");
      notion.show(ids.runbooks);
      await t.tap(t.page.getByRole("button", { name: "Try again" }));
      await t.until(async () => !(await view(t)).issue && !(await view(t)).syncing, { what: "the card to clear" });
    });
    await t.step("Rate limited: the card says how long, and trying again works", async () => {
      notion.limit(1, 60);
      await t.tap(t.page.getByRole("button", { name: "Sync now" }));
      await t.see(t.page.getByRole("heading", { name: "Notion asked to slow down" }));
      await t.see("Try again in 60 seconds. What was read so far is kept.");
      await shots(t, "card-rate-limited");
      await t.tap(t.page.getByRole("button", { name: "Try again" }));
      await t.until(async () => !(await view(t)).issue && !(await view(t)).syncing, { what: "the card to clear" });
    });
    await t.step("A short rate limit is waited out without a card", async () => {
      notion.limit(2, 1);
      const v = await syncNow(t);
      if (v.issue) throw new Error(JSON.stringify(v.issue));
    });
    await t.step("A revoked token: the card offers Reconnect, and a new token fixes it", async () => {
      notion.revoke();
      await t.tap(t.page.getByRole("button", { name: "Sync now" }));
      await t.see(t.page.getByRole("heading", { name: "Notion turned the saved token down" }));
      await t.see(row(t).getByText(/Token turned down/));
      if ((await view(t)).docs.length !== 4) throw new Error("pages were dropped when the token was revoked");
      await shots(t, "card-revoked");
      notion.revoke(false);
      await t.tap(t.page.getByRole("button", { name: "Reconnect" }).first());
      await t.page.getByLabel("Integration token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Save", exact: true }));
      await t.see("Acme · Threadline docs · Integration token");
      await t.until(async () => (await view(t)).connection.state === "connected", { what: "the connection to come back" });
    });
    await t.step("Repository setup shows the Notion row", async () => {
      await t.nav("Repository setup");
      const line = t.page.getByText("Connected to Acme. 4 pages are read as docs here.");
      await line.scrollIntoViewIfNeeded();
      await t.see(line);
      await shots(t, "setup-row");
    });
  },

  "Sign in to Notion with a public integration": async (t) => {
    const notion = await serverFor(t.name);
    seed(notion);
    await t.step("The sign-in asks for your own public integration, and says why", async () => {
      await t.open(t.fixture());
      await t.nav("Settings", "Notion");
      await row(t).scrollIntoViewIfNeeded();
      await connectWith(t, "Sign in in the browser");
      await t.see(/Notion’s sign-in needs a client secret, so Threadline ships none/);
      await t.see(/http:\/\/localhost:\d+\/callback/);
      if (await row(t).getByRole("button", { name: "Save and sign in" }).isEnabled()) throw new Error("Save is on before an ID and secret");
      await row(t).scrollIntoViewIfNeeded();
      await shots(t, "browser-card");
    });
    await t.step("Save the client ID and secret, and the browser opens Notion’s sign-in", async () => {
      await t.page.getByLabel("OAuth client ID").fill(CLIENT.id);
      await t.page.getByLabel("OAuth client secret").fill(CLIENT.secret);
      await t.tap(row(t).getByRole("button", { name: "Save and sign in" }));
      await t.see("Finish signing in in your browser, and pick the pages to share.");
      const url = await t.until(async () => {
        const u = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
        return u?.includes("/v1/oauth/authorize") && u;
      }, { what: "the sign-in page to open" });
      if (!url.includes(`client_id=${CLIENT.id}`) || !url.includes("owner=user") || url.includes(CLIENT.secret)) throw new Error(`not Notion's sign-in: ${url}`);
      const page = await approve(url);
      if (!page.includes("Connected")) throw new Error(`the browser page said: ${page.slice(0, 200)}`);
    });
    await t.step("Approving connects the workspace", async () => {
      await t.see("Acme · Threadline docs · Browser sign-in", 15_000);
      const exchange = notion.seen.find((r) => r.path === "oauth/token");
      if (!exchange?.auth.startsWith("Basic ")) throw new Error("the code wasn't exchanged with the client's own secret");
      const kept = [...holding(t.repo, CLIENT.secret), ...holding(join(t.work, "data"), CLIENT.secret)];
      if (kept.length) throw new Error(`the client secret is in ${kept.join(", ")}`);
    });
    await t.step("Disconnect removes the token and the client secret", async () => {
      await row(t).scrollIntoViewIfNeeded();
      await t.tap(row(t).getByRole("button", { name: "Disconnect" }));
      await t.see(row(t).getByText("Not connected"));
      if ((await t.rpc("notion.connection")).browser_ready) throw new Error("the client secret outlived Disconnect");
    });
  },

  "Publish docs to Notion with a preview": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seed(notion);
    const before = { handbook: notion.text(ids.handbook).join("\n"), checklist: notion.text(ids.checklist).join("\n") };
    await t.step("Every kind is off; switching Docs on asks where they go", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      for (const k of ["docs", "reference", "decisions", "reports", "wiki"]) await t.see(kindRow(t, k).getByText(/^Off ·/));
      if (await t.page.getByRole("button", { name: "Review and publish" }).isEnabled()) throw new Error("Review is on with every kind off");
      await kindRow(t, "docs").scrollIntoViewIfNeeded();
      await shots(t, "publish-off");
      await sendKind(t, "docs", "Docs", "Engineering docs");
      await sendKind(t, "reference", "Generated reference", "Engineering docs");
    });
    await t.step("Review and publish shows the plan and writes nothing", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review and publish" }));
      await t.see(t.page.getByRole("heading", { name: "Publish to Notion" }).last());
      const row = t.page.locator('tr[data-path="docs/checkout.md"]');
      await t.see(row.getByText("Create"));
      await t.see(row.getByText("Engineering docs"));
      await t.see(t.page.locator('tr[data-path="threadline/reference/environment.md"]').getByText("Create"));
      await t.see(/to create/);
      await t.see(/requests to Notion, paced to its rate limit/);
      await shots(t, "publish-preview");
      if (notion.writes().length) throw new Error(`the preview wrote to Notion: ${JSON.stringify(notion.writes())}`);
      await t.tap(t.page.getByRole("button", { name: "Cancel" }));
      if (notion.writes().length) throw new Error("cancelling wrote to Notion");
    });
    await t.step("Agents can’t publish without a confirmation, and see the same plan", async () => {
      const refused = await t.client.send("notion.publish", { repo: t.repo, paths: ["docs/checkout.md"], confirm: false });
      if (refused.ok || !String(refused.result).includes("confirmation")) throw new Error(JSON.stringify(refused));
      const plan = await t.rpc("notion.plan", { repo: t.repo });
      if (plan.creates < 2 || plan.updates !== 0 || !plan.items.every((i) => i.blocks > 0 && i.place === "Engineering docs")) throw new Error(JSON.stringify(plan));
      const off = await t.rpc("notion.plan", { repo: t.repo, paths: ["threadline/wiki/index.md"] });
      if (off.items.length) throw new Error("a kind that is off was planned");
      const dry = (await tl(t, "", ["notion", "publish", "--dry-run"])).out;
      if (!/Plan: \d+ to create, 0 to update/.test(dry) || !dry.includes("create    docs/checkout.md") || !dry.includes("→ Engineering docs")) throw new Error(dry);
      const bare = (await tl(t, "", ["notion", "publish", "docs/checkout.md"])).out;
      if (!bare.includes("Nothing was published. Run it again with --confirm")) throw new Error(bare);
      const m = await mcp(t);
      const asked = JSON.stringify(await m.tool("notion_publish", { paths: ["docs/checkout.md"] }));
      m.close();
      if (!asked.includes("Nothing was published. Call again with confirm: true")) throw new Error(asked.slice(0, 400));
      if (notion.writes().length) throw new Error("planning wrote to Notion");
    });
    let page;
    await t.step("Confirming creates the pages under the destination, with the docs’ content", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review and publish" }));
      const v = await confirmPublish(t, /^Publish \d+ pages$/);
      page = v.published.find((p) => p.path === "docs/checkout.md");
      if (!page || page.state !== "current") throw new Error(JSON.stringify(v.published));
      if (notion.pages.get(page.page).parent.page_id !== ids.shared) throw new Error("the page isn't under the destination");
      const text = notion.text(page.page).join("\n");
      if (notion.titleOf(page.page) !== "Checkout" || !text.includes("paragraph:") || text.includes("heading_1: Checkout")) throw new Error(text);
      const reference = v.published.find((p) => p.path === "threadline/reference/environment.md");
      if (!notion.text(reference.page).some((l) => l.startsWith("table"))) throw new Error(notion.text(reference.page).join("\n"));
      await t.see(/Last publish just now: \d+ created, 0 updated\./);
      await t.see(kindRow(t, "docs").getByText(/in Notion → Engineering docs$/));
      await shots(t, "publish-done");
    });
    await t.step("Pages Threadline didn’t create are untouched", async () => {
      if (notion.text(ids.handbook).join("\n") !== before.handbook || notion.text(ids.checklist).join("\n") !== before.checklist) throw new Error("a teammate's page changed");
      const strangers = notion.writes().filter((r) => r.path.includes(ids.handbook) || r.path.includes(ids.checklist) || r.path.includes(ids.restart));
      if (strangers.length) throw new Error(JSON.stringify(strangers));
    });
    await t.step("Publishing again has nothing to do", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review and publish" }));
      await t.see("Everything is already in Notion as it is here.");
      if (await t.page.getByRole("button", { name: /^Publish \d+ pages?$/ }).isEnabled()) throw new Error("Publish is on with nothing to send");
      await t.tap(t.page.getByRole("button", { name: "Cancel" }));
    });
    await t.step("A changed doc is updated in place: same page, the blocks around the change kept", async () => {
      const ids0 = notion.children(page.page).map((blk) => blk.id);
      const file = join(t.repo, "docs", "checkout.md");
      writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n\n## Refunds\n\nRefunds go back to the card within a week.\n`);
      const row = t.page.locator('[data-doc="docs/checkout.md"]');
      await t.until(async () => (await view(t)).published.find((p) => p.path === "docs/checkout.md").state === "changed_here", { what: "the doc to show as changed" });
      await t.page.reload();
      await openPane(t);
      await t.see(row.getByText("Changed here since it was published"));
      await row.scrollIntoViewIfNeeded();
      await shots(t, "publish-changed-here");
      await t.tap(row.getByRole("button", { name: "Publish update" }));
      await t.see(t.page.locator('tr[data-path="docs/checkout.md"]').getByText("Update"));
      await shots(t, "publish-update-preview");
      const deletes = notion.seen.filter((r) => r.method === "DELETE").length;
      const v = await confirmPublish(t, "Publish 1 page");
      const now = v.published.find((p) => p.path === "docs/checkout.md");
      if (now.page !== page.page) throw new Error("the update made a new page instead of editing the old one");
      const ids1 = notion.children(page.page).map((blk) => blk.id);
      if (ids1.length !== ids0.length + 2 || ids0.some((id, i) => ids1[i] !== id)) throw new Error(`blocks were replaced: ${ids0.join()} → ${ids1.join()}`);
      if (notion.seen.filter((r) => r.method === "DELETE").length !== deletes) throw new Error("an unchanged block was deleted");
      if (!notion.text(page.page).join("\n").includes("Refunds go back to the card within a week.")) throw new Error(notion.text(page.page).join("\n"));
    });
    await t.step("Opening the Notion settings read Notion again by itself, since nothing had been read yet", async () => {
      await t.until(async () => (await view(t)).synced_ms, { what: "Notion to be read by itself" });
      const v = await synced(t);
      if (v.issue || v.published.some((p) => p.state !== "current")) throw new Error(JSON.stringify([v.issue, v.published.map((p) => p.state)]));
    });
    await t.step("Keep published pages in sync queues the next change for one click", async () => {
      await t.tap(t.page.getByRole("switch", { name: "Keep published pages in sync" }));
      await t.see("When a published doc changes, its update waits here for one click.");
      const file = join(t.repo, "docs", "checkout.md");
      writeFileSync(file, readFileSync(file, "utf8").replace("within a week", "within three days"));
      const writes = notion.writes().length;
      await t.until(async () => (await view(t)).waiting.length === 1, { what: "the update to queue" });
      await t.page.reload();
      await openPane(t);
      await t.see(t.page.getByRole("heading", { name: "1 update is waiting" }));
      if (notion.writes().length !== writes) throw new Error("the change was written without asking");
      await shots(t, "publish-waiting");
      await t.tap(t.page.getByRole("button", { name: "Review updates" }));
      await confirmPublish(t, "Publish 1 page");
      if (!notion.text(page.page).join("\n").includes("within three days")) throw new Error("the queued update didn't go out");
      if ((await view(t)).waiting.length) throw new Error("the queue didn't clear");
    });
    await t.step("An existing page is only used when linked by hand", async () => {
      const mine = notion.page("Old checkout notes", [b.p("To be replaced.")]);
      await t.rpc("notion.unlink", { repo: t.repo, path: "docs/checkout.md" });
      await t.page.reload();
      await openPane(t);
      await t.tap(t.page.getByRole("button", { name: "Review and publish" }));
      const row = t.page.locator('tr[data-path="docs/checkout.md"]');
      await t.see(row.getByText("Create"));
      await t.tap(row.getByRole("button", { name: "Use an existing page" }));
      await t.tap(t.page.getByRole("radio", { name: /^Old checkout notes/ }));
      await t.tap(t.page.getByRole("button", { name: "Choose", exact: true }));
      await t.see(row.getByText("Update"));
      await t.see(row.getByText("Linked by you. Its content becomes this doc."));
      await confirmPublish(t, "Publish 1 page");
      if (!notion.text(mine).join("\n").includes("within three days") || notion.titleOf(mine) !== "Checkout") throw new Error(notion.text(mine).join("\n"));
    });
    await t.step("The doc itself says it is in Notion", async () => {
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: /^Checkout/ }).first());
      await t.see("In Notion");
      await t.see(/Published just now\. The page there matches this doc\./);
      await shots(t, "publish-doc");
    });
  },

  "A page changed in Notion": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seed(notion, { file: "src/cart.js" });
    let checklist;
    await t.step("A page read in and changed here, then edited by a teammate: it waits for a choice", async () => {
      await t.open(t.fixture());
      await connect(t);
      await t.rpc("notion.settings", { repo: t.repo, in_repo: true });
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.handbook, kind: "page", title: "Team handbook", url: "" }] });
      const v = await synced(t);
      checklist = v.docs.find((d) => d.title === "Release checklist");
      const file = join(t.repo, checklist.path);
      writeFileSync(file, readFileSync(file, "utf8").replace("2. Ship it", "2. Ship it on Tuesday"));
      notion.edit(ids.checklist, [b.ol("Tag the release"), b.ol("Ship it"), b.ol("Tell the team")]);
      await openPane(t);
      await syncNow(t);
      const row = t.page.locator(`[data-doc="${checklist.path}"]`);
      await t.see(row.getByText("Changed in Notion"));
      if (!readFileSync(file, "utf8").includes("Ship it on Tuesday")) throw new Error("the copy here was replaced without asking");
      await row.scrollIntoViewIfNeeded();
      await shots(t, "conflict-row");
    });
    await t.step("See the difference shows both sides; Open in Notion goes to the page", async () => {
      await t.tap(t.page.locator(`[data-doc="${checklist.path}"]`).getByRole("button", { name: "See the difference" }));
      await t.see(t.page.getByRole("heading", { name: "“Release checklist” changed in Notion" }));
      const mine = t.page.getByLabel("Here", { exact: true });
      const theirs = t.page.getByLabel("In Notion", { exact: true });
      await t.see(mine.locator('[data-kind="gone"]', { hasText: "2. Ship it on Tuesday" }));
      await t.see(theirs.locator('[data-kind="new"]', { hasText: "3. Tell the team" }));
      await shots(t, "conflict-diff");
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Open in Notion" }));
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (opened !== notion.pages.get(ids.checklist).url) throw new Error(`opened ${opened}`);
    });
    await t.step("Take their version replaces the copy here", async () => {
      await t.tap(t.page.getByRole("button", { name: "Take their version" }));
      await t.until(async () => (await view(t)).docs.find((d) => d.path === checklist.path).state === "current", { what: "the choice to settle" });
      const text = readFileSync(join(t.repo, checklist.path), "utf8");
      if (!text.includes("3. Tell the team") || text.includes("Tuesday")) throw new Error(text);
    });
    let page;
    await t.step("A published page a teammate edits is flagged too", async () => {
      await t.rpc("notion.kind", { repo: t.repo, kind: "docs", on: true, place: { id: ids.shared, kind: "page", title: "Engineering docs", url: "" } });
      await t.rpc("notion.publish", { repo: t.repo, paths: ["docs/checkout.md"], confirm: true, wait: true });
      page = (await view(t)).published.find((p) => p.path === "docs/checkout.md");
      notion.edit(page.page, [b.p("A teammate rewrote this in Notion.")]);
      await t.page.reload();
      await openPane(t);
      await syncNow(t);
      await t.see(t.page.locator('[data-doc="docs/checkout.md"]').getByText("Changed in Notion"));
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: /^Checkout/ }).first());
      await t.see("Someone edited the page in Notion and this copy differs. Compare them and pick one.");
      await shots(t, "conflict-doc");
    });
    await t.step("Keep mine leaves Notion alone until the update is published", async () => {
      await t.tap(t.page.getByRole("button", { name: "See the difference" }));
      await t.see(t.page.getByLabel("In Notion", { exact: true }).locator('[data-kind="new"]', { hasText: "A teammate rewrote this in Notion." }));
      const writes = notion.writes().length;
      await t.tap(t.page.getByRole("button", { name: "Keep mine" }));
      await t.see("In Notion · changed here since");
      if (notion.writes().length !== writes) throw new Error("Keep mine wrote to Notion");
      if (!notion.text(page.page).join("\n").includes("A teammate rewrote this")) throw new Error("the teammate's page changed early");
      await t.tap(t.page.getByRole("button", { name: "Publish update" }));
      await t.see(t.page.locator('tr[data-path="docs/checkout.md"]').getByText("Update"));
      await confirmPublish(t, "Publish 1 page");
      if (notion.text(page.page).join("\n").includes("A teammate rewrote this")) throw new Error("the page wasn't brought back to the doc");
      await t.see(/Published just now\. The page there matches this doc\./);
    });
    await t.step("Code the page points at changes: the page is flagged like a local doc, with Draft update", async () => {
      const big = Array.from({ length: 40 }, (_, i) => `export const step${i} = ${i};`).join("\n");
      writeFileSync(join(t.repo, "src", "cart.js"), `${readFileSync(join(t.repo, "src", "cart.js"), "utf8")}\n${big}\n`);
      commit(t, "Rework the cart");
      const handbook = await t.until(async () => {
        const docs = await t.rpc("docs.get", { repo: t.repo });
        const d = docs.docs.find((x) => x.title === "Team handbook");
        return d?.stale && d;
      }, { what: "the handbook to be flagged", timeout: 30_000 });
      if (!handbook.stale.files.includes("src/cart.js")) throw new Error(JSON.stringify(handbook.stale));
      await t.page.reload();
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: "Team handbook", exact: true }).first());
      await t.see(t.page.getByRole("button", { name: "Draft update" }));
      await t.see(/^Synced /);
      await shots(t, "stale-notion-doc");
    });
  },

  "Publish from a repository with few docs": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seed(notion);
    await t.step("A sparse repository: send Docs to a database", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await openPane(t);
      await sendKind(t, "docs", "Docs", "Decision log");
      await kindRow(t, "docs").scrollIntoViewIfNeeded();
      await shots(t, "pocket-publish");
    });
    await t.step("The plan lists its few docs; publishing adds them as rows", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review and publish" }));
      await t.see(t.page.locator('tr[data-path="README.md"]').getByText("Create"));
      await shots(t, "pocket-preview");
      const v = await confirmPublish(t, /^Publish \d+ pages?$/);
      const readme = v.published.find((p) => p.path === "README.md");
      if (notion.pages.get(readme.page).parent.data_source_id !== ids.decisions) throw new Error("not a row of the database");
      if (v.last_publish.failed.length) throw new Error(JSON.stringify(v.last_publish));
    });
    await t.step("From the command line: --confirm publishes the plan, and an agent’s confirm: true does too", async () => {
      const file = join(t.repo, "README.md");
      writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n\nReleased every Friday.\n`);
      const done = (await tl(t, "", ["notion", "publish", "README.md", "--confirm"])).out;
      if (!done.includes("Published: 0 created, 1 updated")) throw new Error(done);
      const readme = (await view(t)).published.find((p) => p.path === "README.md");
      if (!notion.text(readme.page).join("\n").includes("Released every Friday.")) throw new Error(notion.text(readme.page).join("\n"));
      writeFileSync(file, `${readFileSync(file, "utf8").trimEnd()}\n\nHotfixes any day.\n`);
      const m = await mcp(t);
      const said = JSON.stringify(await m.tool("notion_publish", { paths: ["README.md"], confirm: true }));
      m.close();
      if (!said.includes("0 created, 1 updated") || !notion.text(readme.page).join("\n").includes("Hotfixes any day.")) throw new Error(said.slice(0, 400));
      const again = (await tl(t, "", ["notion", "publish", "--confirm"])).out;
      if (!again.includes("Nothing to publish")) throw new Error(again);
    });
  },
  "Read a Notion page as a page": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seedPages(notion);
    const main = t.page.getByRole("article");
    await t.step("Pick the Launch guide: the workspace's pages are a tree beside the repository's docs", async () => {
      await t.open(t.fixture());
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.guide, kind: "page", title: "Launch guide", url: "" }] });
      const v = await synced(t);
      if (v.docs.length !== 5 || v.databases.length !== 1) throw new Error(`read ${v.docs.map((d) => d.title).join(", ")} and ${v.databases.length} databases`);
      await t.nav("Docs");
      const tree = t.page.getByRole("region", { name: "Notion", exact: true });
      await t.see(tree.getByText("Acme"));
      await t.see(tree.getByText("5 pages"));
      await t.see(tree.getByRole("button", { name: "Launch guide", exact: true }));
      await t.see(tree.getByRole("button", { name: "Rollback plan", exact: true }));
      await t.see(tree.getByRole("button", { name: "Release tasks", exact: true }));
      if (await t.page.getByRole("region", { name: "Unsorted" }).getByRole("button", { name: /Launch guide/ }).count()) throw new Error("the page is listed twice: in the tree and among the repository's docs");
      await t.tap(tree.getByRole("button", { name: "Collapse Launch guide" }));
      await t.until(async () => (await tree.getByRole("button", { name: "Rollback plan", exact: true }).count()) === 0, { what: "the tree to close" });
      await t.tap(tree.getByRole("button", { name: "Expand Launch guide" }));
      await t.tap(tree.getByRole("button", { name: "Launch guide", exact: true }));
    });
    await t.step("The page reads as it does in Notion: cover, icon, title, callout, to-dos, a toggle that opens", async () => {
      await t.see(main.getByRole("heading", { name: "Launch guide", level: 1 }));
      await t.see(main.getByRole("navigation", { name: "Where this page is in Notion" }).getByText("Acme"));
      await t.see(main.getByRole("note").getByText("Read this before the first release."));
      if (!(await main.locator("img").first().getAttribute("src"))?.startsWith("data:image/svg")) throw new Error("the cover isn't shown");
      await t.see(main.getByRole("heading", { name: "Before you start", level: 2 }));
      const boxes = main.getByRole("checkbox");
      if (!(await boxes.nth(0).isChecked()) || (await boxes.nth(1).isChecked())) throw new Error("the to-dos lost their state");
      if (await main.getByText("Fix it on the branch and run the checks again.").count()) throw new Error("the toggle is open before anyone opened it");
      await t.tap(main.getByRole("button", { name: "What if a check fails?" }));
      await t.see(main.getByText("Fix it on the branch and run the checks again."));
      await t.see(main.getByText("Patch releases skip the notes"));
      await t.see(main.getByText("Slow is smooth, smooth is fast."));
      await t.see(main.getByRole("heading", { name: "Owners" }));
      await t.see(main.getByRole("columnheader", { name: "Who" }));
      await t.see(main.getByRole("link", { name: /Status page/ }));
      await t.see(main.getByText("pnpm release --tag v1.4.0"));
      await shots(t, "page");
      await t.tap(main.getByRole("link", { name: "release notes" }));
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (opened !== "https://example.com/releases") throw new Error(`opened ${opened}`);
    });
    await t.step("The database inside it is a table: properties as columns, sort, filter, a board by status", async () => {
      const db = main.getByRole("region", { name: "Release tasks" });
      await db.scrollIntoViewIfNeeded();
      for (const name of ["Name", "Area", "Owner", "Points", "Status", "Urgent"]) await t.see(db.getByRole("columnheader", { name: new RegExp(name) }));
      await t.see(db.getByText("3 rows"));
      const titles = async () => (await db.getByRole("rowheader").allTextContents()).map((s) => s.trim());
      await t.tap(db.getByRole("button", { name: "Sort by Points" }));
      if ((await titles()).join() !== "Tag v1.4.0,Write the release notes,Smoke test checkout") throw new Error(`ascending: ${await titles()}`);
      await t.tap(db.getByRole("button", { name: /Points, sorted ascending/ }));
      if ((await titles()).join() !== "Smoke test checkout,Write the release notes,Tag v1.4.0") throw new Error(`descending: ${await titles()}`);
      await db.getByLabel("Filter the rows of Release tasks").fill("ada");
      await t.see(db.getByText("2 rows"));
      await db.getByLabel("Filter the rows of Release tasks").fill("");
      await t.tap(db.getByRole("button", { name: "api" }).first());
      await t.see(db.getByText("Area: api"));
      if ((await titles()).length !== 2) throw new Error(`the tag filter kept ${await titles()}`);
      await t.tap(db.getByRole("button", { name: /Area: api/ }));
      await shots(t, "database");
      await t.tap(db.getByRole("tab", { name: "Board" }));
      await t.see(db.getByRole("region", { name: "Doing" }).getByText("Write the release notes"));
      await t.see(db.getByRole("region", { name: "Done" }).getByText("Smoke test checkout"));
      await shots(t, "board");
      await t.tap(db.getByRole("tab", { name: "Table" }));
    });
    await t.step("A row opens as a page with its properties, and the breadcrumbs lead back", async () => {
      await t.tap(main.getByRole("button", { name: "Open Tag v1.4.0" }));
      await t.see(main.getByRole("heading", { name: "Tag v1.4.0", level: 1 }));
      await t.see(main.getByText("Run the tag script from main."));
      const props = main.getByLabel("Properties");
      await t.see(props.getByText("Grace"));
      await t.see(props.getByText("To do"));
      const crumbs = main.getByRole("navigation", { name: "Where this page is in Notion" });
      await t.see(crumbs.getByRole("button", { name: /Launch guide/ }));
      await shots(t, "row");
      await t.tap(crumbs.getByRole("button", { name: /Release tasks/ }));
      await t.see(main.getByRole("heading", { name: "Release tasks", level: 1 }));
      await t.see(main.getByRole("rowheader", { name: /Smoke test checkout/ }));
      await shots(t, "database-page");
    });
    await t.step("A sub-page opens from its link inside the page", async () => {
      await t.tap(t.page.getByRole("region", { name: "Notion", exact: true }).getByRole("button", { name: "Launch guide", exact: true }));
      await t.tap(main.getByRole("button", { name: "Rollback plan" }));
      await t.see(main.getByRole("heading", { name: "Rollback plan", level: 1 }));
      await t.see(main.getByRole("note").getByText("Tell support first."));
    });
    await t.step("A repository doc reads as a page too: toggles and callouts, not raw Markdown", async () => {
      writeFileSync(join(t.repo, "docs", "release.md"), "# Releasing\n\n> [!WARNING]\n> Never release on a Friday.\n\n<details>\n<summary>Why Tuesdays?</summary>\n\nSupport is fully staffed.\n\n</details>\n\n- [x] Tag\n- [ ] Announce\n");
      commit(t, "docs: releasing", "docs");
      await t.until(async () => (await t.rpc("docs.get", { repo: t.repo })).docs.some((d) => d.path === "docs/release.md"), { what: "the new doc to be listed" });
      await t.nav("Rules");
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: "Releasing" }).first());
      await t.see(main.getByRole("heading", { name: "Releasing", level: 1 }));
      await t.see(main.getByRole("note").getByText("Never release on a Friday."));
      if (await main.getByText("Support is fully staffed.").count()) throw new Error("the toggle is open before anyone opened it");
      await t.tap(main.getByRole("button", { name: "Why Tuesdays?" }));
      await t.see(main.getByText("Support is fully staffed."));
      await shots(t, "repo-doc");
      if (notion.writes().length) throw new Error(`reading wrote to Notion: ${JSON.stringify(notion.writes())}`);
    });
  },
  "A Notion database on a repository with few docs": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seedPages(notion);
    await t.step("Pick only the database on the pocket fixture", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.tasks, kind: "database", title: "Release tasks", url: "" }] });
      const v = await synced(t);
      if (v.docs.length !== 3 || v.databases[0]?.rows !== 3) throw new Error(JSON.stringify(v.databases));
      await t.nav("Docs");
    });
    await t.step("The database is at the top of the tree and opens as a table; a row opens as a page", async () => {
      const tree = t.page.getByRole("region", { name: "Notion", exact: true });
      await t.tap(tree.getByRole("button", { name: "Release tasks", exact: true }));
      const main = t.page.getByRole("article");
      await t.see(main.getByRole("heading", { name: "Release tasks", level: 1 }));
      await t.see(main.getByText("3 rows"));
      await shots(t, "pocket-database");
      await t.tap(main.getByRole("button", { name: "Open Smoke test checkout" }));
      await t.see(main.getByRole("heading", { name: "Smoke test checkout", level: 1 }));
      await t.see(main.getByText("Place one order end to end."));
      await t.see(main.getByLabel("Properties").getByText("Done"));
      await shots(t, "pocket-row");
    });
    await t.step("Nothing was written into the repository", async () => {
      leftAlone(t, "Smoke test checkout");
    });
  },
  "Edit a Notion page in place": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seedPages(notion);
    const main = t.page.getByRole("article");
    const editor = main.getByRole("textbox", { name: "Editing Launch guide" });
    const status = main.getByRole("status");
    const blocks = () => notion.children(ids.guide);
    const idOf = (start) => blocks().find((x) => (x[x.type].rich_text ?? []).map((r) => r.plain_text).join("").startsWith(start))?.id;
    /** What was written to Notion since `from`, as `METHOD path`. */
    const sent = (from) => notion.writes().slice(from).map((r) => `${r.method} ${r.path}`);
    const inNotion = () => t.see(status.filter({ hasText: /^Synced to Notion · just now$/ }), 20_000);
    const focused = () => t.until(() => editor.evaluate((el) => document.activeElement === el), { what: "the caret to be in the editor" });
    await t.step("Open the Launch guide; ticking a to-do while reading updates that one block in Notion", async () => {
      await t.open(t.fixture());
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.guide, kind: "page", title: "Launch guide", url: "" }] });
      await synced(t);
      await t.open(t.repo, { name: "docs", path: (await view(t)).docs.find((d) => d.title === "Launch guide").path });
      await t.see(main.getByRole("heading", { name: "Launch guide", level: 1 }));
      const from = notion.writes().length;
      const box = idOf("Read the runbook");
      await t.tap(main.getByRole("checkbox").nth(1));
      await inNotion();
      if (sent(from).join() !== `PATCH blocks/${box}`) throw new Error(`a tick sent ${sent(from).join(", ")}`);
      if (!notion.children(ids.guide).find((x) => x.id === box).to_do.checked) throw new Error("the box isn't ticked in Notion");
    });
    await t.step("Click into the text and type: only the block that changed is sent", async () => {
      const para = idOf("Releases go out on");
      const from = notion.writes().length;
      await t.tap(main.getByText("Fix it on the branch", { exact: false }).or(main.getByText("Slow is smooth, smooth is fast.")).first());
      await t.see(editor);
      await focused();
      await shots(t, "edit-page");
      await caretAtEnd(editor.locator("p", { hasText: "Releases go out on" }));
      await t.page.keyboard.type(" Ask in the channel first.");
      await t.until(() => notion.text(ids.guide).some((l) => l.includes("Ask in the channel first.")), { what: "the edit to reach Notion" });
      await inNotion();
      const writes = sent(from);
      if (!writes.length || writes.some((w) => w !== `PATCH blocks/${para}`)) throw new Error(`typing in one paragraph sent ${writes.join(", ")}`);
      if (!notion.text(ids.guide).some((l) => l.endsWith("release notes. Ask in the channel first."))) throw new Error(notion.text(ids.guide).join("\n"));
      const body = JSON.parse(notion.writes().at(-1).body);
      if (!body.paragraph || body.paragraph.children) throw new Error(JSON.stringify(body).slice(0, 300));
      if (!notion.text(ids.guide).includes("callout: Read this before the first release.")) throw new Error("a block that wasn't touched changed");
    });
    await t.step("A new block is added after its neighbour, and typing in it again updates that block", async () => {
      const para = idOf("Releases go out on");
      const from = notion.writes().length;
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("Hotfixes skip the queue.");
      await t.until(() => notion.text(ids.guide).includes("paragraph: Hotfixes skip the queue."), { what: "the new block to reach Notion" });
      await inNotion();
      const added = notion.writes().slice(from).filter((r) => r.path === `blocks/${ids.guide}/children`);
      if (added.length !== 1 || JSON.parse(added[0].body).after !== para) throw new Error(`the new block was sent as ${sent(from).join(", ")}`);
      const made = idOf("Hotfixes skip the queue.");
      const again = notion.writes().length;
      await t.page.keyboard.type(" Always.");
      await t.until(() => notion.text(ids.guide).includes("paragraph: Hotfixes skip the queue. Always."), { what: "the second edit to reach Notion" });
      if (sent(again).some((w) => w !== `PATCH blocks/${made}`)) throw new Error(`editing the new block again sent ${sent(again).join(", ")}`);
      if (notion.text(ids.guide).filter((l) => l.includes("Hotfixes skip the queue.")).length !== 1) throw new Error("the new block is in Notion twice");
    });
    await t.step("Notion asks to slow down, then can’t be reached: the edit waits and goes when it can", async () => {
      notion.limit(2, 1);
      await t.page.keyboard.type(" Really.");
      await t.until(() => notion.text(ids.guide).some((l) => l.endsWith("Always. Really.")), { what: "the edit to get through a rate limit" });
      await inNotion();
      notion.offline();
      await t.page.keyboard.type(" Offline now.");
      await t.see(status.filter({ hasText: /^Waiting to sync to Notion$/ }), 30_000);
      await shots(t, "edit-waiting");
      if (notion.text(ids.guide).some((l) => l.includes("Offline now."))) throw new Error("the edit reached Notion while it was unreachable");
      notion.offline(false);
      await t.tap(main.getByRole("button", { name: "Try again" }));
      await t.until(() => notion.text(ids.guide).some((l) => l.includes("Offline now.")), { what: "the waiting edit to reach Notion" });
      await inNotion();
      await shots(t, "edit-synced");
    });
    await t.step("An integration that may only read gets a card that says how to fix it", async () => {
      notion.readOnly();
      await caretAtEnd(editor.locator("p", { hasText: "Hotfixes skip the queue." }));
      await t.page.keyboard.type(" No rights.");
      await t.see("Notion lets Threadline docs read, but not edit");
      await shots(t, "edit-read-only");
      notion.readOnly(false);
      await t.tap(main.getByRole("button", { name: "Try again" }).first());
      await t.until(() => notion.text(ids.guide).some((l) => l.includes("No rights.")), { what: "the edit to reach Notion once editing is allowed" });
      await inNotion();
      await t.tap(main.getByRole("button", { name: "Done", exact: true }).first());
      await t.until(async () => (await editor.count()) === 0, { what: "the editor to close" });
    });
    await t.step("A teammate edits the page in Notion meanwhile: both versions wait for a choice", async () => {
      notion.edit(ids.guide, [b.p("Rewritten by a teammate.")]);
      await t.tap(main.getByText("Hotfixes skip the queue.", { exact: false }));
      await t.see(editor);
      await focused();
      await caretAtEnd(editor.locator("p", { hasText: "Hotfixes skip the queue." }));
      await t.page.keyboard.type(" Mine: kept.");
      await t.see("Changed in Notion", 20_000);
      if (!notion.text(ids.guide).includes("paragraph: Rewritten by a teammate.") || notion.text(ids.guide).some((l) => l.includes("Mine: "))) throw new Error("the teammate's version was overwritten");
      await t.tap(main.getByRole("button", { name: "See the difference" }));
      await t.see(t.page.getByLabel("In Notion", { exact: true }).getByText("Rewritten by a teammate."));
      await shots(t, "edit-conflict");
      await t.tap(t.page.getByRole("button", { name: "Keep mine" }));
      await t.until(() => notion.text(ids.guide).some((l) => l.includes("Mine: ")), { what: "my version to go to Notion", timeout: 20_000 });
      if (notion.text(ids.guide).includes("paragraph: Rewritten by a teammate.")) throw new Error("Keep mine left the teammate's text");
      if (!notion.pages.has(ids.rollback)) throw new Error("the sub-page was removed");
    });
  },
  "Edit a Notion row on a repository with few docs": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seedPages(notion);
    const main = t.page.getByRole("article");
    await t.step("Pick the database on the pocket fixture, open a row and type", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await t.rpc("notion.sources", { repo: t.repo, sources: [{ id: ids.tasks, kind: "database", title: "Release tasks", url: "" }] });
      await synced(t);
      await t.open(t.repo, { name: "docs", path: (await view(t)).docs.find((d) => d.title === "Tag v1.4.0").path });
      await t.tap(main.getByText("Run the tag script from main."));
      const editor = main.getByRole("textbox", { name: "Editing Tag v1.4.0" });
      await t.until(() => editor.evaluate((el) => document.activeElement === el), { what: "the caret to be in the editor" });
      await caretAtEnd(editor.locator("p", { hasText: "Run the tag script from main." }));
      await t.page.keyboard.type(" Then tell the team.");
      await t.until(() => notion.text(ids.rows.tag).some((l) => l.includes("Then tell the team.")), { what: "the edit to reach Notion" });
      await t.see(main.getByRole("status").filter({ hasText: /^Synced to Notion · just now$/ }), 20_000);
      const writes = notion.writes().map((r) => `${r.method} ${r.path}`);
      if (writes.length < 1 || writes.some((w) => !/^PATCH blocks\/[^/]+$/.test(w))) throw new Error(writes.join(", "));
    });
    await t.step("Nothing was written into the repository", async () => {
      leftAlone(t, "Tag v1.4.0");
    });
  },
  "Docs and Notion in one place": async (t) => {
    const notion = await serverFor(t.name);
    const ids = seedPages(notion);
    const main = t.page.getByRole("article");
    const strip = t.page.getByRole("toolbar", { name: "Docs health" });
    const more = t.page.locator("main").getByRole("button", { name: "More", exact: true });
    await t.step("Before Notion is connected, the Docs ⋯ menu has one quiet link to it and Settings shows no workspace", async () => {
      await t.open(t.fixture());
      await t.nav("Docs");
      await t.more("Connect Notion");
      const pane = t.page.getByRole("region", { name: "Notion", exact: true });
      await t.see(pane.getByRole("heading", { name: "Notion", exact: true }));
      await t.see(row(t).getByText("Not connected"));
      if (await row(t).locator("span[aria-hidden='true']").count()) throw new Error("a workspace tile shows before a workspace is connected");
      await shots(t, "settings-off");
    });
    await t.step("Connected: the avatar is the workspace’s first letter, and the pages are picked in Settings", async () => {
      await connect(t);
      await t.page.reload();
      await openPane(t);
      await t.until(async () => (await row(t).locator("span[aria-hidden='true']").first().textContent())?.trim() === "A", { what: "the avatar to be the workspace's first letter" });
      await pick(t, ["Launch guide"]);
      await t.until(async () => {
        const v = await view(t);
        return !v.syncing && v.docs.length === 5;
      }, { what: "the five pages to be read" });
      await t.see("Page and its sub-pages · 5 pages read");
      await shots(t, "settings-notion");
    });
    await t.step("Docs counts the Notion pages and keeps one line about Notion in ⋯, with Sync now; the form isn’t in Docs any more", async () => {
      await t.nav("Docs");
      await t.see(strip.getByText("Notion 5"));
      await t.tap(more);
      await t.see(t.page.getByRole("menuitem", { name: /^Notion · 5 pages · Synced / }));
      await t.page.keyboard.press("Escape");
      if (await t.page.getByRole("button", { name: "Add pages" }).count()) throw new Error("the Notion form is still in Docs");
      notion.edit(ids.rollback, [b.p("Revert the tag, then tell support.")]);
      const before = (await view(t)).synced_ms;
      await t.more("Sync now");
      await t.until(async () => {
        const v = await view(t);
        return !v.syncing && v.synced_ms !== before;
      }, { what: "the sync to end" });
      await t.tap(t.page.getByRole("region", { name: "Notion", exact: true }).getByRole("button", { name: "Rollback plan", exact: true }));
      await t.see(main.getByText("Revert the tag, then tell support."));
      await shots(t, "docs-line");
    });
    await t.step("New page → Notion, under the Launch guide: it is made there and opens ready to type", async () => {
      await t.tap(t.page.getByRole("button", { name: "New page" }));
      const dialog = t.page.getByRole("dialog", { name: "New page" });
      await dialog.getByLabel("Title").fill("Release retro");
      await t.tap(dialog.getByRole("radio", { name: "Notion" }));
      await dialog.getByLabel("Under").selectOption({ label: "Launch guide · page" });
      await shots(t, "new-page");
      await t.tap(dialog.getByRole("button", { name: "Create" }));
      const editor = main.getByRole("textbox", { name: "Editing Release retro" });
      await t.see(editor);
      const made = notion.find("Release retro");
      if (!made || made.parent.page_id !== ids.guide) throw new Error(`the page wasn't made under the guide: ${JSON.stringify(made?.parent)}`);
      await t.until(() => editor.evaluate((el) => document.activeElement === el), { what: "the caret to be in the new page" });
      await t.page.keyboard.type("What went well.");
      await t.until(() => notion.text(made.id).includes("paragraph: What went well."), { what: "the first line to reach Notion" });
      await t.see(t.page.getByRole("region", { name: "Notion", exact: true }).getByRole("button", { name: "Release retro", exact: true }));
    });
    await t.step("New page → Repository: a Markdown file, opened in the editor", async () => {
      await t.tap(t.page.getByRole("button", { name: "New page" }));
      const dialog = t.page.getByRole("dialog", { name: "New page" });
      await dialog.getByLabel("Title").fill("On-call notes");
      if ((await dialog.getByLabel("File").inputValue()) !== "docs/on-call-notes.md") throw new Error(await dialog.getByLabel("File").inputValue());
      await t.tap(dialog.getByRole("button", { name: "Create" }));
      await t.see(main.getByRole("textbox", { name: "Editing On-call notes" }));
      if (readFileSync(join(t.repo, "docs", "on-call-notes.md"), "utf8") !== "# On-call notes\n\n") throw new Error("the new file isn't a title and nothing else");
      await t.tap(main.getByRole("button", { name: "Done", exact: true }));
    });
    await t.step("Move a repository doc to Notion: the page is made, the file leaves the working tree", async () => {
      await t.tap(t.page.getByRole("button", { name: "Checkout", exact: true }));
      await t.tap(main.getByRole("button", { name: "Move to Notion" }));
      const dialog = t.page.getByRole("dialog", { name: /Move “Checkout” to Notion/ });
      await dialog.getByLabel("Under").selectOption({ label: "Launch guide · page" });
      await t.tap(dialog.getByRole("button", { name: "Move to Notion" }));
      await t.see(main.getByRole("navigation", { name: "Where this page is in Notion" }).getByRole("button", { name: /Launch guide/ }));
      const moved = notion.find("Checkout");
      if (!moved || !notion.text(moved.id).some((l) => l.includes("Each line is price times quantity."))) throw new Error("the doc's text isn't in Notion");
      if (existsSync(join(t.repo, "docs", "checkout.md"))) throw new Error("the file is still in the working tree");
      if (!execFileSync("git", ["status", "--porcelain"], { cwd: t.repo, encoding: "utf8" }).includes(" D docs/checkout.md")) throw new Error("git doesn't see the file as removed");
    });
    await t.step("Copy a Notion page into the repository: a Markdown file of its text, the page untouched", async () => {
      await t.tap(t.page.getByRole("region", { name: "Notion", exact: true }).getByRole("button", { name: "Rollback plan", exact: true }));
      const writes = notion.writes().length;
      await t.tap(main.getByRole("button", { name: "Copy into repo" }));
      const dialog = t.page.getByRole("dialog", { name: /Copy “Rollback plan” into the repository/ });
      await t.tap(dialog.getByRole("button", { name: "Copy into the repository" }));
      await t.until(() => existsSync(join(t.repo, "docs", "rollback-plan.md")), { what: "the copy to be written" });
      const copy = readFileSync(join(t.repo, "docs", "rollback-plan.md"), "utf8");
      if (!copy.startsWith("# Rollback plan\n\nRevert the tag, then tell support.") || copy.includes("notion_id")) throw new Error(copy);
      if (notion.writes().length !== writes) throw new Error("copying wrote to Notion");
      await t.see(main.getByText("docs/rollback-plan.md"));
    });
  },
  "New page on a repository with few docs": async (t) => {
    const main = t.page.getByRole("article");
    await t.step("On the pocket fixture, New page offers the repository; Notion asks to be connected first", async () => {
      await t.open(t.fixture("pocket"), { name: "docs" });
      await t.tap(t.page.getByRole("button", { name: "New page" }));
      const dialog = t.page.getByRole("dialog", { name: "New page" });
      await t.tap(dialog.getByRole("radio", { name: "Notion" }));
      await t.see(dialog.getByText("Connect Notion and pick at least one page or database first, so there is somewhere to put it."));
      if (!(await dialog.getByRole("button", { name: "Create" }).isDisabled())) throw new Error("Create is offered with nowhere to put the page");
      await shots(t, "pocket-new-page");
      await t.tap(dialog.getByRole("radio", { name: "Repository" }));
      await dialog.getByLabel("Title").fill("Release steps");
      await t.tap(dialog.getByRole("button", { name: "Create" }));
      const editor = main.getByRole("textbox", { name: "Editing Release steps" });
      await t.see(editor);
      await t.until(() => existsSync(join(t.repo, "release-steps.md")) || existsSync(join(t.repo, "docs", "release-steps.md")), { what: "the new file" });
    });
  },
};
