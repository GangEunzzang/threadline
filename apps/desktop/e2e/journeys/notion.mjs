import { execFileSync } from "node:child_process";
import { existsSync, mkdirSync, readFileSync, readdirSync, statSync } from "node:fs";
import { join } from "node:path";
import { approve, b, CLIENT, seed, startNotion, TOKEN } from "../fakes/notion.mjs";

const SHOTS = process.env.NOTION_SHOTS;

/** One stand-in workspace per journey, so what one journey writes never shows in another. */
const servers = new Map();
const serverFor = async (journey) => {
  if (!servers.has(journey)) servers.set(journey, await startNotion());
  return servers.get(journey);
};
for (const name of ["Connect Notion with a token", "Read Notion pages as docs", "Notion on a repository with few docs", "Fix what stops Notion", "Sign in to Notion with a public integration"]) await serverFor(name);

export const env = ({ journey }) => ({ THREADLINE_NOTION_BASE: servers.get(journey)?.url ?? "http://127.0.0.1:9", THREADLINE_OAUTH_PORT: "0" });

/** Keeps a picture of the screen in both themes when NOTION_SHOTS names a folder. */
async function shots(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ["light", "dark"]) {
    await t.page.evaluate((th) => document.documentElement.setAttribute("data-theme", th), theme);
    await t.page.waitForTimeout(300);
    await t.page.screenshot({ path: join(SHOTS, `${name}-${theme}.png`) });
  }
  await t.page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
}

const row = (t) => t.page.locator('[data-service="notion"]').first();
const view = (t) => t.rpc("notion.get", { repo: t.repo });
const synced = (t) => t.until(async () => !(await view(t)).syncing && (await view(t)), { what: "the sync to end" });

async function openPane(t) {
  await t.nav("Docs");
  await t.tap(t.page.getByRole("button", { name: "Notion", exact: true }));
  await t.see(t.page.getByRole("heading", { name: "Notion", exact: true }));
}

async function connect(t) {
  const c = await t.rpc("notion.connect", { token: TOKEN });
  if (c.state !== "connected") throw new Error(JSON.stringify(c));
}

async function pick(t, titles) {
  await t.tap(t.page.getByRole("button", { name: "Add pages" }));
  for (const title of titles) await t.tap(t.page.getByRole("checkbox", { name: new RegExp(`^${title}`) }));
  await t.tap(t.page.getByRole("button", { name: titles.length === 1 ? "Add 1" : `Add ${titles.length}` }));
}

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

export default {
  "Connect Notion with a token": async (t) => {
    const notion = await serverFor(t.name);
    seed(notion);
    await t.step("Settings → Docs shows Notion, not connected", async () => {
      await t.open(t.fixture());
      await t.nav("Settings");
      await row(t).scrollIntoViewIfNeeded();
      await t.see(row(t).getByText("Not connected"));
      await shots(t, "before-settings");
    });
    await t.step("Connect opens the guided card", async () => {
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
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
      await t.nav("설정");
      await row(t).scrollIntoViewIfNeeded();
      await t.see("Acme · Threadline docs · 통합 토큰");
      await t.lang("en");
      await t.theme("light");
      await t.nav("Settings");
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
    await t.step("Docs → Notion, connected, nothing picked yet", async () => {
      await t.open(t.fixture());
      await connect(t);
      await t.nav("Docs");
      await shots(t, "before-docs");
      await openPane(t);
      await t.see("No pages picked yet. Add the pages and databases this repository’s docs live in.");
      await shots(t, "pane-empty");
    });
    await t.step("The picker lists what the integration sees and searches it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Add pages" }));
      await t.see(t.page.getByRole("checkbox", { name: /^Team handbook/ }));
      await t.see(t.page.getByRole("checkbox", { name: /^Runbooks/ }));
      await t.page.getByLabel("Search pages and databases").fill("runb");
      await t.see(t.page.getByRole("checkbox", { name: /^Runbooks/ }));
      await t.until(async () => (await t.page.getByRole("checkbox").count()) === 1, { what: "the search to narrow the list" });
      await t.page.getByLabel("Search pages and databases").fill("");
      await t.tap(t.page.getByRole("checkbox", { name: /^Team handbook/ }));
      await t.tap(t.page.getByRole("checkbox", { name: /^Runbooks/ }));
      await shots(t, "picker");
      await t.tap(t.page.getByRole("button", { name: "Add 2" }));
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
      await t.tap(t.page.getByRole("button", { name: "Notion", exact: true }));
      await t.tap(t.page.getByRole("button", { name: /Team handbook/ }).first());
      await t.see(t.page.getByRole("heading", { name: "Team handbook", level: 1 }));
      await t.see("Orders are exported every night.");
      await t.see(t.page.getByRole("cell", { name: "Grace" }));
      await t.see("From Notion");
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
      await t.tap(t.page.getByRole("button", { name: "Sync now" }));
      await synced(t);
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
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.page.getByLabel("Integration token").fill(TOKEN);
      await t.tap(row(t).getByRole("button", { name: "Save", exact: true }));
      await t.see("Acme · Threadline docs · Integration token");
    });
    await t.step("Pick the runbooks database and see its rows as docs", async () => {
      await pick(t, ["Runbooks"]);
      const v = await synced(t);
      if (v.docs.length !== 2) throw new Error(JSON.stringify(v.docs.map((d) => d.title)));
      await t.see("Database · 2 pages read");
      await shots(t, "pocket-pane");
      await t.tap(t.page.getByRole("button", { name: "Notion", exact: true }));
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
      await t.tap(t.page.getByRole("button", { name: "Sync now" }));
      const v = await synced(t);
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
      await t.nav("Settings");
      await row(t).scrollIntoViewIfNeeded();
      await t.tap(row(t).getByRole("button", { name: "Connect", exact: true }));
      await t.tap(row(t).getByRole("button", { name: "Sign in with a public integration instead" }));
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
};
