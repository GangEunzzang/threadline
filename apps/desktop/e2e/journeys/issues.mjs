import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { KEY, seed, startLinear } from "../fakes/linear.mjs";
import { mcp, tl } from "../lib/cli.mjs";
import { collectWithHooks, outsideHistory } from "../lib/outside.mjs";

const SHOTS = process.env.LINEAR_SHOTS;

/** One stand-in workspace per journey, so what one journey writes never shows in another. */
const servers = new Map();
const NAMES = ["Connect Linear from the Issues screen", "Work through issues with the keyboard", "Move issues on the board", "Edit an issue like a document", "Create an issue from a template", "An issue and its work in Threadline", "Start work from an issue", "Status moves only when turned on", "Agents read and write issues with confirm"];
for (const name of NAMES) servers.set(name, await startLinear(name === "An issue and its work in Threadline" ? seed({ key: "ENG", startAt: 41 }) : name === "Status moves only when turned on" ? seed({ key: "ENG", startAt: 41, github: true }) : seed()));

const dirs = new Map();
export const env = ({ journey, dataDir }) => (dirs.set(journey, dataDir), { THREADLINE_LINEAR_API: servers.get(journey)?.url ?? "http://127.0.0.1:9/graphql", THREADLINE_KEYCHAIN: `dev.threadline.e2e.issues-${NAMES.indexOf(journey)}` });

/** Keeps a picture of the screen in both themes when LINEAR_SHOTS names a folder. */
async function shots(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ["light", "dark"]) {
    await t.page.evaluate((th) => document.documentElement.setAttribute("data-theme", th), theme);
    await t.page.waitForTimeout(300); // why: the theme's colour transition has no event to wait for; only runs when LINEAR_SHOTS is set
    await t.page.screenshot({ path: join(SHOTS, `${name}-${theme}.png`) });
  }
  await t.page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
}

const view = (t) => t.rpc("linear.get", { repo: t.repo });
const read = (t) => t.until(async () => {
  const v = await view(t);
  return !v.syncing && v.synced_ms && v.issues.length > 0 && v;
}, { what: "Linear to be read" });

/** Connects and picks the Product team without the screen, for journeys about what comes after. */
async function connected(t, fixture = "shop") {
  await t.open(t.fixture(fixture), { name: "issues" });
  const v = await t.rpc("linear.connect", { repo: t.repo, key: KEY });
  if (v.link !== "connected") throw new Error(JSON.stringify(v));
  await t.until(async () => (await view(t)).teams.length === 2, { what: "the teams" });
  await t.rpc("linear.teams", { repo: t.repo, teams: ["t1"] });
  await read(t);
  await t.page.reload();
  await t.see(t.page.getByRole("tab", { name: "My issues" }));
}

const row = (t, key) => t.page.locator(`[data-issue="${key}"]`);
const group = (t, name) => t.page.getByRole("region", { name, exact: true });
const picker = (t) => t.page.getByRole("combobox");

/** Moves the keyboard cursor onto an issue with J. */
async function cursorTo(t, key) {
  for (let n = 0; n < 40; n++) {
    if (await t.page.locator(`[data-issue="${key}"][aria-current="true"]`).count()) return;
    await t.page.keyboard.press("j");
  }
  throw new Error(`the cursor never reached ${key}`);
}

export default {
  "Connect Linear from the Issues screen": async (t) => {
    const linear = servers.get(t.name);
    await t.step("A repository with nothing set up: Sidebar → Issues asks to connect", async () => {
      await t.open(t.fixture("pocket"), { name: "features" });
      await t.nav("Issues");
      await t.see(t.page.getByRole("heading", { name: "Connect Linear" }));
      await t.see("Under Personal API keys, create a key named Threadline with full access.");
      await t.see(t.page.getByRole("button", { name: "Open Linear's API keys" }));
      if (linear.world.seen.length) throw new Error("Linear was asked before a key was given");
      await shots(t, "issues-not-connected");
    });
    await t.step("A wrong key is refused and not kept", async () => {
      await t.page.getByLabel("Personal API key").fill("lin_api_wrong");
      await t.tap(t.page.getByRole("button", { name: "Connect", exact: true }));
      await t.see("Linear didn't accept that key.");
      if ((await view(t)).link !== "not_connected") throw new Error("a refused key was kept");
    });
    await t.step("The right key connects and asks which teams this repository shows", async () => {
      await t.page.getByLabel("Personal API key").fill(KEY);
      await t.tap(t.page.getByRole("button", { name: "Connect", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Pick the teams for this repository" }));
      await t.see(t.page.getByRole("checkbox", { name: /Product/ }));
      await t.see(t.page.getByRole("checkbox", { name: /Platform/ }));
      await shots(t, "issues-pick-teams");
    });
    await t.step("Pick Product: its issues are read and My issues opens", async () => {
      await t.tap(t.page.getByRole("checkbox", { name: /Product/ }));
      await t.tap(t.page.getByRole("button", { name: "Show issues" }));
      await t.see(t.page.getByRole("tab", { name: "My issues", selected: true }));
      await t.see(row(t, "ABC-1").getByRole("button", { name: "Bulk export of orders" }));
      await t.see(group(t, "In Review"));
      if (await row(t, "ABC-3").count()) throw new Error("an issue assigned to someone else is under My issues");
      if (await row(t, "OPS-1").count()) throw new Error("a team that wasn't picked is shown");
      await shots(t, "issues-list-pocket");
    });
    await t.step("The key is only in the secret store; the cache has issues and no key", async () => {
      const cache = readFileSync(join(dirs.get(t.name), "linear", "cache.json"), "utf8").includes(KEY);
      if (cache) throw new Error("the key is in the cache file");
      if (existsSync(join(t.repo, "threadline", "linear.json"))) throw new Error("something was written into the repository");
      if (!linear.asked("Issues").every((s) => s.variables.filter.team.id.eq === "t1")) throw new Error("a team that wasn't picked was read");
    });
    await t.step("In Korean and dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(t.page.getByRole("tab", { name: "내 이슈", selected: true }));
      await t.see(t.page.getByRole("button", { name: /^새 이슈/ }));
      await t.lang("en");
      await t.theme("light");
    });
    await t.step("⋯ → Disconnect forgets the key and what was read", async () => {
      await t.see(t.page.getByRole("tab", { name: "My issues" }));
      await t.tap(t.page.getByRole("button", { name: "More" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Disconnect Linear" }));
      await t.see(t.page.getByRole("heading", { name: "Connect Linear" }));
      const v = await view(t);
      if (v.link !== "not_connected" || v.issues.length) throw new Error(JSON.stringify({ link: v.link, issues: v.issues.length }));
    });
  },

  "Work through issues with the keyboard": async (t) => {
    const linear = servers.get(t.name);
    await t.step("All issues, grouped by status the way Linear orders them", async () => {
      await connected(t);
      await t.tap(t.page.getByRole("tab", { name: "All issues" }));
      const names = await t.page.locator("section[aria-label] h2").allTextContents();
      if (names.join() !== "Triage,In Review,In Progress,Todo,Backlog,Done,Canceled") throw new Error(names.join());
      await t.see(row(t, "ABC-2").getByRole("img", { name: "Priority: Urgent" }).or(row(t, "ABC-2").getByRole("button", { name: "Priority: Urgent" })));
      await shots(t, "issues-list");
    });
    await t.step("J moves the cursor; S changes the status in Linear at once", async () => {
      await cursorTo(t, "ABC-3");
      await t.page.keyboard.press("s");
      await t.see(picker(t));
      await picker(t).fill("review");
      await shots(t, "issues-status-menu");
      await t.page.keyboard.press("Enter");
      await t.see(group(t, "In Review").locator('[data-issue="ABC-3"]'));
      await t.until(() => linear.issue("ABC-3").state.id === "s-review", { what: "Linear to have the new status" });
    });
    await t.step("P, A and L set priority, assignee and labels", async () => {
      await t.page.keyboard.press("p");
      await picker(t).fill("urgent");
      await t.page.keyboard.press("Enter");
      await t.see(row(t, "ABC-3").getByRole("button", { name: "Priority: Urgent" }));
      await t.page.keyboard.press("a");
      await picker(t).fill("linus");
      await t.page.keyboard.press("Enter");
      await t.see(row(t, "ABC-3").getByRole("button", { name: "Assignee: Linus Berg" }));
      await t.page.keyboard.press("l");
      await picker(t).fill("perf");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.press("Escape");
      await t.see(row(t, "ABC-3").getByText("Performance"));
      await t.until(() => {
        const i = linear.issue("ABC-3");
        return i.priority === 1 && i.assignee?.id === "u3" && i.labelIds.includes("l-perf") && i.labelIds.includes("l-feat");
      }, { what: "Linear to have the changes" });
    });
    await t.step("C creates an issue; ⌘Enter sends it", async () => {
      await t.page.keyboard.press("c");
      await t.see(t.page.getByRole("heading", { name: "New issue" }));
      await t.page.getByLabel("Issue title").fill("Export as XLSX");
      await t.page.getByLabel("Description").fill("Finance asked for a spreadsheet they can open directly.");
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Priority" }));
      await picker(t).fill("high");
      await t.page.keyboard.press("Enter");
      await shots(t, "issues-create");
      await t.page.keyboard.press("ControlOrMeta+Enter");
      await t.see(row(t, "ABC-17").getByRole("button", { name: "Export as XLSX" }));
      const made = linear.issue("ABC-17");
      if (made?.priority !== 2 || !made.description.includes("spreadsheet") || made.team.id !== "t1") throw new Error(JSON.stringify(made));
    });
    await t.step("/ searches; Filter narrows by label", async () => {
      await t.page.keyboard.press("/");
      await t.page.keyboard.type("refund");
      await t.until(async () => (await t.page.locator("[data-issue]").count()) === 2, { what: "two issues about refunds" });
      await t.page.keyboard.press("Escape");
      await t.tap(t.page.getByRole("button", { name: "Filter" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Labels" }));
      await picker(t).fill("bug");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.press("Escape");
      await t.see(t.page.getByRole("button", { name: "Clear filters: Bug" }));
      if (await row(t, "ABC-1").count()) throw new Error("an issue without the Bug label passed the filter");
      await t.see(row(t, "ABC-2"));
      await t.tap(t.page.getByRole("button", { name: "Clear filters", exact: true }));
    });
    await t.step("A teammate renames an issue in Linear; only what changed is read again", async () => {
      linear.teammate("ABC-10", { title: "Audit log for refunds and voids" });
      const before = linear.asked("Issues").length;
      await t.tap(t.page.getByRole("button", { name: "More" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Refresh from Linear" }));
      await t.see(row(t, "ABC-10").getByRole("button", { name: "Audit log for refunds and voids" }));
      const asked = linear.asked("Issues").slice(before);
      if (!asked.length || !asked.every((a) => a.variables.filter.updatedAt?.gte && a.variables.first === 25)) throw new Error(JSON.stringify(asked.map((a) => a.variables)));
    });
    await t.step("Enter opens the issue; its properties change from the page", async () => {
      await t.page.keyboard.press("Escape");
      await cursorTo(t, "ABC-1");
      await t.page.keyboard.press("Enter");
      await t.until(async () => (await t.page.getByRole("textbox", { name: "Title" }).inputValue()) === "Bulk export of orders", { what: "the issue's title" });
      await t.see(/Support exports orders one page at a time\./);
      await t.tap(t.page.getByRole("button", { name: "Estimate" }));
      await picker(t).fill("8");
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("button", { name: "Estimate" }).getByText("8 points"));
      await t.until(() => linear.issue("ABC-1").estimate === 8, { what: "Linear to have the estimate" });
      await shots(t, "issue-page");
      await t.tap(t.page.getByRole("button", { name: "Issues", exact: true }).last());
      await t.see(t.page.getByRole("tab", { name: "All issues", selected: true }));
    });
  },

  "Move issues on the board": async (t) => {
    const linear = servers.get(t.name);
    const column = (name) => t.page.locator(`section[data-column="${name}"]`);
    await t.step("Board: one column per status, cards with priority, labels and assignee", async () => {
      await connected(t);
      await t.tap(t.page.getByRole("tab", { name: "All issues" }));
      await t.tap(t.page.getByRole("tab", { name: "Board" }));
      await t.see(column("In Progress").locator('[data-issue="ABC-1"]'));
      await t.see(column("Todo").locator('[data-issue="ABC-3"]'));
      await shots(t, "issues-board");
    });
    await t.step("Drag a card to In Progress: it moves at once and Linear has it", async () => {
      await column("Todo").locator('[data-issue="ABC-3"]').dragTo(column("In Progress"));
      await t.see(column("In Progress").locator('[data-issue="ABC-3"]'));
      await t.until(() => linear.issue("ABC-3").state.id === "s-prog", { what: "Linear to have the move" });
    });
    await t.step("Linear refuses a move: the card goes back and a message offers Retry", async () => {
      linear.world.failNext = "IssueUpdate";
      await column("Todo").locator('[data-issue="ABC-9"]').dragTo(column("Backlog"));
      await t.see("Linear didn't save the change to ABC-9, so it was undone. Linear could not save that change.");
      await t.see(column("Todo").locator('[data-issue="ABC-9"]'));
      if (linear.issue("ABC-9").state.id !== "s-todo") throw new Error("a refused move reached Linear");
      await shots(t, "issues-refused");
      await t.tap(t.page.getByRole("alert").getByRole("button", { name: "Retry", exact: true }));
      await t.see(column("Backlog").locator('[data-issue="ABC-9"]'));
      await t.until(() => linear.issue("ABC-9").state.id === "s-back", { what: "the retried move" });
    });
    await t.step("Linear asks to slow down: a quiet note, and the board stays", async () => {
      linear.world.limitNext = 1;
      await t.tap(t.page.getByRole("button", { name: "More" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Refresh from Linear" }));
      await t.see(/Linear asked Threadline to slow down/);
      await t.see(column("In Progress").locator('[data-issue="ABC-3"]'));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(column("In Progress").locator('[data-issue="ABC-1"]'));
      await t.theme("light");
    });
  },

  "Edit an issue like a document": async (t) => {
    const linear = servers.get(t.name);
    const page = t.page;
    const section = (name) => page.getByRole("region", { name, exact: true });
    await t.step("Open an issue: title, description, sub-issues, relations, links and activity on one page", async () => {
      await connected(t);
      await t.tap(row(t, "ABC-1").getByRole("button", { name: "Bulk export of orders" }));
      await t.see(page.getByRole("textbox", { name: "Title" }));
      await t.see(section("Sub-issues").locator('[data-issue="ABC-2"]'));
      await t.see(section("Sub-issues").getByText("0 of 2"));
      await t.see(section("Relations").getByText("Blocked by"));
      await t.see(section("Links").getByRole("button", { name: "Export flow", exact: true }));
      await t.see("Ada Lovelace moved this from Todo to In Progress");
      await t.see("Stream it. The job writes straight to storage.");
      await shots(t, "issue-page-full");
    });
    await t.step("Rename it and write in the description: both are saved to Linear as you go", async () => {
      const title = page.getByRole("textbox", { name: "Title" });
      await title.fill("Bulk export of orders and refunds");
      await title.press("Enter");
      await t.until(() => linear.issue("ABC-1").title === "Bulk export of orders and refunds", { what: "the new title" });
      const editor = page.getByRole("textbox", { name: "Description of ABC-1" });
      await editor.getByText("Support exports orders one page at a time.").click();
      await page.keyboard.press(process.platform === "darwin" ? "Meta+ArrowRight" : "End");
      await page.keyboard.type(" Refunds come with it.");
      await t.see("Saved to Linear");
      const text = linear.issue("ABC-1").description;
      if (!text.includes("in one file. Refunds come with it.") || !text.includes("## Scope") || !text.includes("- [ ] A background job above 5,000 rows") || !text.includes('exportOrders({ filter, format: "csv" });')) throw new Error(text);
      await shots(t, "issue-description-edit");
    });
    await t.step("Comment, reply, edit and delete", async () => {
      await page.getByRole("textbox", { name: "Leave a comment…" }).fill("I'll take the background job.");
      await t.tap(section("Activity").getByRole("button", { name: "Comment", exact: true }));
      await t.until(() => linear.world.comments.some((c) => c.body === "I'll take the background job." && !c.parent), { what: "the comment in Linear" });
      const theirs = page.locator("article", { hasText: "Do we cap the file size, or stream it?" });
      await theirs.getByText("Do we cap the file size").hover();
      await t.tap(theirs.getByRole("button", { name: "Reply" }).first());
      await page.getByRole("textbox", { name: "Write a reply…" }).fill("Capped at 50 MB per part.");
      await page.keyboard.press("ControlOrMeta+Enter");
      await t.until(() => linear.world.comments.some((c) => c.body === "Capped at 50 MB per part." && c.parent?.id === "c1"), { what: "the reply in Linear" });
      const mine = page.locator("[data-comment]", { hasText: "I'll take the background job." });
      await mine.hover();
      await t.tap(mine.getByRole("button", { name: "Edit" }));
      await page.getByRole("textbox", { name: "Comment", exact: true }).fill("I'll take the background job this cycle.");
      await t.tap(page.getByRole("button", { name: "Save", exact: true }));
      await t.see(page.locator("[data-comment]", { hasText: "I'll take the background job this cycle." }).getByText("edited"));
      await t.until(() => linear.world.comments.some((c) => c.body === "I'll take the background job this cycle."), { what: "the edit in Linear" });
      await shots(t, "issue-comments");
      const reply = page.locator("[data-comment]", { hasText: "Capped at 50 MB per part." });
      await reply.hover();
      await t.tap(reply.getByRole("button", { name: "Delete" }));
      await t.tap(page.getByRole("dialog").getByRole("button", { name: "Delete" }));
      await t.until(() => !linear.world.comments.some((c) => c.body === "Capped at 50 MB per part."), { what: "the delete in Linear" });
    });
    await t.step("Linear refuses a comment: it comes back to the box with the reason", async () => {
      linear.world.failNext = "CommentCreate";
      const box = page.getByRole("textbox", { name: "Leave a comment…" });
      await box.fill("This one is refused.");
      await page.keyboard.press("ControlOrMeta+Enter");
      await t.see("Linear didn't take the comment, so it is back in the box. Linear could not save that change.");
      if ((await box.inputValue()) !== "This one is refused.") throw new Error("the refused comment was lost");
      if (linear.world.comments.some((c) => c.body === "This one is refused.")) throw new Error("a refused comment reached Linear");
      await box.fill("");
    });
    await t.step("Add a sub-issue, move it, relate another issue and attach a link", async () => {
      await t.tap(page.getByRole("button", { name: "Add sub-issue" }));
      await page.getByRole("textbox", { name: "Sub-issue title" }).fill("Email the link when the file is ready");
      await page.keyboard.press("Enter");
      await t.see(section("Sub-issues").locator('[data-issue="ABC-17"]'));
      if (linear.issue("ABC-17").parent?.id !== linear.issue("ABC-1").id) throw new Error("the sub-issue has no parent in Linear");
      await t.tap(section("Sub-issues").locator('[data-issue="ABC-2"]').getByRole("button", { name: "Status: Todo" }));
      await picker(t).fill("done");
      await page.keyboard.press("Enter");
      await t.see(section("Sub-issues").getByText("1 of 3"));
      await t.tap(page.getByRole("button", { name: "Add relation" }));
      await picker(t).fill("related");
      await page.keyboard.press("Enter");
      await picker(t).fill("ABC-9");
      await page.keyboard.press("Enter");
      await t.see(section("Relations").locator('[data-relation="related"]').getByText("Customer merge loses notes"));
      await t.tap(page.getByRole("button", { name: "Remove: Blocked by ABC-5" }));
      await t.until(() => !linear.world.relations.some((r) => r.id === "r1"), { what: "the relation to go" });
      await t.tap(page.getByRole("button", { name: "Add link" }));
      await page.getByRole("textbox", { name: "Add link" }).fill("https://example.com/spec/exports");
      await page.getByRole("textbox", { name: "Title (optional)" }).fill("Export spec");
      await page.keyboard.press("Enter");
      await t.see(section("Links").getByRole("button", { name: "Export spec", exact: true }));
      if (!linear.world.attachments.some((a) => a.url === "https://example.com/spec/exports" && a.title === "Export spec")) throw new Error("the link is not in Linear");
    });
    await t.step("A teammate comments in Linear: it shows after the next read", async () => {
      linear.world.comments.push({ id: "c-teammate", body: "Design is ready for the progress bar.", createdAt: new Date().toISOString(), editedAt: null, url: "", user: { id: "u2" }, parent: null, issue: linear.issue("ABC-1").id });
      linear.teammate("ABC-1", { priority: 1 });
      await t.rpc("linear.sync", { repo: t.repo, force: true });
      await t.see("Design is ready for the progress bar.", 20_000);
      await t.see(page.getByRole("button", { name: "Priority" }).getByText("Urgent"));
      await t.see("Grace Hopper set the priority to Urgent");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(page.getByRole("textbox", { name: "Title" }));
      await t.see("Design is ready for the progress bar.");
      await t.theme("light");
    });
  },

  "Create an issue from a template": async (t) => {
    const linear = servers.get(t.name);
    await t.step("A repository with nothing set up: C, then Template → Bug report fills the form", async () => {
      await connected(t, "pocket");
      await t.page.keyboard.press("c");
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Template" }));
      await picker(t).fill("bug");
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("dialog").getByRole("button", { name: "High" }));
      await t.see(t.page.getByRole("dialog").getByText("Bug", { exact: true }));
      const title = t.page.getByLabel("Issue title");
      if ((await title.inputValue()) !== "Bug: ") throw new Error(await title.inputValue());
      if (!(await t.page.getByLabel("Description").inputValue()).includes("## Steps to reproduce")) throw new Error("the template's description is missing");
      await shots(t, "issue-template");
    });
    await t.step("Finish the title and create: Linear gets the template's fields", async () => {
      await t.page.getByLabel("Issue title").fill("Bug: totals are wrong after a refund");
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: /^Create issue/ }));
      await t.until(() => linear.issue("ABC-17"), { what: "the issue in Linear" });
      const made = linear.issue("ABC-17");
      if (made.priority !== 2 || !made.labelIds.includes("l-bug") || !made.description.includes("## Steps to reproduce") || made.assignee?.id !== "u1") throw new Error(JSON.stringify(made));
      if (linear.asked("IssueCreate").at(-1).variables.input.templateId !== "tpl1") throw new Error("the template wasn't named to Linear");
      await t.see(row(t, "ABC-17").getByRole("button", { name: "Bug: totals are wrong after a refund" }));
    });
  },

  "An issue and its work in Threadline": async (t) => {
    const linear = servers.get(t.name);
    const page = t.page;
    const work = () => page.getByRole("region", { name: "In Threadline", exact: true });
    await t.step("A backend whose work happened outside Threadline, under the key ENG-41", async () => {
      const repo = t.fixture("api");
      outsideHistory(t, repo);
      await t.open(repo, { name: "issues" });
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
      await t.until(async () => {
        const v = await t.rpc("capture.get", { repo: t.repo });
        return !v.collecting && v.collected_ms;
      }, { timeout: 30_000, what: "history and pull requests to be read" });
      await t.rpc("linear.connect", { repo: t.repo, key: KEY });
      await t.until(async () => (await view(t)).teams.length === 2, { what: "the teams" });
      await t.rpc("linear.teams", { repo: t.repo, teams: ["t1"] });
      await read(t);
      await page.reload();
      await t.see(row(t, "ENG-41").getByRole("button", { name: "Bulk export of orders" }));
    });
    await t.step("The issue shows its Threadline side: the collected thread, its pull requests and the docs it touched", async () => {
      await t.tap(row(t, "ENG-41").getByRole("button", { name: "Bulk export of orders" }));
      await t.see(work().locator('[data-thread="issue:ENG-41"]'));
      await t.see(work().locator('[data-pr="14"]').getByText("Open"));
      await t.see(work().locator('[data-pr="12"]').getByText("Merged"));
      await t.see(work().getByRole("button", { name: "docs/orders.md" }));
      await shots(t, "issue-work");
    });
    await t.step("The thread shows the issue with its status in Linear, and leads back to it", async () => {
      await t.tap(work().locator('[data-thread="issue:ENG-41"]').getByRole("button"));
      const badge = page.locator('[data-issue-badge="ENG-41"]');
      await t.see(badge.getByText("In Progress"));
      await shots(t, "thread-issue-badge");
      await t.tap(badge);
      await t.see(page.getByRole("textbox", { name: "Title" }));
      await t.tap(page.getByRole("button", { name: "Status", exact: true }));
      await picker(t).fill("review");
      await page.keyboard.press("Enter");
      await t.until(() => linear.issue("ENG-41").state.id === "s-review", { what: "Linear to have the status" });
      await t.tap(work().locator('[data-thread="issue:ENG-41"]').getByRole("button"));
      await t.see(page.locator('[data-issue-badge="ENG-41"]').getByText("In Review"));
      await t.tap(page.locator('[data-issue-badge="ENG-41"]'));
    });
    await t.step("Post update… shows what would be posted; nothing is sent yet", async () => {
      const before = linear.world.comments.length;
      await t.tap(page.getByRole("button", { name: "Post update…" }));
      const dialog = page.getByRole("dialog", { name: "Post an update to ENG-41" });
      await t.see(dialog.getByText("Posted as a comment from you, for everyone on the issue. Nothing is sent until you press Post."));
      await t.see(dialog.getByText(/#14 Retry failed exports/));
      await t.see(dialog.getByText("retry a failed export"));
      await shots(t, "issue-post-update");
      if (linear.world.comments.length !== before || linear.asked("CommentCreate").length) throw new Error("something was posted before the click");
      await t.tap(dialog.getByRole("tab", { name: "Edit" }));
      const box = dialog.getByRole("textbox", { name: "Post update…" });
      await box.fill(`${await box.inputValue()}\n\nQA can start on the export tomorrow.`);
      await t.tap(dialog.getByRole("tab", { name: "Preview" }));
      await t.see(dialog.getByText("QA can start on the export tomorrow."));
      await page.keyboard.press("Escape");
      if (linear.asked("CommentCreate").length) throw new Error("closing the preview posted it");
    });
    await t.step("Post to ENG-41: one comment, as written", async () => {
      await t.tap(page.getByRole("button", { name: "Post update…" }));
      const dialog = page.getByRole("dialog", { name: "Post an update to ENG-41" });
      await t.tap(dialog.getByRole("button", { name: "Post to ENG-41" }));
      await t.until(() => linear.asked("CommentCreate").length === 1, { what: "the update in Linear" });
      const body = linear.world.comments.at(-1).body;
      if (!body.startsWith("**Update**") || !body.includes("[#14 Retry failed exports](https://github.com/acme/orders-api/pull/14) — Open") || !body.includes("- `docs/orders.md`")) throw new Error(body);
      await t.see(page.getByRole("region", { name: "Activity" }).getByText(/#14 Retry failed exports/));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(work().locator('[data-pr="14"]'));
      await t.theme("light");
    });
  },

  "Start work from an issue": async (t) => {
    const linear = servers.get(t.name);
    const page = t.page;
    await t.step("A repository with nothing set up: open an issue and press Start work", async () => {
      await connected(t, "pocket");
      await t.tap(page.getByRole("tab", { name: "All issues" }));
      await t.tap(row(t, "ABC-9").getByRole("button", { name: "Customer merge loses notes" }));
      await t.see("No work on this issue in Threadline yet.");
      await t.tap(page.getByRole("button", { name: "Start work" }));
      const dialog = page.getByRole("dialog", { name: "Start work on ABC-9" });
      const move = dialog.getByRole("checkbox", { name: "Move the issue to In Progress" });
      if (await move.isChecked()) throw new Error("moving the issue is ticked before the person chose it");
      if (!(await dialog.getByRole("checkbox", { name: "Assign it to me" }).isDisabled())) throw new Error("an issue already assigned to me offers to assign it");
      await shots(t, "issue-start-work");
    });
    await t.step("Tick Move the issue, Start: a feature with the issue as its spec, and Linear moved once", async () => {
      const dialog = page.getByRole("dialog", { name: "Start work on ABC-9" });
      await t.tap(dialog.getByRole("checkbox", { name: "Move the issue to In Progress" }));
      await t.tap(dialog.getByRole("button", { name: "Start", exact: true }));
      await t.see(page.locator('[data-issue-badge="ABC-9"]').getByText("In Progress"), 20_000);
      await t.until(() => linear.issue("ABC-9").state.id === "s-prog", { what: "Linear to have the move" });
      const features = await t.rpc("features.list", { repo: t.repo });
      const made = features.find((f) => f.issue?.key === "ABC-9");
      if (!made || made.issue.source !== "linear" || !made.title.includes("Customer merge loses notes")) throw new Error(JSON.stringify(features.map((f) => [f.id, f.title, f.issue])));
      if (linear.asked("IssueUpdate").length !== 1) throw new Error("Linear was changed more than once");
      await shots(t, "feature-issue-badge");
    });
    await t.step("The feature's issue badge opens the issue, which now offers Open feature", async () => {
      await t.tap(page.locator('[data-issue-badge="ABC-9"]'));
      await t.see(page.getByRole("region", { name: "In Threadline", exact: true }).locator("[data-feature]"));
      await t.see(page.getByRole("button", { name: "Open feature" }));
      if (await page.getByRole("button", { name: "Start work" }).count()) throw new Error("Start work is offered twice for one issue");
    });
    await t.step("New feature › From an issue opens on Linear, the tracker that is connected", async () => {
      await page.evaluate((repo) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "new", from: "issue" })), t.repo);
      await page.reload();
      const main = page.locator("main");
      await t.see(main.getByRole("tab", { name: "From an issue", selected: true }));
      await t.see(main.getByPlaceholder("Search your open issues"));
      if (await main.getByPlaceholder("Search open issues").count()) throw new Error("the issue list opened on GitHub");
      if (await main.getByRole("button", { name: "Disconnect" }).count()) throw new Error("the issue list offers to disconnect a tracker");
    });
  },

  "Status moves only when turned on": async (t) => {
    const linear = servers.get(t.name);
    const page = t.page;
    const sync = () => t.rpc("linear.sync", { repo: t.repo, force: true });
    const moves = () => linear.asked("IssueUpdate").length;
    /** Rewrites the stand-in GitHub's pull requests and has Threadline read them again. */
    const pulls = async (change, seen) => {
      const file = join(t.fakeDir, "gh.json");
      const script = JSON.parse(readFileSync(file, "utf8"));
      const list = script.replies.find((r) => r.args === "pr list --state all");
      list.stdout = JSON.stringify(change(JSON.parse(list.stdout)));
      writeFileSync(file, JSON.stringify(script, null, 2));
      await t.rpc("capture.collect", { repo: t.repo });
      await t.until(async () => seen((await t.rpc("threads.list", { repo: t.repo })).find((th) => th.issue_key === "ENG-43")), { timeout: 30_000, what: "the pull request to be read" });
    };
    await t.step("A backend with open and merged pull requests; Linear connected; nothing moves by itself", async () => {
      const repo = t.fixture("api");
      outsideHistory(t, repo);
      await t.open(repo, { name: "issues" });
      await collectWithHooks(t, { on: true, issue_pattern: "[A-Z][A-Z0-9]+-\\d+", backfill_days: 30 });
      await t.until(async () => {
        const v = await t.rpc("capture.get", { repo: t.repo });
        return !v.collecting && v.collected_ms;
      }, { timeout: 30_000, what: "history and pull requests to be read" });
      await t.rpc("linear.connect", { repo: t.repo, key: KEY });
      await t.until(async () => (await view(t)).teams.length === 2, { what: "the teams" });
      await t.rpc("linear.teams", { repo: t.repo, teams: ["t1"] });
      await read(t);
      await sync();
      await read(t);
      if (moves()) throw new Error("an issue was moved with nothing turned on");
      await page.reload();
      await t.see(page.getByRole("tab", { name: "My issues" }));
    });
    await t.step("⋯ → Automation…: both moves are off, and Linear's own GitHub integration is pointed out", async () => {
      await t.tap(page.getByRole("button", { name: "More" }));
      await t.tap(page.getByRole("menuitem", { name: "Automation…" }));
      const dialog = page.getByRole("dialog", { name: "Status moves Threadline makes by itself" });
      await t.see(dialog.getByText("Linear's own GitHub integration is connected to this workspace and may already move issues on pull requests."));
      const open = dialog.getByRole("checkbox", { name: "When a pull request opens for an issue, move it to In Review" });
      const merge = dialog.getByRole("checkbox", { name: "When its pull requests have merged, move it to Done" });
      if ((await open.isChecked()) || (await merge.isChecked())) throw new Error("a move is on before the person turned it on");
      await t.see(dialog.getByText("Threadline has not moved any issue yet."));
      await shots(t, "issues-automation");
    });
    await t.step("Turn both on: issues whose pull requests are already open or merged stay where they are", async () => {
      const dialog = page.getByRole("dialog", { name: "Status moves Threadline makes by itself" });
      await t.tap(dialog.getByRole("checkbox", { name: /When a pull request opens/ }));
      await t.tap(dialog.getByRole("checkbox", { name: /When its pull requests have merged/ }));
      await t.until(async () => {
        const auto = (await view(t)).auto.t1;
        return auto?.on_pr_open && auto?.on_merge;
      }, { what: "both moves to be on" });
      await sync();
      await sync();
      if (moves()) throw new Error("turning the moves on moved an issue whose pull request was already there");
      await t.tap(dialog.getByRole("button", { name: "Close" }));
      await t.tap(page.getByRole("tab", { name: "All issues" }));
    });
    await t.step("A pull request opens for ENG-43: it moves to In Review, once", async () => {
      await pulls((list) => [...list, { number: 15, title: "Retry failed exports automatically (ENG-43)", url: "https://github.com/acme/orders-api/pull/15", state: "OPEN", isDraft: false, body: "", headRefName: "mina/eng-43-auto-retry", createdAt: new Date().toISOString(), mergedAt: null, closedAt: null, updatedAt: new Date().toISOString() }], (th) => th?.prs.some((p) => p.number === 15 && p.state === "open"));
      await sync();
      await t.until(() => linear.issue("ENG-43").state.id === "s-review", { what: "ENG-43 to be In Review" });
      await sync();
      if (moves() !== 1) throw new Error(`Linear was changed ${moves()} times`);
      await t.see(page.getByRole("region", { name: "In Review", exact: true }).locator('[data-issue="ENG-43"]'), 20_000);
    });
    await t.step("A teammate moves it back to Todo: Threadline leaves it there", async () => {
      linear.teammate("ENG-43", { stateId: "s-todo" });
      await sync();
      await t.until(async () => (await view(t)).issues.find((i) => i.key === "ENG-43")?.state === "s-todo", { what: "the teammate's move to be read" });
      await sync();
      if (linear.issue("ENG-43").state.id !== "s-todo" || moves() !== 1) throw new Error("Threadline moved the issue again after a person moved it back");
    });
    await t.step("The pull request merges: ENG-43 moves to Done, and the sheet says what was moved and why", async () => {
      await pulls((list) => list.map((p) => (p.number === 15 ? { ...p, state: "MERGED", mergedAt: new Date().toISOString() } : p)), (th) => th?.prs.some((p) => p.number === 15 && p.state === "merged"));
      await sync();
      await t.until(() => linear.issue("ENG-43").state.id === "s-done", { what: "ENG-43 to be Done" });
      if (moves() !== 2) throw new Error(`Linear was changed ${moves()} times`);
      await t.tap(page.getByRole("button", { name: "More" }));
      await t.tap(page.getByRole("menuitem", { name: "Automation…" }));
      const recent = page.getByRole("region", { name: "Recent moves" });
      await t.see(recent.getByText("ENG-43 → Done"));
      await t.see(recent.getByText("pull requests merged"));
      await t.see(recent.getByText("ENG-43 → In Review"));
      await shots(t, "issues-automation-moves");
      await page.keyboard.press("Escape");
    });
    await t.step("The report groups the week's work by Linear's cycle", async () => {
      const settings = await t.rpc("report.settings", { repo: t.repo });
      await t.rpc("report.set", { repo: t.repo, settings: { ...settings, template: { ...settings.template, group_by: "cycle" } } });
      const day = (ms) => {
        const d = new Date(ms);
        return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}-${String(d.getDate()).padStart(2, "0")}`;
      };
      const report = await t.rpc("report.get", { repo: t.repo, from: day(Date.now() - 2 * 86400e3), to: day(Date.now()) });
      if (!/### Cycle 12\n\n- \*\*ENG-41 /.test(report.markdown) || !report.markdown.includes("### No cycle")) throw new Error(report.markdown);
    });
  },

  "Agents read and write issues with confirm": async (t) => {
    const linear = servers.get(t.name);
    const writes = () => linear.world.seen.filter((x) => ["IssueUpdate", "IssueCreate", "CommentCreate"].includes(x.op)).length;
    await t.step("threadline linear status, list and show read without writing", async () => {
      await connected(t, "pocket");
      const status = (await tl(t, "", ["linear", "status"])).out;
      if (!status.includes("Linear: connected to Acme as Ada Lovelace") || !status.includes("Teams here: Product (ABC)") || !status.includes("Status moves by Threadline: off")) throw new Error(status);
      const mine = (await tl(t, "", ["linear", "list", "--mine"])).out;
      if (!/ABC-1\s+In Progress\s+High\s+Ada Lovelace\s+Bulk export of orders/.test(mine) || mine.includes("ABC-3 ") || mine.includes("ABC-12")) throw new Error(mine);
      const found = JSON.parse((await tl(t, "", ["linear", "list", "refund", "--json"])).out);
      if ((found.result ?? found).issues.map((i) => i.key).sort().join() !== "ABC-10,ABC-11") throw new Error(JSON.stringify(found));
      const shown = (await tl(t, "", ["linear", "show", "abc-1"])).out;
      if (!shown.startsWith("# ABC-1 Bulk export of orders") || !shown.includes("- Status: In Progress") || !shown.includes("## Description") || !shown.includes("- Blocked by ABC-5 Slow order list above 10k rows") || !shown.includes("**Grace Hopper**:\n\nDo we cap the file size, or stream it?")) throw new Error(shown);
      if (writes()) throw new Error("reading wrote to Linear");
    });
    await t.step("update, comment and create say what they would do, and do it only with --confirm", async () => {
      const plan = (await tl(t, "", ["linear", "update", "ABC-2", "--state", "in review", "--priority", "high", "--assignee", "grace"])).out;
      if (!plan.includes("Would change ABC-2") || !plan.includes("status: Todo → In Review") || !plan.includes("priority: Urgent → High") || !plan.includes("assignee: Ada Lovelace → Grace Hopper") || !plan.includes("Nothing was changed in Linear. Run it again with --confirm to do it.")) throw new Error(plan);
      const note = (await tl(t, "", ["linear", "comment", "ABC-2", "Fixed in #42; ready for QA."])).out;
      if (!note.includes("Would comment on ABC-2") || !note.includes("Fixed in #42; ready for QA.")) throw new Error(note);
      const draft = (await tl(t, "", ["linear", "create", "Export as XLSX", "--priority", "low", "--labels", "feature"])).out;
      if (!draft.includes("Would create in ABC: Export as XLSX") || !draft.includes("priority: low")) throw new Error(draft);
      if (writes()) throw new Error("a command wrote to Linear without --confirm");
      const wrong = await tl(t, "", ["linear", "update", "ABC-2", "--state", "Blocked", "--confirm"], { fails: true });
      if (wrong.code === 0 || !`${wrong.out}${wrong.err}`.includes('ABC has no status "Blocked"') || writes()) throw new Error(JSON.stringify(wrong));
      await tl(t, "", ["linear", "update", "ABC-2", "--state", "in review", "--confirm"]);
      await tl(t, "", ["linear", "comment", "ABC-2", "Fixed in #42; ready for QA.", "--confirm"]);
      const made = (await tl(t, "", ["linear", "create", "Export as XLSX", "--priority", "low", "--labels", "feature", "--confirm"])).out;
      if (!made.includes("Created ABC-17 Export as XLSX")) throw new Error(made);
      const two = linear.issue("ABC-2");
      if (two.state.id !== "s-review" || !linear.world.comments.some((c) => c.issue === two.id && c.body === "Fixed in #42; ready for QA.") || linear.issue("ABC-17")?.priority !== 4 || !linear.issue("ABC-17").labelIds.includes("l-feat") || writes() !== 3) throw new Error(`writes: ${writes()}`);
    });
    await t.step("An agent over MCP reads freely and writes only with confirm: true", async () => {
      const m = await mcp(t);
      try {
        const tools = (await m.request("tools/list")).tools;
        const linearTools = tools.filter((x) => x.name.startsWith("linear_"));
        if (linearTools.map((x) => x.name).sort().join() !== "linear_comment,linear_create,linear_issue,linear_issues,linear_update") throw new Error(linearTools.map((x) => x.name).join());
        if (!linearTools.filter((x) => x.name === "linear_issues" || x.name === "linear_issue").every((x) => x.annotations?.readOnlyHint === true)) throw new Error("a read tool isn't marked read-only");
        const before = writes();
        const list = await m.tool("linear_issues", { repo: t.repo, state: "In Review" });
        if (!list.content[0].text.includes("ABC-2 ")) throw new Error(list.content[0].text);
        const issue = await m.tool("linear_issue", { repo: t.repo, key: "ABC-2" });
        if (!issue.content[0].text.includes("Fixed in #42; ready for QA.")) throw new Error(issue.content[0].text);
        const plan = await m.tool("linear_update", { repo: t.repo, key: "ABC-2", state: "Done" });
        if (!plan.content[0].text.includes("status: In Review → Done") || !plan.content[0].text.includes("confirm: true") || plan.structuredContent?.updated !== false) throw new Error(JSON.stringify(plan));
        const say = await m.tool("linear_comment", { repo: t.repo, key: "ABC-2", body: "Merged; closing." });
        if (say.structuredContent?.posted !== false) throw new Error(JSON.stringify(say));
        if (writes() !== before) throw new Error("an MCP tool wrote to Linear without confirm: true");
        await m.tool("linear_update", { repo: t.repo, key: "ABC-2", state: "Done", confirm: true });
        await m.tool("linear_comment", { repo: t.repo, key: "ABC-2", body: "Merged; closing.", confirm: true });
        if (linear.issue("ABC-2").state.id !== "s-done" || !linear.world.comments.some((c) => c.body === "Merged; closing.") || writes() !== before + 2) throw new Error(`writes: ${writes() - before}`);
      } finally {
        m.close();
      }
    });
    await t.step("The Issues screen shows what the agent did", async () => {
      await t.rpc("linear.sync", { repo: t.repo, force: true });
      await t.tap(t.page.getByRole("tab", { name: "All issues" }));
      await t.see(group(t, "Done").locator('[data-issue="ABC-2"]'), 20_000);
      await t.see(row(t, "ABC-17").getByRole("button", { name: "Export as XLSX" }));
    });
  },
};
