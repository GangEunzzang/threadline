import { costlyFeature } from "../lib/costs.mjs";
import { buildRule, NESTED_SPEC, shot } from "../lib/doneWhen.mjs";
import { showcase, snap, snapHere } from "../lib/showcase.mjs";

const SCREENS = "A feature shows its screens before and after";
const CART = `export function total(items) {
  return items.reduce((sum, item) => sum + item.price * item.qty, 0);
}

export function count(items) {
  return items.reduce((n, item) => n + item.qty, 0);
}

export function remove(items, index) {
  return items.filter((_, i) => i !== index);
}
`;
const BUILD = { mode: "edit", match: "Build", edits: { "src/cart.js": CART, "src/RemoveButton.js": "export const label = 'Remove';\n" }, text: "Added remove() and a Remove button." };

async function built(t) {
  t.scenario([BUILD, { mode: "edit", match: "Comment", edits: { "src/RemoveButton.js": "export const label = 'Remove item';\n" }, text: "Renamed the label." }]);
  const f = await t.feature("Let customers remove an item\nA remove button on each cart line.", { message: "Build it" });
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("tab", { name: /Build/ }));
  await t.see(t.page.getByRole("tablist", { name: "Progress, changes or commit" }));
  await t.tap(t.page.getByRole("tab", { name: /^Changes/ }));
  return f;
}

export default {
  "See what the build cost": async (t) => {
    let f;
    await t.step("A sparse repository with three runs: Claude Code, a failed Codex run and a Codex retry", async () => {
      await t.open(t.fixture("pocket"));
      f = await costlyFeature(t);
    });
    const footer = () => t.page.locator("footer[aria-label='Usage']");
    await t.step("Build tab footer adds them up", async () => {
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(footer().getByText("3 runs"));
      await t.see(footer().getByText("1 retry"));
      await t.see(footer().getByText("70k in · 4.3k out"));
      await t.see(footer().getByText("$0.84"));
      const box = await footer().boundingBox();
      if (!box || box.height > 44) throw new Error(`the usage line is ${Math.round(box?.height ?? 0)}px tall while folded`);
    });
    await t.step("Details list each run with its agent, time, tokens and cost", async () => {
      await t.tap(footer().getByRole("button", { name: "Details" }));
      await t.see(footer().getByText("2 runs have no cost: Codex didn’t name its model, so the cost can’t be estimated. The run ended before Codex reported tokens."));
      const runs = footer().locator("li");
      await t.until(async () => (await runs.count()) === 3, { what: "three runs" });
      await t.see(runs.nth(0).getByText("Run 3"));
      await t.see(runs.nth(0).getByText("Retry"));
      await t.see(runs.nth(0).getByText("18k in · 900 out"));
      await t.see(runs.nth(1).getByText("No token data"));
      await t.see(runs.nth(2).getByText("Claude Code"));
      await t.see(runs.nth(2).getByText("$0.84"));
      await footer().scrollIntoViewIfNeeded();
      const cut = await footer().evaluate((el) => {
        const edge = el.getBoundingClientRect().right;
        return [...el.querySelectorAll("li > span")].filter((c) => c.scrollWidth > c.clientWidth + 1 || c.getBoundingClientRect().right > edge + 1).map((c) => c.textContent);
      });
      if (cut.length) throw new Error(`cut off in the runs table: ${cut.join(" | ")}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(footer().getByText("3 runs"));
      await t.tap(footer().getByRole("button", { name: "Details" }));
      await t.see(footer().getByText("Run 3"));
    });
  },
  [SCREENS]: async (t) => {
    let made;
    await t.step("A feature that changes the cart and checkout, run before and after", async () => {
      made = await showcase(t);
    });
    const open = async () => {
      await t.goFeature(made.ship.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Screens this changed" }).or(t.page.getByText("Screen checks", { exact: true })).first();
      await t.see(panel, 15_000);
      await panel.scrollIntoViewIfNeeded();
    };
    if (process.env.MAP_SHOTS) await t.step("Screenshots", () => snap(t, "feature-screens", open));
    await t.step("Each screen it changes shows before and after", async () => {
      await open();
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      const cart = panel.getByRole("listitem", { name: "Cart" });
      await t.see(cart.getByRole("img", { name: "Before" }));
      await t.see(cart.getByRole("img", { name: "After" }));
      await t.see(panel.getByRole("listitem", { name: "Checkout" }));
    });
    await t.step("The journeys it adds or changes, with their latest result", async () => {
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      const cart = panel.getByRole("listitem", { name: "Cart" });
      await t.see(cart.getByText("Free shipping", { exact: true }));
      await t.see(cart.getByText("Added", { exact: true }));
      await t.see(cart.getByText("2/2", { exact: true }).first());
      const checkout = panel.getByRole("listitem", { name: "Checkout" });
      await t.see(checkout.getByText("Updated", { exact: true }));
      await t.see(checkout.getByText("4/4", { exact: true }).first());
    });
    await t.step("Show on map opens that screen on the Map", async () => {
      await t.tap(t.page.getByRole("region", { name: "Screens this changed" }).getByRole("listitem", { name: "Checkout" }).getByRole("button", { name: "Show on map" }));
      const panel = t.page.getByRole("region", { name: "Checkout" });
      await t.see(panel.getByText("Features that changed it"), 15_000);
      await t.see(panel.getByRole("button", { name: /FEAT-1/ }));
    });
    await t.step("A feature built is captured on its own", async () => {
      await t.goFeature(made.heart.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      await t.see(panel.getByText("1 screen looks the same: Products"), 30_000);
      await t.see(t.page.getByText(/Screen check passed · Products/));
    });
    await t.step("With captures off, a new build offers to turn them back on", async () => {
      const setup = await t.rpc("repo.setup", { repo: t.repo });
      await t.rpc("config.save", { repo: t.repo, config: { ...setup.config, auto_runs: false } });
      t.scenario([{ mode: "edit", match: "Sale badge", edits: { "src/products.js": "export const screen = \"Products\";\nexport const sale = true;\n" }, text: "A sale badge on products." }]);
      const sale = await t.feature("Sale badge on products\nShow a badge on discounted products.");
      await t.goFeature(sale.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      const products = panel.getByRole("listitem", { name: "Products" });
      await t.see(products.getByText("Not run in this feature yet"), 15_000);
      await t.see(panel.getByText("Captures after builds are off"));
      await panel.scrollIntoViewIfNeeded();
      made.sale = sale;
    });
    await t.step("The off card in dark mode", async () => {
      await t.theme("dark");
      await t.goFeature(made.sale.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(t.page.getByRole("region", { name: "Screens this changed" }).getByText("Captures after builds are off"), 15_000);
    });
    await t.step("Turn on hides the card", async () => {
      const sale = made.sale;
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      await t.tap(panel.getByRole("button", { name: "Turn on" }));
      await t.until(async () => (await t.rpc("qa.screens", { repo: t.repo, id: sale.id })).auto_runs, { what: "captures back on" });
      await panel.getByText("Captures after builds are off").waitFor({ state: "detached", timeout: 10_000 });
    });
    await t.step("Dark and Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.goFeature(made.ship.id);
      await t.tap(t.page.getByRole("tab", { name: /빌드/ }));
      await t.see(t.page.getByRole("region", { name: "바꾼 화면" }), 15_000);
      await t.see(t.page.getByText("추가", { exact: true }).first());
    });
  },

  "Review the diff": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open the Build tab of a built feature", async () => {
      f = await built(t);
      await t.see("2 files");
    });
    await t.step("Both files are listed", async () => {
      await t.see(t.page.getByText("cart.js", { exact: true }).first());
      await t.see(t.page.getByText("RemoveButton.js", { exact: true }).first());
      await t.see(t.page.getByText("export function remove(items, index) {").first());
    });
    await t.step("Switch to the split view", async () => {
      await t.tap(t.page.getByRole("button", { name: "Split", exact: true }).or(t.page.getByRole("radio", { name: "Split" })).first());
      await t.see(t.page.getByText("export function remove(items, index) {").first());
    });
    await t.step("Mark a file viewed", async () => {
      await t.tap(t.page.getByRole("checkbox", { name: /Viewed .*cart\.js/ }).first());
      await t.see("1 of 2 viewed");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.tap(t.page.getByRole("tab", { name: /^Changes/ }));
      await t.see("1 of 2 viewed");
    });
    if (!f) throw new Error("no feature");
  },

  "Comment on a line and send it": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open the Build tab of a built feature", async () => {
      f = await built(t);
    });
    await t.step("Comment on a line", async () => {
      const line = t.page.getByText("export const label = 'Remove';").first();
      await line.hover();
      await t.tap(t.page.getByRole("button", { name: /^Comment on line 1/ }).first());
      await t.page.getByPlaceholder("What should the agent change here?").fill("Say Remove item instead");
      await t.tap(t.page.getByRole("button", { name: "Add comment" }));
      await t.see("1 comment on the diff, not sent yet");
    });
    await t.step("Send it to the agent", async () => {
      await t.tap(t.page.getByRole("button", { name: "Send to the agent" }));
      await t.see("Renamed the label.", 20_000);
      const call = t.calls("claude").at(-1);
      if (!call.prompt.includes("Say Remove item instead")) throw new Error(`the comment did not reach the agent: ${call.prompt.slice(0, 200)}`);
    });
  },

  "Commit with a drafted message": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open the Commit view of a built feature", async () => {
      f = await built(t);
      await t.tap(t.page.getByRole("tab", { name: /^Commit/ }));
      await t.see(t.page.getByRole("button", { name: "Stage all" }).first());
    });
    await t.step("Stage all", async () => {
      await t.tap(t.page.getByRole("button", { name: "Stage all" }).first());
      await t.until(async () => (await t.page.getByRole("checkbox", { checked: true }).count()) >= 2, { what: "both files staged" });
    });
    await t.step("Write the message for me", async () => {
      await t.tap(t.page.getByRole("button", { name: "Write it for me" }));
      const box = t.page.getByPlaceholder("What this commit does");
      await t.until(async () => (await box.inputValue()).trim().length > 0, { what: "a drafted message" });
    });
    await t.step("Commit", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Commit 2 files$/ }));
      await t.see(t.page.getByText(/^Committed [0-9a-f]{7}/).first(), 10_000);
      const status = await t.rpc("commit.status", { repo: t.repo, id: f.id });
      if (status.files.length) throw new Error(`${status.files.length} files left uncommitted`);
    });
    await t.step("Nothing left to commit, in Korean", async () => {
      await t.lang("ko");
      await t.tap(t.page.getByRole("tab", { name: /빌드/ }));
      await t.tap(t.page.getByRole("tab", { name: /^커밋/ }));
      await t.see("커밋할 변경이 없어요");
      let english = [];
      await t.until(
        async () => {
          const stages = await t.page.getByRole("tablist").first().innerText();
          english = ["files changed", "Approved", "Skipped", "Waiting", "Run checks"].filter((w) => stages.includes(w));
          return english.length === 0;
        },
        { timeout: 5_000, what: "the stage notes to turn Korean" },
      ).catch(() => {
        throw new Error(`stage notes still in English after switching to Korean: ${english.join(", ")}`);
      });
    });
  },

  "The commit message and the report tell what changed": async (t) => {
    const commits = ["feat: export orders as CSV", "fix: round order totals", "refactor: move the tax table", "docs: describe the export"].map((message, i) => ({ message, files: { [`docs/notes-${i}.md`]: `${message}\n` } }));
    const TABLE = "Every test passed, and no code was changed.\n\n| Run | Scope | Result |\n|---|---|---|\n| pytest | orders | 42 passed |\n";
    let f;
    await t.step("A backend change of three files, then a run that only ran the tests", async () => {
      await t.open(t.fixture("api", { commits }));
      t.scenario([
        { mode: "edit", match: "Rerun the whole suite", edits: null, text: TABLE, result: TABLE },
        {
          mode: "edit",
          match: "Build",
          edits: { "app/orders/totals.py": "def total(lines):\n    return sum(l.price * l.qty for l in lines)\n", "app/orders/tax.py": "def tax(amount):\n    return round(amount * 0.1, 2)\n", "app/orders/__init__.py": "from .totals import total\nfrom .tax import tax\n" },
          text: "Moved them.",
          result: "Moved the order helpers into totals.py and tax.py.",
        },
      ]);
      f = await t.feature("Split the order helpers into modules\nThe order helpers sit in one long file that nobody can find their way around.\n\n## Done when\n- Totals and tax each have a module\n");
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Rerun the whole suite", agent: null, allow_commands: null, attachments: [] });
      await t.idle(f.id);
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.tap(t.page.getByRole("tab", { name: /^Commit/ }));
    });
    const box = () => t.page.getByPlaceholder("What this commit does");
    await t.step("Write it for me follows the repository's commit style and the diff", async () => {
      await t.tap(t.page.getByRole("button", { name: "Stage all" }).first());
      await t.until(async () => (await t.page.getByRole("checkbox", { checked: true }).count()) >= 3, { what: "three files staged" });
      await t.tap(t.page.getByRole("button", { name: "Write it for me" }));
      await t.until(async () => (await box().inputValue()).trim().length > 0, { what: "a drafted message" });
      await snapHere(t, "commit-message");
      const message = await box().inputValue();
      const [subject, ...body] = message.split("\n");
      if (subject !== "refactor: split the order helpers into modules") throw new Error(`subject: ${subject}`);
      const rest = body.join("\n");
      if (!rest.includes("The order helpers sit in one long file") || !rest.includes("3 files changed (2 added, 1 modified) in app/orders")) throw new Error(`body:\n${rest}`);
      if (/\||no code was changed|passed/.test(message)) throw new Error(`the last reply reached the commit message:\n${message}`);
    });
    await t.step("The report says what the build did, with its three files", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.tap(t.page.getByRole("button", { name: "Write a report" }));
      await t.see(t.page.getByRole("article", { name: "Report" }).getByText(/3 files in app\/orders/));
      await snapHere(t, "report-sentence");
      const day = (ms) => new Date(ms - new Date(ms).getTimezoneOffset() * 60_000).toISOString().slice(0, 10);
      const report = await t.rpc("report.get", { repo: t.repo, from: day(Date.now() - 86_400_000), to: day(Date.now()) });
      const item = [...report.done, ...report.doing].find((i) => i.key === f.id);
      if (!item) throw new Error(`the feature isn't in the report: ${report.markdown}`);
      if (item.summary !== "Moved the order helpers into totals.py and tax.py. 3 files in app/orders.") throw new Error(`summary: ${item.summary}`);
    });
  },

  "Follow the build's progress": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature the agent built step by step", async () => {
      t.scenario([
        {
          mode: "edit",
          match: "Build",
          step_ms: 150,
          plan: ["Read the cart", "Add remove()", "Run the checks"],
          plan_done: ["completed", "completed", "in_progress"],
          tools: [{ name: "Read", target: "src/cart.js", first: true }, { name: "Bash", target: "npm test" }],
          edits: BUILD.edits,
          text: "Added remove().",
          result: 'Added remove().\n```criteria\n[{"criterion":"Each line has a Remove button","status":"done"},{"criterion":"The total updates","status":"partial","note":"Only on reload"}]\n```',
        },
      ]);
      f = await t.feature("Let customers remove an item\n\n## Done when\n- Each line has a Remove button\n- The total updates\n");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(t.page.getByRole("tab", { name: "Progress", selected: true }));
    });
    await t.step("Steps, plan, done-when and files", async () => {
      await t.see(/Claude Code · built in/);
      await t.see(t.page.getByText("src/cart.js", { exact: true }).first());
      await t.see(t.page.getByText("2 of 3", { exact: true }));
      await t.see(t.page.getByText("1 of 2 met"));
      await t.see(t.page.getByText("RemoveButton.js", { exact: true }));
      await t.see(t.page.getByText("Changed files"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(t.page.getByText("Changed files"));
    });
  },

  "The build tab gives the stage to what was built": async (t) => {
    await t.open(t.fixture("pocket"));
    const stage = () => t.page.getByRole("tabpanel");
    const build = () => t.tap(t.page.getByRole("tab", { name: /Build/ }));
    let f;
    await t.step("Before any build there is one card, no empty steps and no usage line", async () => {
      t.scenario([{ mode: "plan", match: "Draft the spec", text: "The request is clear.", cost: 0.4 }, { mode: "edit", edits: Object.fromEntries(Array.from({ length: 18 }, (_, i) => [`mobile/screens/budget/Row${i}.tsx`, `export const row${i} = ${i};\n`])), tools: Array.from({ length: 9 }, (_, i) => ({ name: "Read", target: `mobile/screens/budget/Row${i}.tsx`, first: true })), text: "Built the rows." }]);
      f = await t.rpc("feature.create", { repo: t.repo, description: "Budget rows" });
      await t.rpc("spec.draft", { repo: t.repo, id: f.id });
      await t.idle(f.id);
      await t.goFeature(f.id);
      await build();
      await t.see("Nothing is built yet");
      if (await stage().getByText("Steps", { exact: true }).count()) throw new Error("an empty Steps card shows before any build");
      if (await t.page.locator("footer[aria-label='Usage']").count()) throw new Error("the usage line counts the spec draft under Build");
    });
    await t.step("After a build the whole tab scrolls as one", async () => {
      await t.rpc("spec.approve", { repo: t.repo, id: f.id });
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
      await t.idle(f.id);
      await t.goFeature(f.id);
      await build();
      await t.see(/Claude Code · built in/);
      await t.see(stage().getByRole("button", { name: /Show all \d+ steps/ }));
      await t.see(stage().getByRole("button", { name: "Show all 18 files" }));
      const inner = await stage().evaluate((el) => [...el.querySelectorAll("*")].filter((c) => /auto|scroll/.test(getComputedStyle(c).overflowY) && c.scrollHeight > c.clientHeight + 4).length);
      if (inner) throw new Error(`${inner} scrolling areas inside the stage's own scroll`);
      await stage().evaluate((el) => el.scrollTo(0, el.scrollHeight));
      const card = await t.page.getByText("Next step", { exact: true }).boundingBox();
      const top = (await stage().boundingBox()).y;
      if (card && card.y + card.height > top) throw new Error("the Next step card stays pinned above the build");
      await stage().evaluate((el) => el.scrollTo(0, 0));
    });
    await t.step("A file's row opens the diff, which takes the stage with one line above it", async () => {
      await t.tap(stage().getByRole("button", { name: /Row11\.tsx/ }));
      await t.see(t.page.getByRole("tab", { name: /^Changes/, selected: true }));
      const diff = await t.page.getByRole("navigation", { name: "Changed files" }).boundingBox();
      const box = await stage().boundingBox();
      if (!diff || diff.height < box.height * 0.7) throw new Error(`the diff area is ${Math.round(diff?.height ?? 0)}px of a ${Math.round(box.height)}px stage`);
      await t.see(stage().getByRole("status").getByText("Run checks on the changes"));
      if (await t.page.getByText("Next step", { exact: true }).count()) throw new Error("the Next step card is pinned above the diff");
    });
    await t.step("Commit: the message is right under the branch, the files after it", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^Commit/ }));
      const message = await t.page.locator("#commit-message").boundingBox();
      const first = await stage().getByRole("checkbox").first().boundingBox();
      if (!message || !first || message.y > first.y) throw new Error("the commit message is under the file list");
      if (await t.page.getByRole("switch", { name: "Amend the last commit" }).count()) throw new Error("amend is offered with no commit to amend");
    });
    await t.step("Korean, Solarized dark", async () => {
      await t.lang("ko");
      await t.theme("solarized-dark");
      await t.tap(t.page.getByRole("tab", { name: /빌드/ }));
      await t.see("변경 내용 보기");
      await t.see(t.page.locator("footer[aria-label='사용량']").getByText("실행 2건"));
    });
  },

  "Done when counts its top-level items everywhere": async (t) => {
    await t.open(t.fixture("api"));
    let f;
    const panel = () => t.page.getByRole("region", { name: "Done when" });
    await t.step("An agent builds a spec with nested done-when bullets and reports on its three items", async () => {
      t.scenario([buildRule("done")]);
      f = await t.feature(NESTED_SPEC);
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(/Claude Code · built in/);
      await shot(t, "progress-light");
      await t.see(panel().getByText("3 of 3 met"));
      if ((await panel().getByRole("listitem").count()) !== 3) throw new Error(`${await panel().getByRole("listitem").count()} done-when rows, not 3`);
    });
    await t.step("Each item keeps its sub-bullets and its own evidence", async () => {
      const second = panel().getByRole("listitem").nth(1);
      if (!(await second.getByText("status and date range reach the query").evaluate((el) => !!el.closest("[data-quoted]")))) throw new Error("the agent's evidence isn't marked as quoted");
      const said = await second.innerText();
      for (const part of ["The export respects the active filters", "Status filter", "Date range", "status and date range reach the query"]) {
        if (!said.includes(part)) throw new Error(`the second item reads "${said}"`);
      }
    });
    await t.step("The chat says the same count", async () => {
      await t.see(t.page.getByRole("region", { name: "Chat with the agent" }).getByText("3 of 3 done-when items met"));
      const view = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (view.done_when.total !== 3 || view.done_when.met !== 3 || view.criteria.length !== 3) throw new Error(JSON.stringify(view.done_when));
    });
    await t.step("On Changes the diff has the stage to itself", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^Changes/ }));
      await shot(t, "changes-light");
      if (await panel().count()) throw new Error("the done-when list sits above the diff");
      const diff = await t.page.getByRole("navigation", { name: "Changed files" }).boundingBox();
      const stage = await t.page.getByRole("tabpanel").boundingBox();
      if (!diff || !stage || diff.height < stage.height * 0.7) throw new Error(`the diff area is ${Math.round(diff?.height ?? 0)}px of a ${Math.round(stage?.height ?? 0)}px stage`);
      await t.tap(t.page.getByRole("tab", { name: "Progress" }));
    });
    await t.step("Ship's gate agrees and says ready", async () => {
      await t.tap(t.page.getByRole("tab", { name: /Checks/ }));
      await t.tap(t.page.getByRole("button", { name: "Mark as verified" }));
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      await shot(t, "ship-light");
      const gate = t.page.getByRole("region", { name: "Before you merge" }).getByRole("listitem").filter({ hasText: "Every done-when item met" });
      await t.see(gate.getByText("3 of 3"));
      await t.see(gate.getByLabel("Done", { exact: true }));
      await t.see(t.page.getByRole("tab", { name: /Ship/ }).getByText("Ready to ship"));
    });
    await t.step("Runs quotes what the agent said, without the block it wrote for Threadline", async () => {
      await t.more("Runs");
      const runs = t.page.getByRole("region", { name: "Runs" });
      await t.see(runs.getByText("Claude Code said"));
      await t.see(runs.getByRole("columnheader", { name: "Scope" }));
      const said = await runs.innerText();
      for (const raw of ["```", "criteria", '"status"', "| Run |"]) if (said.includes(raw)) throw new Error(`the run's answer shows ${raw}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(panel().getByText("3 of 3 met"));
      await shot(t, "progress-dark");
      await t.tap(t.page.getByRole("tab", { name: /^Changes/ }));
      await t.see(t.page.getByRole("navigation", { name: "Changed files" }));
      await shot(t, "changes-dark");
      await t.theme("light");
    });
  },

  "An unmet done-when item keeps Ship from saying ready": async (t) => {
    await t.open(t.fixture("api"));
    let f;
    await t.step("The agent reports two of three items met", async () => {
      t.scenario([buildRule("todo")]);
      f = await t.feature(NESTED_SPEC);
      await t.goFeature(f.id);
      await t.see(t.page.getByRole("region", { name: "Chat with the agent" }).getByText("2 of 3 done-when items met"));
    });
    await t.step("Checks are verified by hand", async () => {
      await t.tap(t.page.getByRole("tab", { name: /Checks/ }));
      await t.tap(t.page.getByRole("button", { name: "Mark as verified" }));
    });
    await t.step("Ship names what is left instead of Ready to ship", async () => {
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      await shot(t, "ship-unmet-light");
      const gate = t.page.getByRole("region", { name: "Before you merge" }).getByRole("listitem").filter({ hasText: "Every done-when item met" });
      await t.see(gate.getByText("2 of 3"));
      await t.see(gate.getByLabel("Not done", { exact: true }));
      await t.see(t.page.getByRole("tab", { name: /Ship/ }).getByText("2 of 3 done-when items met"));
      if (await t.page.getByText("Ready to ship").count()) throw new Error("Ready to ship shows beside a red gate");
      await t.see(t.page.getByRole("button", { name: "Merge into main" }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      await t.see(t.page.getByRole("region", { name: "Before you merge" }));
      await shot(t, "ship-unmet-dark");
    });
  },

  "Commit everything in one click": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Open the Commit view with nothing staged", async () => {
      f = await built(t);
      await t.tap(t.page.getByRole("tab", { name: /^Commit/ }));
      await t.see(t.page.getByRole("button", { name: "Commit all 2 files" }));
    });
    await t.step("Commit with an empty message", async () => {
      await t.tap(t.page.getByRole("button", { name: "Commit all 2 files" }));
      await t.see(t.page.getByText(/^Committed [0-9a-f]{7}/).first(), 10_000);
      const status = await t.rpc("commit.status", { repo: t.repo, id: f.id });
      if (status.files.length) throw new Error(`${status.files.length} files left uncommitted`);
      if (!status.head?.subject) throw new Error("the commit has no message");
    });
  },

  "Design drafts count beside the code": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A build that changed one file, with two design drafts in the folder", async () => {
      t.scenario([{ mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n", "threadline/designs/cart-count/v1/A.html": "<p>A</p>\n", "threadline/designs/cart-count/v1/B.html": "<p>B</p>\n" }, text: "Built it." }]);
      f = await t.feature("Show the cart count in the header\n\n## Done when\n- The header shows the count");
      await t.goFeature(f.id);
      await t.see("Built it.");
    });
    await t.step("The Build step names both, adding up to the Changes count", async () => {
      await t.see(t.page.getByText("1 file changed + 2 design drafts").first());
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(t.page.getByRole("tab", { name: /^Changes\s*3$/ }));
    });
    await t.step("In Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(t.page.getByText("파일 1개를 바꿨어요 + 디자인 시안 2개").first());
    });
  },
};
