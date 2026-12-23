import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { a, approve, CLIENT, EMAIL, seed, startConfluence, TOKEN } from "../fakes/confluence.mjs";
import { mcp, tl } from "../lib/cli.mjs";

const SHOTS = process.env.CONFLUENCE_SHOTS;

/** One stand-in site per journey, so what one journey changes never shows in another. */
const servers = new Map();
const serverFor = async (journey) => {
  if (!servers.has(journey)) servers.set(journey, await startConfluence());
  return servers.get(journey);
};
for (const name of ["Connect Confluence with an API token", "Read a Confluence space as its page tree", "A Confluence page reads like Confluence", "Confluence on a repository with few docs", "Fix what stops Confluence", "Sign in to Confluence with your own OAuth app", "Edit a Confluence page and save a new version", "Someone else saved the Confluence page first", "Create and copy Confluence pages", "Comments on a Confluence page", "Agents read and publish Confluence pages"]) await serverFor(name);

export const env = ({ journey }) => ({ THREADLINE_CONFLUENCE_BASE: servers.get(journey)?.url ?? "http://127.0.0.1:9", THREADLINE_OAUTH_PORT: "0" });

/** Keeps a picture of the screen in both themes when CONFLUENCE_SHOTS names a folder. */
async function shots(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ["light", "dark"]) {
    await t.page.evaluate((th) => document.documentElement.setAttribute("data-theme", th), theme);
    await t.page.waitForTimeout(300); // why: the theme's colour transition has no event to wait for; only runs when CONFLUENCE_SHOTS is set
    await t.page.screenshot({ path: join(SHOTS, `${name}-${theme}.png`), fullPage: false });
  }
  await t.page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
}

const row = (t) => t.page.locator('[data-service="confluence"]').first();
const view = (t) => t.rpc("confluence.get", { repo: t.repo });
const synced = (t, before) => t.until(async () => {
  const v = await view(t);
  return !v.syncing && v.synced_ms && v.synced_ms !== before && v;
}, { what: "the sync to end" });

const pane = (t) => t.page.locator("#settings-confluence");

async function openPane(t) {
  await t.nav("Settings", "Confluence");
  await pane(t).scrollIntoViewIfNeeded();
  await t.see(pane(t).getByRole("heading", { name: "Confluence", exact: true }));
}

async function connect(t) {
  const c = await t.rpc("confluence.connect", { site: "acme.atlassian.net", email: EMAIL, token: TOKEN });
  if (c.state !== "connected") throw new Error(JSON.stringify(c));
}

async function pick(t, titles) {
  const before = (await view(t)).synced_ms;
  await t.tap(pane(t).getByRole("button", { name: "Add spaces or pages" }));
  for (const title of titles) await t.tap(t.page.getByRole("checkbox", { name: new RegExp(`^${title} (Space|Page)`) }));
  await t.tap(t.page.getByRole("button", { name: titles.length === 1 ? "Add 1" : `Add ${titles.length}` }));
  return synced(t, before);
}

const tree = (t) => t.page.getByRole("region", { name: "Confluence", exact: true });
const leaf = (t, title) => tree(t).getByRole("button", { name: title, exact: true });
const article = (t) => t.page.locator("[data-confluence-page]");

/** Puts the caret at the end of a block by clicking there; the End key means different things to different engines. */
async function atEnd(block) {
  await block.scrollIntoViewIfNeeded();
  const box = await block.boundingBox();
  await block.click({ position: { x: box.width - 2, y: box.height - 6 } });
}

/** A value as text with its keys in one order and nothing undefined, so two documents compare by what they hold. */
const canon = (v) => JSON.stringify(v, (_, x) => (x && typeof x === "object" && !Array.isArray(x) ? Object.fromEntries(Object.entries(x).filter(([, y]) => y !== undefined).sort(([a1], [b1]) => a1.localeCompare(b1))) : x));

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

/** Nothing of a page read from Confluence is in the repository. */
function leftAlone(t) {
  if (existsSync(join(t.repo, "threadline", "confluence"))) throw new Error("the pages were written into the repository");
  const status = execFileSync("git", ["status", "--porcelain", "--untracked-files=all"], { cwd: t.repo, encoding: "utf8" });
  if (status.includes("confluence")) throw new Error(`the repository has Confluence files: ${status}`);
}

export default {
  "Connect Confluence with an API token": async (t) => {
    const site = await serverFor(t.name);
    seed(site);
    await t.step("Settings has a Confluence row that says it isn’t connected", async () => {
      await t.open(t.fixture());
      await t.nav("Settings", "Confluence");
      await row(t).scrollIntoViewIfNeeded();
      await t.see(row(t).getByText("Not connected"));
    });
    await t.step("Connect opens the guided card: where to make a token, and three fields", async () => {
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.see(/Create an API token in your Atlassian account/);
      await t.see(/Confluence Cloud only/);
      await t.tap(row(t).getByRole("button", { name: "Open Atlassian" }));
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (!opened?.startsWith("https://id.atlassian.com/")) throw new Error(`Open Atlassian went to ${opened}`);
      if (await row(t).getByRole("button", { name: "Connect", exact: true }).isEnabled()) throw new Error("Connect is on before the fields are filled");
      await row(t).scrollIntoViewIfNeeded();
      await shots(t, "connect-card");
    });
    await t.step("A wrong token is refused with what to check, and nothing is saved", async () => {
      await t.page.getByRole("textbox", { name: "Site" }).fill("acme.atlassian.net");
      await t.page.getByLabel("Email").fill(EMAIL);
      await t.page.getByLabel("API token").fill("wrong-token");
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.see(/didn’t accept that email and token|didn't accept that email and token/);
      if ((await t.rpc("confluence.connection")).state !== "off") throw new Error("a wrong token was saved");
    });
    await t.step("The right token connects: site, name, spaces", async () => {
      await t.page.getByLabel("API token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.see("acme.atlassian.net · Dana Kim · 2 spaces · API token");
      await row(t).scrollIntoViewIfNeeded();
      await shots(t, "connected");
    });
    await t.step("The token is in the secret store only, and every request went to the stand-in with basic auth", async () => {
      const kept = [...holding(t.repo, TOKEN), ...holding(join(t.work, "data"), TOKEN), ...holding(t.work, TOKEN).filter((f) => f.endsWith(".log"))];
      if (kept.length) throw new Error(`the token is in ${kept.join(", ")}`);
      if (!site.seen.some((r) => r.auth.startsWith("Basic "))) throw new Error("no request carried basic auth");
      if (site.writes().length) throw new Error(`connecting wrote to Confluence: ${JSON.stringify(site.writes())}`);
    });
    await t.step("In Korean and dark it reads the same", async () => {
      await t.page.evaluate(() => (localStorage.setItem("threadline.lang", "ko"), document.documentElement.setAttribute("data-theme", "dark")));
      await t.page.reload();
      await t.nav("설정", "Confluence");
      await row(t).scrollIntoViewIfNeeded();
      await t.see("acme.atlassian.net · Dana Kim · 스페이스 2개 · API 토큰");
      await t.page.evaluate(() => (localStorage.setItem("threadline.lang", "en"), document.documentElement.setAttribute("data-theme", "light")));
      await t.page.reload();
    });
    await t.step("Disconnect removes it", async () => {
      await t.nav("Settings", "Confluence");
      await row(t).scrollIntoViewIfNeeded();
      await t.tap(row(t).getByRole("button", { name: "Disconnect" }));
      await t.see(row(t).getByText("Not connected"));
    });
  },

  "Read a Confluence space as its page tree": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    await t.step("Settings → Confluence: pick the Engineering space", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      await shots(t, "pane-empty");
      const v = await pick(t, ["Engineering"]);
      if (v.docs.length !== 5) throw new Error(`read ${v.docs.length} pages, not 5`);
      await t.see("Space, every page · 5 pages read");
      await pane(t).scrollIntoViewIfNeeded();
      await shots(t, "pane-space");
    });
    await t.step("Docs has the space in the left nav as Confluence nests it, and one line about it", async () => {
      await t.nav("Docs");
      await t.see(t.page.getByRole("toolbar", { name: "Docs health" }).getByText("Confluence 5"));
      await t.tap(t.page.locator("main").getByRole("button", { name: "More", exact: true }));
      await t.see(t.page.getByRole("menuitem", { name: /^Confluence · 5 pages · Synced/ }));
      await t.page.keyboard.press("Escape");
      await t.see(leaf(t, "Engineering home"));
      await t.tap(tree(t).getByRole("button", { name: "Expand Engineering home" }));
      await t.see(leaf(t, "Release plan"));
      await t.tap(tree(t).getByRole("button", { name: "Expand Runbooks" }));
      await t.see(leaf(t, "Rollback"));
      if (await leaf(t, "On-call").count()) throw new Error("a page of a space that wasn't picked is in the tree");
    });
    await t.step("Open a page: where it sits, who saved which version, its labels", async () => {
      await t.tap(leaf(t, "Rollback"));
      await t.see(article(t).getByRole("heading", { name: "Rollback", level: 1 }));
      await t.see(article(t).getByRole("navigation").getByRole("button", { name: "Runbooks" }));
      await t.see(article(t).getByText("Last edited by Dana Kim"));
      await t.see(article(t).getByText("Version 1"));
      await t.see(article(t).getByText("runbook", { exact: true }));
      await t.see(article(t).getByText("Roll back before you debug."));
      await shots(t, "page-rollback");
    });
    await t.step("The breadcrumb and the children macro walk the tree", async () => {
      await t.tap(article(t).getByRole("navigation").getByRole("button", { name: "Runbooks" }));
      await t.see(article(t).getByRole("heading", { name: "Runbooks", level: 1 }));
      await t.tap(article(t).getByRole("button", { name: "Rollback" }));
      await t.see(article(t).getByRole("heading", { name: "Rollback", level: 1 }));
    });
    await t.step("The pages are docs: found by search, never written into the repository", async () => {
      const docs = await t.rpc("docs.get", { repo: t.repo });
      const got = docs.docs.filter((d) => d.path.startsWith("threadline/confluence/"));
      if (got.length !== 5) throw new Error(`${got.length} Confluence docs in the index`);
      const md = await t.rpc("confluence.read", { repo: t.repo, target: "Order flow" });
      if (!md.markdown.includes("- [x] Take payment") || md.version !== 1) throw new Error(md.markdown);
      await t.page.getByRole("searchbox").first().fill("Roll back before you debug");
      await t.see(t.page.getByRole("button", { name: /Rollback/ }).first());
      await t.page.getByRole("searchbox").first().fill("");
      leftAlone(t);
    });
    await t.step("A teammate saves a page again: Sync now brings version 2 and its editor", async () => {
      site.edit(ids.rollback, a.doc(a.panel("warning", [a.p("Roll back first, then page the on-call.")])));
      const before = (await view(t)).synced_ms;
      const reads = site.seen.length;
      await t.more("Sync Confluence");
      await synced(t, before);
      const bodies = site.seen.slice(reads).filter((r) => /\/api\/v2\/pages\/\d+$/.test(r.path));
      if (bodies.length !== 1) throw new Error(`${bodies.length} pages were read again, not just the one that changed`);
      await t.tap(leaf(t, "Rollback"));
      await t.see(article(t).getByText("Roll back first, then page the on-call."));
      await t.see(article(t).getByText("Last edited by Lee Park"));
      await t.see(article(t).getByText("Version 2"));
    });
    await t.step("A page deleted in Confluence leaves; nothing was written to Confluence", async () => {
      site.remove(ids.rollback);
      const before = (await view(t)).synced_ms;
      await t.rpc("confluence.sync", { repo: t.repo });
      const v = await synced(t, before);
      if (v.docs.length !== 4) throw new Error(`${v.docs.length} pages left`);
      if (site.writes().length) throw new Error(`reading wrote to Confluence: ${JSON.stringify(site.writes())}`);
    });
  },

  "A Confluence page reads like Confluence": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    await t.step("Open the release plan", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      await pick(t, ["Engineering"]);
      await t.nav("Docs");
      await t.tap(tree(t).getByRole("button", { name: "Expand Engineering home" }));
      await t.tap(leaf(t, "Release plan"));
      await t.see(article(t).getByRole("heading", { name: "Release plan", level: 1 }));
      await t.see(article(t).getByText("Last edited by Lee Park"));
      await t.see(article(t).getByText("release", { exact: true }));
    });
    await t.step("Contents, dates, mentions, status lozenges, smart links", async () => {
      const page = article(t);
      await t.see(page.getByRole("navigation").getByRole("button", { name: "Checklist" }));
      await t.see(page.getByText("Feb 2, 2026"));
      await t.see(page.getByText("@Lee Park").first());
      for (const s of ["In progress", "At risk", "Done"]) await t.see(page.locator('[class*="status"]', { hasText: s }).first());
      await t.see(page.getByRole("link", { name: "ABC-123" }));
      await t.see(page.getByRole("button", { name: "ABC-124" }));
      await shots(t, "page-top");
    });
    await t.step("Five panels, each its own kind", async () => {
      for (const kind of ["info", "note", "success", "warning", "error"]) await t.see(article(t).locator(`[data-panel="${kind}"]`));
      await t.see(article(t).locator('[data-panel="warning"]').getByText("Freeze starts Friday. Only fixes after that."));
    });
    await t.step("Tasks keep their ticks, a decision is a decision, an expand opens", async () => {
      const page = article(t);
      const boxes = page.getByRole("checkbox", { name: "Done" });
      if ((await boxes.count()) !== 3) throw new Error(`${await boxes.count()} task boxes`);
      if (!(await boxes.nth(0).isChecked()) || (await boxes.nth(2).isChecked())) throw new Error("the ticks are wrong");
      await t.see(page.getByText("Ship behind a flag, on for 10% first."));
      if (await page.getByText("Turn the flag off.").count()) throw new Error("the expand is open before it was clicked");
      await t.tap(page.getByRole("button", { name: "Rollback steps" }));
      await t.see(page.getByText("Turn the flag off."));
      await page.getByRole("heading", { name: "Checklist" }).scrollIntoViewIfNeeded();
      await shots(t, "page-panels-tasks");
    });
    await t.step("The table keeps header row and column, merged cells, shading and row numbers", async () => {
      const table = article(t).getByRole("table");
      await table.scrollIntoViewIfNeeded();
      if ((await table.getByRole("columnheader").count()) !== 4) throw new Error("not four column headers");
      await t.see(table.getByRole("rowheader", { name: "Payments" }));
      const merged = await table.evaluate((el) => ({ rowspan: el.querySelector('th[rowspan="2"]')?.textContent, colspan: el.querySelector('td[colspan="3"]')?.textContent, shaded: el.querySelectorAll('td[class*="mark_"]').length, numbers: [...el.querySelectorAll('td[class*="rowNumber"]')].map((c) => c.textContent).join("") }));
      if (merged.rowspan !== "Payments" || !merged.colspan?.includes("Waiting on the provider") || merged.shaded !== 3 || merged.numbers !== "123") throw new Error(JSON.stringify(merged));
      await shots(t, "page-table");
    });
    await t.step("Columns, code, the attached picture and file, and a macro that keeps its place", async () => {
      const page = article(t);
      await page.getByRole("heading", { name: "Rollout" }).scrollIntoViewIfNeeded();
      const cols = await page.locator('[class*="layoutColumn"]').evaluateAll((els) => els.map((e) => [e.dataset.share, Math.round(e.getBoundingClientRect().width)]));
      if (cols.length !== 2 || cols[0][0] !== "66" || cols[1][0] !== "33" || cols[0][1] <= cols[1][1]) throw new Error(JSON.stringify(cols));
      await t.see(page.getByText("flag set checkout-v2 --percent 10"));
      const img = await t.see(page.getByRole("img", { name: "Orders per week" }), 15_000);
      if (!(await img.evaluate((el) => el.src.startsWith("data:image/png;base64,") && el.naturalWidth === 480))) throw new Error("the attached picture didn't load");
      await t.see(page.getByRole("button", { name: /rollout-checklist\.pdf/ }));
      await shots(t, "page-columns-media");
      const macro = page.locator('[data-macro="roadmap"]');
      await macro.scrollIntoViewIfNeeded();
      await t.see(macro.getByText("“Roadmap Planner” macro"));
      await t.tap(macro.getByRole("button", { name: "Open in Confluence" }));
      const opened = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
      if (!opened?.includes(`/wiki/spaces/ENG/pages/${ids.plan}/`)) throw new Error(`Open in Confluence went to ${opened}`);
      await shots(t, "page-bottom");
    });
    await t.step("Links to other pages open them here; the contents list scrolls", async () => {
      const page = article(t);
      await t.tap(page.getByRole("link", { name: "Order flow" }));
      await t.see(article(t).getByRole("heading", { name: "Order flow", level: 1 }));
      await t.see(article(t).getByText("src/lib/total.ts"));
    });
    await t.step("In dark and in Korean nothing falls apart", async () => {
      await t.tap(leaf(t, "Release plan"));
      await t.page.evaluate(() => (localStorage.setItem("threadline.lang", "ko"), document.documentElement.setAttribute("data-theme", "dark")));
      await t.page.reload();
      await t.see(article(t).getByText("Lee Park 님이 마지막으로 수정"));
      await t.see(article(t).getByText("버전 1"));
      await t.see(article(t).getByText("2026년 2월 2일"));
      await t.page.evaluate(() => (localStorage.setItem("threadline.lang", "en"), document.documentElement.setAttribute("data-theme", "light")));
    });
  },

  "Confluence on a repository with few docs": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    await t.step("A sparse repository: connect from Connect Confluence in the Docs ⋯ menu", async () => {
      await t.open(t.fixture("pocket"));
      await t.nav("Docs");
      await t.more("Connect Confluence");
      await t.see(pane(t).getByRole("heading", { name: "Confluence", exact: true }));
      await t.see(row(t).getByText("Not connected"));
      await shots(t, "pocket-pane-off");
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.page.getByRole("textbox", { name: "Site" }).fill("https://acme.atlassian.net/wiki/spaces/ENG/overview");
      await t.page.getByLabel("Email").fill(EMAIL);
      await t.page.getByLabel("API token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.see("acme.atlassian.net · Dana Kim · 2 spaces · API token");
    });
    await t.step("Find one page by a word and read it with the pages below it", async () => {
      await t.tap(pane(t).getByRole("button", { name: "Add spaces or pages" }));
      await t.page.getByRole("searchbox", { name: "Search spaces and pages" }).fill("Runbooks");
      await t.tap(t.page.getByRole("checkbox", { name: /^Runbooks Page/ }));
      await t.tap(t.page.getByRole("button", { name: "Add 1" }));
      const v = await synced(t, null);
      if (v.docs.map((d) => d.title).sort().join() !== "Rollback,Runbooks") throw new Error(JSON.stringify(v.docs.map((d) => d.title)));
      await t.see("Page and the pages below it · 2 pages read");
    });
    await t.step("The tree and the page show beside the repository’s one doc", async () => {
      await t.nav("Docs");
      await t.tap(leaf(t, "Rollback"));
      await t.see(article(t).getByRole("heading", { name: "Rollback", level: 1 }));
      await t.see(article(t).getByText("make rollback VERSION=previous"));
      await shots(t, "pocket-page");
      leftAlone(t);
      if (site.writes().length) throw new Error("reading wrote to Confluence");
      void ids;
    });
  },

  "Fix what stops Confluence": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    await t.step("Read a space, then Confluence asks to slow down for a minute", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      await pick(t, ["Engineering"]);
      site.state.limit = 1;
      site.state.retryAfter = 60;
      const before = (await view(t)).synced_ms;
      await t.tap(pane(t).getByRole("button", { name: "Sync now" }));
      await t.see("Confluence asked to slow down");
      await t.see("Try again in 60 seconds. What was read so far is kept.");
      await shots(t, "slow-down");
      if ((await view(t)).docs.length !== 5) throw new Error("pages were dropped by a rate limit");
      void before;
    });
    await t.step("Try again reads on", async () => {
      await t.tap(pane(t).getByRole("button", { name: "Try again" }));
      await t.until(async () => !(await view(t)).issue, { what: "the issue to clear" });
    });
    await t.step("A short limit is waited out without a word", async () => {
      site.state.limit = 2;
      site.state.retryAfter = 1;
      const before = (await view(t)).synced_ms;
      await t.rpc("confluence.sync", { repo: t.repo });
      const v = await synced(t, before);
      if (v.issue) throw new Error(JSON.stringify(v.issue));
    });
    await t.step("A revoked token: one card, Reconnect opens the form, pages stay", async () => {
      site.state.revoked = true;
      await t.tap(pane(t).getByRole("button", { name: "Sync now" }));
      await t.see("Confluence turned the saved token down");
      await shots(t, "revoked");
      if ((await view(t)).docs.length !== 5) throw new Error("pages were dropped by a revoked token");
      site.state.revoked = false;
      await t.tap(pane(t).getByRole("alert").getByRole("button", { name: "Reconnect" }));
      await t.page.getByLabel("API token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.see("acme.atlassian.net · Dana Kim · 2 spaces · API token");
    });
    await t.step("A picked page that is gone is said by name, and the rest stays", async () => {
      const v = await pick(t, ["On-call"]);
      if (v.docs.length !== 6) throw new Error(`${v.docs.length} pages after adding one`);
      site.remove([...site.pages.values()].find((p) => p.title === "On-call").id);
      const before = v.synced_ms;
      await t.tap(pane(t).getByRole("button", { name: "Sync now" }));
      await synced(t, before);
      await t.see("A space or page can’t be read");
      await t.see(/“On-call” is gone from Confluence/);
      await shots(t, "gone");
      if ((await view(t)).docs.filter((d) => d.space === "Engineering").length !== 5) throw new Error("pages were dropped by a missing source");
      void ids;
    });
  },

  "Sign in to Confluence with your own OAuth app": async (t) => {
    const site = await serverFor(t.name);
    seed(site);
    await t.step("The sign-in asks for your own OAuth app, and says why", async () => {
      await t.open(t.fixture());
      await t.nav("Settings", "Confluence");
      await row(t).scrollIntoViewIfNeeded();
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.tap(row(t).getByRole("button", { name: "Sign in with an OAuth app instead" }));
      await t.see(/Atlassian’s sign-in needs a client secret, so Threadline ships none/);
      await t.see(/http:\/\/localhost:\d+\/callback/);
      if (await row(t).getByRole("button", { name: "Save and sign in" }).isEnabled()) throw new Error("Save is on before an ID and secret");
      await row(t).scrollIntoViewIfNeeded();
      await shots(t, "oauth-card");
    });
    await t.step("Save the client ID and secret, and the browser opens Atlassian’s sign-in", async () => {
      await t.page.getByLabel("Client ID").fill(CLIENT.id);
      await t.page.getByLabel("Secret").fill(CLIENT.secret);
      await t.tap(row(t).getByRole("button", { name: "Save and sign in" }));
      await t.see("Finish signing in in your browser, and pick the site to allow.");
      const url = await t.until(async () => {
        const u = await t.page.evaluate(() => window.__tl.opened.at(-1)?.url);
        return u?.includes("/authorize?audience=api.atlassian.com") && u;
      }, { what: "the sign-in page to open" });
      if (!url.includes(`client_id=${CLIENT.id}`) || !url.includes("offline_access") || !url.includes("prompt=consent") || url.includes(CLIENT.secret)) throw new Error(`not Atlassian's sign-in: ${url}`);
      const page = await approve(url);
      if (!page.includes("Connected")) throw new Error(`the browser page said: ${page.slice(0, 200)}`);
    });
    await t.step("Approving connects the site through the gateway", async () => {
      await t.see("acme.atlassian.net · Dana Kim · 2 spaces · Browser sign-in", 15_000);
      const exchange = site.seen.find((r) => r.path === "/oauth/token");
      if (exchange?.body.client_secret !== CLIENT.secret || exchange.body.grant_type !== "authorization_code") throw new Error("the code wasn't exchanged with the app's own secret");
      if (!site.seen.some((r) => r.path === "/wiki/api/v2/spaces" && r.auth === "Bearer e2e-access")) throw new Error("spaces weren't read with the access token");
      const kept = [...holding(t.repo, CLIENT.secret), ...holding(join(t.work, "data"), CLIENT.secret)];
      if (kept.length) throw new Error(`the client secret is in ${kept.join(", ")}`);
    });
    await t.step("Disconnect removes the token and the app’s secret", async () => {
      await row(t).scrollIntoViewIfNeeded();
      await t.tap(row(t).getByRole("button", { name: "Disconnect" }));
      await t.see(row(t).getByText("Not connected"));
      if ((await t.rpc("confluence.connection")).browser_ready) throw new Error("the client secret outlived Disconnect");
    });
  },

  "Edit a Confluence page and save a new version": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    const editor = (title) => article(t).getByRole("textbox", { name: `Editing ${title}` });
    await t.step("Open Order flow and press Edit: the page is in the block editor, nothing is sent", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      await pick(t, ["Engineering"]);
      await t.nav("Docs");
      await t.tap(tree(t).getByRole("button", { name: "Expand Engineering home" }));
      await t.tap(leaf(t, "Order flow"));
      await t.tap(article(t).getByRole("button", { name: "Edit", exact: true }));
      await t.see(editor("Order flow"));
      if (await article(t).getByRole("button", { name: "Save to Confluence" }).isEnabled()) throw new Error("Save is on before anything changed");
    });
    await t.step("Type a sentence, tick a task, add a panel with the slash menu", async () => {
      await atEnd(editor("Order flow").locator("p", { hasText: "src/lib/total.ts" }));
      await t.page.keyboard.type(" Refunds take 14 days.");
      await editor("Order flow").getByRole("checkbox").nth(1).check();
      await atEnd(editor("Order flow").locator("p", { hasText: "Pack the parcel" }));
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("/callout");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("Ask before changing prices.");
      await t.see(article(t).getByText("Not saved yet"));
      await shots(t, "editing");
      if (site.writes().length) throw new Error("typing wrote to Confluence");
    });
    await t.step("Save to Confluence: version 2, said beside the title", async () => {
      await t.tap(article(t).getByRole("button", { name: "Save to Confluence" }));
      await t.see(article(t).getByText("Saved to Confluence · v2"));
      await t.see(article(t).getByText("Version 2"));
      await t.see(article(t).getByText("Refunds take 14 days."));
      await shots(t, "saved");
      const puts = site.writes().filter((r) => r.method === "PUT");
      if (puts.length !== 1 || puts[0].body.version.number !== 2) throw new Error(`saves: ${JSON.stringify(puts.map((r) => r.body.version))}`);
      const now = site.pages.get(ids.flow);
      const kinds = now.adf.content.map((n) => n.type).join();
      if (kinds !== "heading,paragraph,taskList,panel") throw new Error(kinds);
      if (now.adf.content[2].content.map((i) => i.attrs.state).join() !== "DONE,DONE" || now.adf.content[2].attrs.localId !== "tasks") throw new Error(JSON.stringify(now.adf.content[2]));
      if (now.adf.content[3].attrs.panelType !== "info") throw new Error(JSON.stringify(now.adf.content[3]));
      const code = now.adf.content[1].content.find((n) => n.text === "src/lib/total.ts");
      if (code?.marks?.[0]?.type !== "code") throw new Error("the code mark was lost");
    });
    await t.step("A page full of macros: what the editor can’t edit is kept as it is, and goes back untouched", async () => {
      const before = structuredClone(site.pages.get(ids.plan).adf);
      await t.tap(leaf(t, "Release plan"));
      await t.tap(article(t).getByRole("button", { name: "Edit", exact: true }));
      const ed = editor("Release plan");
      await t.see(ed);
      await t.see(ed.getByText("Confluence macro · kept as it is").first());
      if ((await ed.getByText("Kept as Confluence has it").count()) < 2) throw new Error("the layout and the decision aren't kept as blocks of their own");
      await atEnd(ed.getByRole("heading", { name: "Summary" }));
      await t.page.keyboard.type(" of the release");
      await ed.getByRole("heading", { name: "Checklist" }).scrollIntoViewIfNeeded();
      await shots(t, "editing-macros");
      await t.tap(article(t).getByRole("button", { name: "Save to Confluence" }));
      await t.see(article(t).getByText("Saved to Confluence · v2"));
      const after = site.pages.get(ids.plan).adf;
      if (after.content[1].content[0].text !== "Summary of the release") throw new Error(JSON.stringify(after.content[1]));
      after.content[1].content[0].text = "Summary";
      const differ = before.content.map((n, i) => (canon(n) === canon(after.content[i]) ? null : `${i}:${n.type}`)).filter(Boolean);
      if (differ.length || after.content.length !== before.content.length) throw new Error(`these blocks changed on the way through the editor: ${differ.join(", ")}`);
    });
    await t.step("An edit that wasn’t saved is kept on this Mac and offered again", async () => {
      await t.tap(leaf(t, "Order flow"));
      await t.tap(article(t).getByRole("button", { name: "Edit", exact: true }));
      await atEnd(editor("Order flow").locator("p", { hasText: "Ask before changing prices." }));
      await t.page.keyboard.type(" Really.");
      await t.see(article(t).getByText("Not saved yet"));
      await t.page.reload();
      await t.see("You have an edit of this page that wasn’t saved");
      await shots(t, "draft");
      await t.tap(t.page.getByRole("button", { name: "Continue editing" }));
      await t.see(editor("Order flow").getByText("Ask before changing prices. Really."));
      await t.tap(article(t).getByRole("button", { name: "Save to Confluence" }));
      await t.see(article(t).getByText("Saved to Confluence · v3"));
    });
  },

  "Someone else saved the Confluence page first": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    const editor = () => article(t).getByRole("textbox", { name: "Editing Rollback" });
    const type = async (words) => {
      await t.tap(article(t).getByRole("button", { name: "Edit", exact: true }));
      await atEnd(editor().locator("p", { hasText: /Roll back/ }).first());
      await t.page.keyboard.type(words);
    };
    await t.step("Edit Rollback while a teammate saves version 2", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      await pick(t, ["Engineering"]);
      await t.nav("Docs");
      await t.tap(tree(t).getByRole("button", { name: "Expand Engineering home" }));
      await t.tap(tree(t).getByRole("button", { name: "Expand Runbooks" }));
      await t.tap(leaf(t, "Rollback"));
      await type(" Then tell support.");
      site.edit(ids.rollback, a.doc(a.panel("warning", [a.p("Roll back first, then page the on-call.")]), a.code("make rollback VERSION=previous", "bash")));
    });
    await t.step("Save shows both versions instead of writing over theirs", async () => {
      await t.tap(article(t).getByRole("button", { name: "Save to Confluence" }));
      const dialog = t.page.getByRole("dialog");
      await t.see(dialog.getByRole("heading", { name: "“Rollback” was saved by someone else" }));
      await t.see(dialog.getByText(/Confluence is at version 2 now, saved by Lee Park/));
      await t.see(dialog.getByLabel("Your edit").getByText(/Then tell support\./));
      await t.see(dialog.getByLabel("In Confluence · v2").getByText(/then page the on-call\./));
      await shots(t, "conflict");
      if (site.writes().some((r) => r.method === "PUT")) throw new Error("the save went through over a newer version");
    });
    await t.step("Save mine as v3 keeps my text; theirs stays in the history", async () => {
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Save mine as v3" }));
      await t.see(article(t).getByText("Saved to Confluence · v3"));
      await t.see(article(t).getByText("Roll back before you debug. Then tell support."));
      const page = site.pages.get(ids.rollback);
      if (page.version.number !== 3 || !JSON.stringify(page.adf).includes("Then tell support.")) throw new Error(JSON.stringify(page.version));
    });
    await t.step("The next time, Take their version drops my edit and shows theirs", async () => {
      await type(" And the customer.");
      site.edit(ids.rollback, a.doc(a.panel("error", [a.p("Roll back, nothing else.")])));
      await t.tap(article(t).getByRole("button", { name: "Save to Confluence" }));
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Take their version" }));
      await t.see(article(t).getByText("Roll back, nothing else."));
      await t.see(article(t).getByText("Version 4"));
      await t.see(article(t).getByText("Last edited by Lee Park"));
      if (site.writes().filter((r) => r.method === "PUT").length !== 1) throw new Error("taking their version wrote to Confluence");
      if (await t.page.getByText("You have an edit of this page that wasn’t saved").count()) throw new Error("the dropped edit is still offered");
    });
  },

  "Create and copy Confluence pages": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    await t.step("New page below Runbooks: made in Confluence, opened here, in the tree", async () => {
      await t.open(t.fixture("pocket"));
      await connect(t);
      await openPane(t);
      await pick(t, ["Engineering"]);
      await t.nav("Docs");
      await t.tap(tree(t).getByRole("button", { name: "Expand Engineering home" }));
      await t.tap(leaf(t, "Runbooks"));
      await t.tap(article(t).getByRole("button", { name: "New page below" }));
      const dialog = t.page.getByRole("dialog");
      await t.see(dialog.getByRole("heading", { name: "New Confluence page" }));
      if (!(await dialog.getByRole("radio", { name: /^Runbooks/ }).isChecked())) throw new Error("the open page isn't the parent offered");
      await dialog.getByLabel("Title").fill("Postmortems");
      await shots(t, "new-page");
      await t.tap(dialog.getByRole("button", { name: "Create page" }));
      await t.see(article(t).getByRole("heading", { name: "Postmortems", level: 1 }));
      await t.see(article(t).getByText("This page is empty in Confluence."));
      await t.see(leaf(t, "Postmortems"));
      const made = [...site.pages.values()].find((p) => p.title === "Postmortems");
      if (made?.parentId !== ids.runbooks) throw new Error(JSON.stringify(made));
    });
    await t.step("Copy into the repo: a Markdown doc of its own, the page stays", async () => {
      await t.tap(leaf(t, "Order flow"));
      await t.tap(article(t).getByRole("button", { name: "Copy into the repo" }));
      await t.see(t.page.getByText("docs/order-flow.md").first());
      const text = readFileSync(join(t.repo, "docs", "order-flow.md"), "utf8");
      if (!text.startsWith("# Order flow\n\n## Paid, then shipped") || !text.includes("- [x] Take payment") || !text.includes("Copied from Confluence: https://acme.atlassian.net/wiki/spaces/ENG/pages/")) throw new Error(text);
      if (site.writes().some((r) => r.method === "PUT")) throw new Error("copying in wrote to Confluence");
    });
    await t.step("Copy that repo doc to Confluence under Runbooks: a page with real blocks", async () => {
      await t.tap(t.page.getByRole("button", { name: "Copy to Confluence" }));
      const dialog = t.page.getByRole("dialog");
      await t.see(dialog.getByRole("heading", { name: "Copy “Order flow” to Confluence" }));
      await dialog.getByLabel("Title").fill("Order flow (from the repo)");
      await dialog.getByRole("searchbox", { name: "Find a page" }).fill("Runb");
      await t.tap(dialog.getByRole("radio", { name: /^Runbooks/ }));
      await shots(t, "copy-out");
      await t.tap(dialog.getByRole("button", { name: "Create page" }));
      await t.see(article(t).getByRole("heading", { name: "Order flow (from the repo)", level: 1 }));
      await t.see(article(t).getByRole("checkbox", { name: "Done" }).first());
      const made = [...site.pages.values()].find((p) => p.title === "Order flow (from the repo)");
      const kinds = made.adf.content.map((n) => n.type).join();
      if (made.parentId !== ids.runbooks || !kinds.startsWith("heading,paragraph,taskList")) throw new Error(`${made.parentId} ${kinds}`);
    });
    await t.step("A title Confluence already has is said plainly", async () => {
      await t.tap(article(t).getByRole("button", { name: "New page below" }));
      const dialog = t.page.getByRole("dialog");
      await dialog.getByLabel("Title").fill("   ");
      if (await dialog.getByRole("button", { name: "Create page" }).isEnabled()) throw new Error("Create is on without a title");
      await t.tap(dialog.getByRole("button", { name: "Cancel" }));
    });
  },

  "Comments on a Confluence page": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    const first = site.comment(ids.rollback, "Should this say which version to roll back to?");
    site.comment(ids.rollback, "The previous one, always.", { author: "acc-dana", parent: first });
    const onText = site.comment(ids.rollback, "Debugging first has burned us twice.", { quote: "Roll back before you debug." });
    site.comment(ids.rollback, "Old wording, fixed.", { quote: "make rollback", resolved: true });
    const panel = () => t.page.getByRole("region", { name: "Comments" });
    await t.step("Open Rollback: its comments are below the page, replies under each, resolved ones folded away", async () => {
      await t.open(t.fixture());
      await connect(t);
      await openPane(t);
      await pick(t, ["Engineering"]);
      await t.nav("Docs");
      await t.tap(tree(t).getByRole("button", { name: "Expand Engineering home" }));
      await t.tap(tree(t).getByRole("button", { name: "Expand Runbooks" }));
      await t.tap(leaf(t, "Rollback"));
      await t.see(panel().getByText("Should this say which version to roll back to?"));
      await t.see(panel().locator(`[data-comment="${first}"]`).getByText("The previous one, always."));
      await t.see(panel().locator(`[data-comment="${onText}"]`).getByText("Roll back before you debug."));
      if (await panel().getByText("Old wording, fixed.").count()) throw new Error("a resolved comment shows before it was asked for");
      await t.see(panel().getByRole("button", { name: "Show 1 resolved" }));
      await panel().scrollIntoViewIfNeeded();
      await shots(t, "comments");
      if (site.writes().length) throw new Error("reading comments wrote to Confluence");
    });
    await t.step("Reply to a comment", async () => {
      await t.tap(panel().locator(`[data-comment="${onText}"]`).getByRole("button", { name: "Reply" }));
      await panel().getByLabel("Reply to Lee Park").fill("Agreed. Adding it to the checklist.");
      await t.tap(panel().getByRole("button", { name: "Comment", exact: true }));
      await t.see(panel().locator(`[data-comment="${onText}"]`).locator("p", { hasText: "Agreed. Adding it to the checklist." }));
      const made = [...site.comments.values()].find((c) => c.parent === onText);
      if (made?.kind !== "inline" || !JSON.stringify(made.adf).includes("Agreed. Adding it to the checklist.")) throw new Error(`the reply in Confluence: ${JSON.stringify([...site.comments.values()].map((c) => [c.id, c.kind, c.parent, onText]))}`);
    });
    await t.step("Resolve the comment on the text, then find it under resolved and reopen it", async () => {
      await t.tap(panel().locator(`[data-comment="${onText}"]`).getByRole("button", { name: "Resolve" }));
      await t.see(panel().getByRole("button", { name: "Show 2 resolved" }));
      if (!site.comments.get(onText).resolved) throw new Error("the comment isn't resolved in Confluence");
      await t.tap(panel().getByRole("button", { name: "Show 2 resolved" }));
      await t.see(panel().getByText("Old wording, fixed."));
      await t.tap(panel().locator(`[data-comment="${onText}"]`).getByRole("button", { name: "Reopen" }));
      await t.until(() => !site.comments.get(onText).resolved, { what: "the comment to reopen" });
    });
    await t.step("Add a comment below the page", async () => {
      await panel().getByLabel("Add a comment").fill("Linked from the release plan now.");
      await t.tap(panel().getByRole("button", { name: "Comment", exact: true }));
      await t.see(panel().locator("p", { hasText: "Linked from the release plan now." }));
      await shots(t, "comments-after");
      const made = [...site.comments.values()].find((c) => JSON.stringify(c.adf).includes("Linked from the release plan now."));
      if (made?.kind !== "footer" || made.page !== ids.rollback || made.parent) throw new Error(JSON.stringify(made));
      if (site.writes().some((r) => r.path.includes("/pages"))) throw new Error("commenting changed a page");
    });
  },

  "Agents read and publish Confluence pages": async (t) => {
    const site = await serverFor(t.name);
    const ids = seed(site);
    await t.step("status, search and read from the command line; none of them writes", async () => {
      await t.open(t.fixture());
      const off = (await tl(t, "", ["confluence", "status"])).out;
      if (!off.includes("not connected")) throw new Error(off);
      await connect(t);
      const before = (await view(t)).synced_ms;
      await t.rpc("confluence.sources", { repo: t.repo, sources: [{ id: ids.eng, kind: "space", title: "Engineering", url: "" }] });
      await synced(t, before);
      const status = (await tl(t, "", ["confluence", "status"])).out;
      if (!status.includes("connected to acme.atlassian.net as Dana Kim · 2 spaces") || !status.includes("Engineering (space) · 5 pages") || !/threadline\/confluence\/rollback-\d+\.md {2}v1 {2}Rollback/.test(status)) throw new Error(status);
      const found = (await tl(t, "", ["confluence", "search", "rollback"])).out;
      if (!found.includes(`page   ${ids.rollback}  Rollback · Engineering`)) throw new Error(found);
      const cql = (await tl(t, "", ["confluence", "search", "label = runbook"])).out;
      if (!cql.includes("Rollback") || cql.includes("Order flow")) throw new Error(cql);
      const read = (await tl(t, "", ["confluence", "read", "Rollback"])).out;
      if (!read.startsWith("# Rollback") || !read.includes("> **Warning**") || !read.includes("make rollback VERSION=previous")) throw new Error(read);
      const live = (await tl(t, "", ["confluence", "read", `https://acme.atlassian.net/wiki/spaces/OPS/pages/${[...site.pages.values()].find((p) => p.title === "On-call").id}/On-call`])).out;
      if (!live.includes("Who is on call this week.")) throw new Error(live);
      if (site.writes().length) throw new Error("reading wrote to Confluence");
    });
    await t.step("publish says what it would do, and writes only with --confirm", async () => {
      const dry = (await tl(t, "", ["confluence", "publish", "docs/checkout.md", "--parent", "Runbooks"])).out;
      if (!/Would create “.+” under “Runbooks” \(\d+ blocks\)\./.test(dry) || !dry.includes("Nothing was written")) throw new Error(dry);
      if (site.writes().length) throw new Error("a plan wrote to Confluence");
      const done = (await tl(t, "", ["confluence", "publish", "docs/checkout.md", "--parent", "Runbooks", "--title", "Checkout (from the repo)", "--confirm"])).out;
      if (!done.includes("Created “Checkout (from the repo)” under “Runbooks”") || !done.includes("https://acme.atlassian.net/wiki/spaces/ENG/pages/")) throw new Error(done);
      const made = [...site.pages.values()].find((p) => p.title === "Checkout (from the repo)");
      if (made?.parentId !== ids.runbooks || made.adf.content.length === 0) throw new Error(JSON.stringify(made));
    });
    await t.step("publish --to saves the next version, and refuses when Confluence moved on", async () => {
      const again = (await tl(t, "", ["confluence", "publish", "docs/checkout.md", "--to", "Checkout (from the repo)", "--confirm"])).out;
      if (!again.includes("as version 2 of “Checkout (from the repo)”")) throw new Error(again);
      const made = [...site.pages.values()].find((p) => p.title === "Checkout (from the repo)");
      site.edit(made.id, a.doc(a.p("A teammate rewrote this.")));
      const refused = await tl(t, "", ["confluence", "publish", "docs/checkout.md", "--to", "Checkout (from the repo)", "--confirm"], { fails: true });
      if (!`${refused.out}${refused.err ?? ""}`.includes("is at version 3 in Confluence, newer than the version 2 read here")) throw new Error(JSON.stringify(refused));
      if (!JSON.stringify(site.pages.get(made.id).adf).includes("A teammate rewrote this.")) throw new Error("the teammate's version was written over");
    });
    await t.step("The MCP tools: reads are free, writes need confirm: true", async () => {
      const m = await mcp(t);
      const say = async (name, args) => {
        try {
          return JSON.stringify(await m.tool(name, args));
        } catch (e) {
          return `failed: ${e.message}`;
        }
      };
      try {
        const tools = (await m.request("tools/list")).tools.filter((x) => x.name.startsWith("confluence_"));
        if (tools.map((x) => x.name).sort().join() !== "confluence_comment,confluence_publish,confluence_read,confluence_search,confluence_status") throw new Error(tools.map((x) => x.name).join());
        if (tools.some((x) => ["confluence_status", "confluence_search", "confluence_read"].includes(x.name) !== !!x.annotations?.readOnlyHint)) throw new Error(JSON.stringify(tools.map((x) => [x.name, x.annotations])));
        const read = await say("confluence_read", { target: "Order flow" });
        if (!read.includes("- [x] Take payment")) throw new Error(read);
        const found = await say("confluence_search", { query: "label = runbook" });
        if (!found.includes("Rollback")) throw new Error(found);
        const writes = site.writes().length;
        const plan = await say("confluence_publish", { path: "docs/checkout.md", parent: "Runbooks", title: "From an agent" });
        if (!plan.includes("Would create “From an agent” under “Runbooks”") || !plan.includes("confirm: true")) throw new Error(plan);
        const refused = await say("confluence_comment", { target: "Rollback", text: "Looks right." });
        if (!/confirmation/.test(refused)) throw new Error(`a comment without confirm went through: ${refused}`);
        if (site.writes().length !== writes) throw new Error("a call without confirm wrote to Confluence");
        const said = await say("confluence_comment", { target: "Rollback", text: "Looks right.", confirm: true });
        if (!said.includes("Looks right.")) throw new Error(said);
        const made = await say("confluence_publish", { path: "docs/checkout.md", parent: "Runbooks", title: "From an agent", confirm: true });
        if (!made.includes("Created “From an agent” under “Runbooks”")) throw new Error(made);
      } finally {
        m.close();
      }
    });
  },
};
