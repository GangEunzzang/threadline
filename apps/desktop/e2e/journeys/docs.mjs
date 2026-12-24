import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "../lib/repo.mjs";
import { richShop } from "../lib/rich.mjs";
import { execFile } from "node:child_process";
import { BIN, mcp } from "../lib/cli.mjs";
import { BIG, bigDatabaseFiles, bigRepoFiles } from "../lib/bigrepo.mjs";
import { linesOf, READING, readingFiles } from "../lib/readingDocs.mjs";

/** A hand-written doc as long as the longest generated ones: an index table of every section, then a section each with a table and a code block. */
function longDoc(sections) {
  const rows = Array.from({ length: sections }, (_, i) => `| [Section ${i + 1}](#section-${i + 1}) | \`GET /items/${i + 1}\` | Reads item ${i + 1} and what belongs to it |`).join("\n");
  const body = Array.from({ length: sections }, (_, i) => `## Section ${i + 1}\n\nWhat item ${i + 1} is for, and \`app/items/service_${i + 1}.py\` where it lives.\n\n| Name | Type | Notes |\n|---|---|---|\n| \`id\` | \`int\` | The item |\n| \`status\` | \`str\` | Active unless archived |\n\n\`\`\`sh\ncurl \"$BASE_URL/items/${i + 1}\"\n\`\`\`\n`).join("\n");
  return `# Every item, in one long page\n\n${sections} sections.\n\n| Section | Endpoint | Summary |\n|---|---|---|\n${rows}\n\n${body}`;
}

/**
 * Watches the page's main thread while `act` runs: the longest stretch it could not run a timer, in milliseconds.
 * A blocked thread is what a frozen window is, and this reads the same in Chromium and WebKit.
 */
async function longestStall(page, act) {
  await page.evaluate(() => {
    const w = window;
    w.__stall = { max: 0, last: performance.now() };
    w.__stallTimer = setInterval(() => {
      const now = performance.now();
      w.__stall.max = Math.max(w.__stall.max, now - w.__stall.last - 10);
      w.__stall.last = now;
    }, 10);
  });
  await act();
  return page.evaluate(() => (clearInterval(window.__stallTimer), Math.round(window.__stall.max)));
}

/** One group of 120 endpoints with long paths and long summaries, the shape that used to push the summary column off the page. */
function wideGroup() {
  const lines = ["from fastapi import APIRouter", "", 'router = APIRouter(prefix="/ledger-entries", tags=["ledger_entries"])', ""];
  for (let i = 1; i <= 120; i++) {
    const method = ["get", "post", "put", "patch", "delete"][i % 5];
    lines.push("", `@router.${method}("/settlement-periods/{period_id}/adjustments/{adjustment_id}/approval-steps/step-${i}")`, `def approval_step_${i}(period_id: int, adjustment_id: int) -> dict:`, `    """정산 기간의 조정 내역 ${i}번째 승인 단계를 확인하고, 담당자에게 알림을 보낸 뒤 변경 이력을 남깁니다."""`, `    return {"step": ${i}}`, "");
  }
  return lines.join("\n");
}

// why: the harness serves an unminified development build on shared CI runners, where the same work takes several times longer than in the app; the page this guards used to block for seconds.
const STALL_BUDGET_MS = 400;

const docsBlock = (changes) => "One doc describes the cart total.\n\n```docs\n" + JSON.stringify(changes) + "\n```";

export default {
  "Read a doc": async (t) => {
    await t.open(t.fixture(), { name: "docs" });
    await t.step("The docs are listed", async () => {
      await t.see(t.page.getByRole("region", { name: "Unsorted" }).getByRole("button", { name: "Checkout", exact: true }));
      await t.see(t.page.getByRole("region", { name: "Guides" }).getByRole("button", { name: "Shop", exact: true }));
    });
    await t.step("Sample apps under test folders stay out", async () => {
      for (const dir of ["e2e/fixtures/demo", "src/__tests__"]) {
        mkdirSync(join(t.repo, dir), { recursive: true });
        writeFileSync(join(t.repo, dir, "README.md"), "# Demo sample app\n");
      }
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: "Checkout", exact: true }));
      if (await t.page.getByRole("button", { name: "Demo sample app" }).count()) throw new Error("a test fixture's README is listed");
    });
    await t.step("Open checkout.md", async () => {
      await t.tap(t.page.getByRole("button", { name: "Checkout", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Checkout" }));
      await t.see("Each line is price times quantity.");
    });
    await t.step("Its type shows beside it", async () => {
      const about = t.page.getByRole("complementary", { name: "About this doc" });
      await t.see(about.getByRole("button", { name: "Change type" }));
      await t.see(about.getByText("Not linked to a screen"));
    });
    await t.step("Folders lists them by where they live", async () => {
      await t.tap(t.page.getByRole("tab", { name: "Folders" }));
      await t.see(t.page.getByRole("button", { name: "docs", exact: true }));
      await t.tap(t.page.getByRole("tab", { name: "Type" }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Checkout" }));
    });
  },

  "Search the docs": async (t) => {
    await t.open(t.fixture(), { name: "docs" });
    await t.step("Search for quantity", async () => {
      const box = t.page.getByLabel("Search titles and text");
      await box.fill("quantity");
      await t.see(t.page.getByText("docs/checkout.md:5").first());
      await t.see("Each line is price times quantity.");
    });
    await t.step("Nothing matches", async () => {
      await t.page.getByLabel("Search titles and text").fill("zebra");
      await t.see("Nothing matches “zebra”.");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByLabel("제목과 내용 검색"));
    });
  },

  "Draft doc changes after a ship": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature shipped on this Mac", async () => {
      t.scenario([{ mode: "edit", once: true, edits: { "src/cart.js": "export function total(items) {\n  return items.reduce((s, i) => s + i.price * i.qty, 0) * 0.9;\n}\n\nexport function count(items) {\n  return items.reduce((n, i) => n + i.qty, 0);\n}\n" }, text: "Took 10% off." }]);
      f = await t.feature("Take 10% off every cart\nA launch discount.");
      await t.rpc("ship.run", { repo: t.repo, id: f.id, method: "merge" });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).shipped, { what: "the merge" });
    });
    const reply = docsBlock([{ path: "docs/checkout.md", reason: "The total now has the launch discount", edits: [{ find: "- The total is the sum of the lines.", replace: "- The total is the sum of the lines, less 10%." }] }]);
    t.scenario([{ mode: "plan", match: "has shipped", text: reply, result: reply }]);
    await t.step("Draft doc changes from it", async () => {
      await t.nav("Docs");
      await t.page.getByLabel("Shipped feature", { exact: true }).selectOption(f.id);
      await t.tap(t.page.getByRole("button", { name: "Draft doc changes" }));
      await t.see(t.page.getByText("To review").first(), 20_000);
    });
    await t.step("Review and accept it", async () => {
      await t.tap(t.page.getByRole("button", { name: /checkout/i }).first());
      await t.see("The total now has the launch discount");
      await t.tap(t.page.getByRole("button", { name: "Accept", exact: true }));
      await t.see(t.page.getByText(/Added to FEAT-2/).first(), 15_000);
    });
  },

  "Docs by type linked and kept fresh": async (t) => {
    await t.step("Northwind, then a commit that changes checkout", async () => {
      const { repo } = await richShop(t, { stages: false });
      writeFileSync(join(repo, "src/checkout/Checkout.tsx"), `export function Checkout() {\n${Array.from({ length: 24 }, (_, i) => `  const step${i} = "saved card ${i}";`).join("\n")}\n  return step0;\n}\n`);
      git(repo, "commit", "-qam", "Saved cards at checkout");
      await t.nav("Docs");
      await t.see(t.page.getByRole("region", { name: "Reference" }).getByText("Architecture"), 20_000);
    });
    await t.step("Types, with the stray note unsorted", async () => {
      await t.see(t.page.getByRole("region", { name: "Runbooks" }).getByText("Deploy"));
      await t.see(t.page.getByRole("region", { name: "Decisions" }).getByText(/Payments provider/));
      await t.see(t.page.getByRole("region", { name: "Changelogs" }).getByText("Changelog", { exact: true }));
      await t.see(t.page.getByRole("region", { name: "Unsorted" }).getByText("Gift wrapping"));
    });
    await t.step("Architecture links the screens it names", async () => {
      await t.tap(t.page.getByRole("region", { name: "Reference" }).getByRole("button", { name: "Architecture" }));
      const about = t.page.getByRole("complementary", { name: "About this doc" });
      await t.see(about.getByRole("button", { name: /^Checkout/ }));
      await t.see(about.getByRole("button", { name: /^Cart/ }));
    });
    await t.step("It may be out of date", async () => {
      await t.tap(t.page.getByRole("button", { name: /^To review: \d+$/ }));
      await t.tap(t.page.getByRole("menuitemcheckbox", { name: "1 may be out of date" }));
      await t.see(t.page.getByRole("region", { name: "May be out of date" }));
      await t.see(t.page.getByRole("region", { name: "May be out of date" }).getByText("src/checkout"));
    });
    await t.step("Draft an update of just that doc", async () => {
      const reply = docsBlock([{ path: "docs/architecture.md", reason: "Checkout now offers saved cards", edits: [{ find: "Payments go through the payments service", replace: "Checkout offers saved cards. Payments go through the payments service" }] }]);
      t.scenario([{ mode: "plan", match: "Bring the doc docs/architecture.md", text: reply, result: reply }]);
      await t.tap(t.page.getByRole("button", { name: "Draft update" }));
      await t.see(t.page.getByText("To review").first(), 30_000);
      await t.see(t.page.getByRole("button", { name: /docs\/architecture\.md/ }).first(), 30_000);
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes("Bring the doc")) ?? "";
      if (!prompt.includes("src/checkout") || prompt.includes("docs/runbooks/deploy.md")) throw new Error("the agent didn't get only this doc and its changed files");
    });
    await t.step("File the unsorted note as a spec", async () => {
      await t.tap(t.page.getByRole("button", { name: "Show all docs" }));
      await t.tap(t.page.getByRole("region", { name: "Unsorted" }).getByRole("button", { name: "Gift wrapping" }));
      await t.tap(t.page.getByRole("button", { name: "Change type" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Spec", exact: true }));
      await t.until(() => existsSync(join(t.repo, "threadline/docs.json")) && JSON.parse(readFileSync(join(t.repo, "threadline/docs.json"), "utf8")).docs.some((d) => d.path === "docs/notes/gift-wrap.md" && d.kind === "spec" && d.placed === "hand"), { what: "the filing in threadline/docs.json" });
      await t.see(t.page.getByRole("region", { name: "Specs" }).getByText("Gift wrapping"));
    });
    await t.step("Dark, in Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(t.page.getByRole("region", { name: "레퍼런스" }));
    });
  },

  "Tidy suggestions from Docs": async (t) => {
    const items = [
      { op: "retype_doc", path: "docs/notes/gift-wrap.md", kind: "spec", reason: "It lists what gift wrapping must do" },
      { op: "obsolete_doc", path: "docs/design/checkout.md", reason: "Describes the checkout before saved cards" },
      { op: "nest_screen", screen: "order", parent: "checkout", reason: "Opens when a checkout finishes" },
    ];
    const reply = "Three clean-ups.\n```tidy\n" + JSON.stringify(items) + "\n```";
    t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply }]);
    await t.step("Northwind's docs and map are looked over by themselves", async () => {
      await richShop(t, { stages: false, tidy: true });
      await t.nav("Docs");
      await t.see(t.page.getByRole("button", { name: /^Tidy · 3 suggestions/ }), 30_000);
    });
    await t.step("Review them", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Tidy · 3 suggestions/ }));
      const d = t.page.getByRole("dialog", { name: "Tidy suggestions" });
      await t.see(d.getByRole("region", { name: "Docs" }).getByText("It lists what gift wrapping must do"));
      await t.see(d.getByRole("region", { name: "Map" }).getByText("Under Checkout"));
    });
    await t.step("Accept all", async () => {
      const d = t.page.getByRole("dialog", { name: "Tidy suggestions" });
      await t.tap(d.getByRole("button", { name: "Accept all" }));
      await t.see(d.getByText("Applied 3 and committed them."));
      await t.page.keyboard.press("Escape");
      await t.see(t.page.getByRole("region", { name: "Specs" }).getByText("Gift wrapping"), 15_000);
    });
    await t.step("An obsolete doc says so", async () => {
      await t.tap(t.page.getByRole("button", { name: "Checkout screens" }).first());
      await t.see(t.page.getByRole("complementary", { name: "About this doc" }).getByText("Obsolete"));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.more("Tidy");
      await t.see(t.page.getByRole("dialog", { name: "Tidy suggestions" }).getByText("Nothing to tidy"));
    });
  },

  "Repo meta apart and starter docs": async (t) => {
    await t.step("An Expo app with agent files and a license", async () => {
      await t.open(t.fixture("pocket", { files: { "LICENSE.md": "# MIT License\n\nCopyright.\n" } }), { name: "docs" });
      await t.see(t.page.getByRole("region", { name: "Agent instructions" }));
      if (await t.page.getByRole("region", { name: "Repo meta" }).count()) throw new Error("repo meta shows before it's asked for");
    });
    await t.step("Show repo meta", async () => {
      await t.more("Show repo meta");
      await t.see(t.page.getByRole("region", { name: "Repo meta" }).getByText("MIT License"));
      await t.more("Show repo meta");
      await t.page.getByRole("region", { name: "Repo meta" }).waitFor({ state: "detached" });
    });
    await t.step("A copy with no docs drafts starter docs by itself", async () => {
      const reply = docsBlock([
        { path: "README.md", reason: "A first README", content: "# Pocket\n\nA budgeting app for couples.\n" },
        { path: "docs/areas/budget.md", reason: "The Budget area", content: "# Budget\n\nWhat is left this month.\n" },
      ]);
      t.scenario([{ mode: "plan", match: "almost no docs", text: reply, result: reply }]);
      await t.open(t.fixture("pocket", { drop: ["README.md", "mobile/README.md", "mobile/ARCHITECTURE.md", "mobile/AGENTS.md", "mobile/CLAUDE.md"] }), { name: "docs" });
      await t.see("Starter docs are ready", 30_000);
      await t.see(/2 docs wait in FEAT-1: README\.md, docs\/areas\/budget\.md/);
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes("almost no docs")) ?? "";
      if (!prompt.includes("one page per map area")) throw new Error("the starter round didn't ask for a page per area");
    });
    await t.step("It waits as one feature to ship", async () => {
      await t.tap(t.page.getByRole("button", { name: "Open FEAT-1" }));
      await t.see(t.page.getByText(/Write starter docs/).first());
      if ((await t.rpc("features.list", { repo: t.repo })).length !== 1) throw new Error("more than one starter round started");
    });
    await t.step("Dark, in Korean", async () => {
      await t.nav("Docs");
      await t.theme("dark");
      await t.lang("ko");
      await t.see("시작 문서 준비 완료");
    });
  },

  "Docs health and gaps": async (t) => {
    await t.step("Northwind's docs", async () => {
      await richShop(t, { stages: false });
      await t.nav("Docs");
      await t.see(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }), 20_000);
    });
    await t.step("Health in the strip", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }));
      await t.see(t.page.getByRole("heading", { name: "Docs health" }));
    });
    await t.step("Breakdown and gaps", async () => {
      const parts = t.page.getByRole("region", { name: "Breakdown" });
      for (const p of ["Coverage", "Freshness", "Links", "Copies", "Orphans"]) await t.see(parts.getByText(p, { exact: true }));
      const account = t.page.getByRole("region", { name: "Gaps" }).getByRole("listitem", { name: /^Account: \d+ of 100/ });
      await t.see(account.getByRole("button", { name: "Draft how-to" }));
      await t.see(t.page.getByRole("region", { name: "Gaps" }).getByRole("listitem", { name: /with no (.* or )?how-to$/ }).getByRole("listitem", { name: /^Account: / }));
    });
    await t.step("Draft this on Account's missing how-to", async () => {
      const reply = docsBlock([{ path: "docs/account/how-to.md", reason: "Account had no how-to", content: "# How to see past orders\n\n1. Sign in.\n2. Open Order history.\n" }]);
      t.scenario([{ mode: "plan", match: "\"Account\" area", text: reply, result: reply }]);
      const account = t.page.getByRole("region", { name: "Gaps" }).getByRole("listitem", { name: /^Account: \d+ of 100/ });
      await t.tap(account.getByRole("button", { name: "Draft how-to" }));
      await t.see(t.page.getByRole("button", { name: /docs\/account\/how-to\.md/ }).first(), 30_000);
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes('"Account" area')) ?? "";
      if (!prompt.includes("src/account") || !prompt.includes("how-to page")) throw new Error("the round wasn't scoped to the area's code and gap");
      if ((await t.rpc("features.list", { repo: t.repo })).filter((f) => /Account/.test(f.title)).length !== 1) throw new Error("not one docs round for the area");
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("region", { name: "Breakdown" }));
    });
  },

  "Docs by purpose": async (t) => {
    await t.step("Northwind's docs", async () => {
      await richShop(t, { stages: false });
      await t.nav("Docs");
      await t.see(t.page.getByRole("tab", { name: "Purpose" }), 20_000);
    });
    await t.step("Purpose grouping", async () => {
      await t.tap(t.page.getByRole("tab", { name: "Purpose" }));
      await t.see(t.page.getByRole("region", { name: "How-to guides" }).getByRole("button", { name: "Deploy" }));
      await t.see(t.page.getByRole("region", { name: "Explanation" }).getByRole("button", { name: /Payments provider/ }));
      await t.see(t.page.getByRole("region", { name: "Changelogs, agents and meta" }));
    });
    await t.step("Open the deploy runbook", async () => {
      await t.tap(t.page.getByRole("region", { name: "How-to guides" }).getByRole("button", { name: "Deploy" }));
      const about = t.page.getByRole("complementary", { name: "About this doc" });
      const purpose = about.getByRole("button", { name: "Change purpose" });
      await t.see(purpose);
      const why = await purpose.getAttribute("title");
      if (!why?.startsWith("Why: ")) throw new Error(`no reason on hover: ${why}`);
    });
    await t.step("Change its purpose by hand", async () => {
      await t.tap(t.page.getByRole("complementary", { name: "About this doc" }).getByRole("button", { name: "Change purpose" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Look-up", exact: true }));
      await t.until(() => existsSync(join(t.repo, "threadline/docs.json")) && JSON.parse(readFileSync(join(t.repo, "threadline/docs.json"), "utf8")).docs.some((d) => d.path === "docs/runbooks/deploy.md" && d.purpose === "reference" && d.purpose_by === "hand"), { what: "the purpose in threadline/docs.json" });
      await t.see(t.page.getByRole("region", { name: "Look-up" }).getByRole("button", { name: "Deploy" }));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("complementary", { name: "About this doc" }).getByRole("button", { name: "Change purpose" }));
    });
  },

  "Docs health on a sparse app": async (t) => {
    await t.step("Pocket's docs", async () => {
      await t.open(t.fixture("pocket"), { name: "docs" });
      await t.see(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }), 20_000);
    });
    await t.step("Health", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }));
      const gaps = t.page.getByRole("region", { name: "Gaps" });
      await t.see(gaps.getByRole("listitem", { name: /^Missions: \d+ of 100/ }));
      await t.see(gaps.getByRole("button", { name: /^Draft / }).first());
      if (await t.page.getByRole("button", { name: "API reference", exact: true }).count()) throw new Error("an empty reference page was generated for an app without an API");
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Docs health" }));
    });
  },

  "Reference docs from code": async (t) => {
    const api = () => t.page.getByRole("button", { name: "API reference", exact: true });
    await t.step("Orders API's docs", async () => {
      await t.open(t.fixture("api"), { name: "docs" });
      await t.see(api(), 20_000);
    });
    await t.step("API reference", async () => {
      await t.tap(api());
      await t.see(t.page.getByRole("heading", { name: "POST /orders" }));
      await t.see(t.page.getByRole("heading", { name: "GET /orders/{order_id}" }));
      await t.see(t.page.getByText("Generated", { exact: true }).first());
      await t.see(t.page.getByRole("cell", { name: "order_id" }).first());
      await t.see(t.page.getByRole("button", { name: "Copy" }).first());
      const about = t.page.getByRole("complementary", { name: "About this doc" });
      await t.see(about.getByText(/From FastAPI routes · 5 endpoints/));
    });
    await t.step("Database reference", async () => {
      await t.tap(t.page.getByRole("button", { name: "Database reference", exact: true }));
      await t.see(t.page.getByRole("img", { name: "Diagram" }), 20_000);
      await t.see(t.page.getByRole("link", { name: "customers.id" }));
    });
    await t.step("Environment and commands", async () => {
      await t.tap(t.page.getByRole("button", { name: "Environment variables", exact: true }));
      await t.see(t.page.getByRole("cell", { name: "ORDERS_DATABASE_URL" }));
      await t.see(t.page.getByText("Postgres the service stores orders in"));
      await t.tap(t.page.getByRole("button", { name: "Command line", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "orders seed" }));
    });
    await t.step("A new endpoint after a commit, hand-written note kept", async () => {
      const page = join(t.repo, "threadline/reference/api.md");
      writeFileSync(page, readFileSync(page, "utf8").replace("# API reference\n\n", "# API reference\n\nAsk the team before adding an endpoint.\n\n"));
      const router = join(t.repo, "app/orders/router.py");
      writeFileSync(router, readFileSync(router, "utf8") + '\n\n@router.delete("/{order_id}", status_code=204)\ndef cancel_order(order_id: int) -> None:\n    """Cancel an open order."""\n');
      git(t.repo, "commit", "-qam", "Cancel orders");
      await t.until(async () => (await t.rpc("docs.get", { repo: t.repo })).generated.some((g) => g.page === "api" && g.items === 6), { what: "the API page regenerated", timeout: 20_000 });
      await t.page.reload();
      await t.tap(api());
      await t.see(t.page.getByRole("heading", { name: "DELETE /orders/{order_id}" }), 15_000);
      await t.see(t.page.getByText("Ask the team before adding an endpoint."));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "DELETE /orders/{order_id}" }));
    });
  },

  "Docs pinned to code": async (t) => {
    const orders = () => t.page.getByRole("button", { name: "Orders", exact: true });
    const about = () => t.page.getByRole("complementary", { name: "About this doc" });
    const flag = () => t.page.getByRole("region", { name: "The code this paragraph describes changed" });
    const check = () =>
      new Promise((resolve) => {
        execFile(BIN, ["docs", "check", "--repo", t.repo], { cwd: t.repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock }, timeout: 120_000 }, (err, stdout, stderr) => resolve({ out: stdout + stderr, code: err?.code ?? 0 }));
      });
    await t.step("Orders API's docs", async () => {
      await t.open(t.fixture("api"), { name: "docs" });
      await t.tap(orders());
      await t.see(about().getByText("Code this doc names"), 20_000);
    });
    await t.step("Pin the suggested handler", async () => {
      await t.tap(about().getByRole("button", { name: "Pin", exact: true }).first());
      await t.until(() => JSON.parse(readFileSync(join(t.repo, "threadline/docs.json"), "utf8")).docs.some((d) => d.path === "docs/orders.md" && d.pins?.some((p) => p.symbol === "list_orders")), { what: "the pin in threadline/docs.json" });
      await t.see(t.page.getByLabel("Pinned to app/orders/router.py#list_orders"));
    });
    await t.step("Change the pinned code and commit", async () => {
      const router = join(t.repo, "app/orders/router.py");
      writeFileSync(router, readFileSync(router, "utf8").replace("def list_orders(status: str | None = None) -> list[dict]:\n    return [o.__dict__ for o in service.find_orders(status)]", "def list_orders(status: str | None = None, limit: int = 50) -> list[dict]:\n    return [o.__dict__ for o in service.find_orders(status)][:limit]"));
      git(t.repo, "commit", "-qam", "Limit the order list");
      await t.page.reload();
      await t.tap(orders());
      await t.see(flag(), 20_000);
      await t.see(flag().getByText(/limit: int = 50/).first());
      await t.tap(t.page.getByRole("button", { name: /^To review: \d+$/ }));
      await t.see(t.page.getByRole("menuitemcheckbox", { name: "1 paragraph out of date" }));
      await t.page.keyboard.press("Escape");
    });
    await t.step("threadline docs check and the docs_check tool", async () => {
      const r = await check();
      if (r.code !== 1 || !/docs\/orders\.md:3 +error +stale-pin/.test(r.out)) throw new Error(`docs check: ${r.code} ${r.out}`);
      const m = await mcp(t);
      const reply = await m.tool("docs_check", {});
      m.close();
      if (!JSON.stringify(reply).includes("stale-pin")) throw new Error("the docs_check tool missed the stale paragraph");
    });
    await t.step("Docs check in the health view", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }));
      await t.see(t.page.getByRole("region", { name: "Docs check" }).getByText(/The code this paragraph describes changed/), 20_000);
      await t.tap(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }));
    });
    await t.step("Draft a rewrite of that paragraph", async () => {
      const reply = docsBlock([{ path: "docs/orders.md", reason: "The list now stops at a limit", edits: [{ find: "`GET /orders` lists orders, optionally by `status`.", replace: "`GET /orders` lists up to `limit` orders (50 by default), optionally by `status`." }] }]);
      t.scenario([{ mode: "plan", match: "One paragraph of the doc docs/orders.md", text: reply, result: reply }]);
      await t.tap(orders());
      await t.tap(flag().getByRole("button", { name: "Draft rewrite" }));
      await t.see(t.page.getByRole("button", { name: /docs\/orders\.md/ }).first(), 30_000);
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes("One paragraph of the doc")) ?? "";
      if (!prompt.includes("limit: int = 50") || !prompt.includes("service.find_orders(status)]")) throw new Error("the rewrite didn't get the old and new code");
    });
    await t.step("Still true", async () => {
      await t.tap(t.page.getByRole("button", { name: "Dismiss", exact: true }));
      await t.tap(orders());
      await t.tap(flag().getByRole("button", { name: "Still true" }));
      await t.until(async () => (await flag().count()) === 0, { what: "the flag to clear" });
      const r = await check();
      if (r.code !== 0) throw new Error(`docs check still fails: ${r.out}`);
    });
    await t.step("A feature changing it shows on its Ship step", async () => {
      t.scenario([{ mode: "edit", edits: { "app/orders/router.py": readFileSync(join(t.repo, "app/orders/router.py"), "utf8").replace("[:limit]", "[: max(limit, 1)]") }, text: "Kept at least one." }]);
      const f = await t.feature("Always list at least one order\nAn empty page confuses people.");
      await t.goFeature(f.id);
      await t.see("Kept at least one.", 30_000);
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
      await t.see(t.page.getByRole("region", { name: "Docs check" }).getByText("docs/orders.md:3"), 20_000);
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.nav("Docs");
      await t.tap(orders());
      await t.see(about().getByText("Pinned to code"));
    });
  },

  "An automatic wiki": async (t) => {
    const tab = () => t.page.getByRole("tab", { name: "Wiki" });
    const page = (name) => t.page.getByRole("button", { name, exact: true });
    const wikiFile = (name) => join(t.repo, "threadline/wiki", name);
    await t.step("Orders API → Docs → Wiki", async () => {
      await t.open(t.fixture("api"), { name: "docs" });
      await t.see(tab(), 30_000);
      await t.tap(tab());
      await t.see(t.page.getByRole("region", { name: "Start here" }).getByRole("button", { name: /architecture$/ }));
      await t.see(page("Tour of the code"));
      await t.see(page("Orders"));
      await t.see(page("Customers"));
    });
    await t.step("The architecture overview", async () => {
      await t.tap(t.page.getByRole("button", { name: /architecture$/ }));
      await t.see(t.page.getByRole("heading", { name: "How the domains depend on each other" }));
      await t.see(t.page.getByRole("img", { name: "Diagram" }).first(), 20_000);
      await t.see(t.page.getByRole("cell", { name: /FastAPI/ }));
      await t.see(t.page.getByText("Generated", { exact: true }).first());
    });
    await t.step("An area page from the code", async () => {
      await t.tap(page("Orders"));
      await t.see(t.page.getByRole("heading", { name: "Entry points" }));
      await t.see(t.page.getByRole("list", { name: "Endpoint, Handler, Where" }).getByRole("listitem").filter({ hasText: "POST" }).filter({ hasText: "create_order" }));
      await t.see(t.page.getByRole("heading", { name: "Main flow" }));
      await t.see(t.page.getByRole("heading", { name: "Data it owns" }));
      await t.see(t.page.getByRole("heading", { name: "How it talks to other domains" }));
      await t.see(t.page.getByRole("img", { name: "Diagram" }).first(), 20_000);
      await t.see(t.page.getByRole("link", { name: "tests/orders/test_service.py" }));
      const broken = (await t.rpc("docs.get", { repo: t.repo })).score.broken.filter((b) => b.doc.startsWith("threadline/wiki/"));
      if (broken.length) throw new Error(`the wiki links nowhere: ${JSON.stringify(broken)}`);
    });
    await t.step("A code link opens the code at its line", async () => {
      await t.tap(t.page.getByRole("link", { name: /^app\/orders\/router\.py:\d+$/ }).first());
      await t.see(t.page.getByRole("region", { name: "Source: app/orders/router.py" }));
      await t.tap(t.page.getByRole("button", { name: "Close the code" }));
    });
    await t.step("The tour orders the reading", async () => {
      await t.tap(page("Tour of the code"));
      await t.see("Start with the README.");
      const text = await t.rpc("docs.read", { repo: t.repo, path: "threadline/wiki/tour.md" });
      if (existsSync(join(t.repo, "threadline/wiki")) || git(t.repo, "status", "--porcelain", "--", "threadline/wiki")) throw new Error("pages without text were written into the repository");
      if (!/1\. \*\*Start with the README\.\*\*[\s\S]*2\. \*\*See the whole picture\.\*\*[\s\S]*\[Orders\]\(orders\.md\)/.test(text)) throw new Error(`the tour is out of order:\n${text}`);
    });
    const prose = "## What it is\n\nOrders keeps the orders customers place and answers questions about them.\n\n## Main flows\n\nListing orders filters the stored orders by status in `app/orders/service.py:12-13`.";
    await t.step("Draft the text with the agent and review it", async () => {
      const reply = docsBlock([{ path: "threadline/wiki/orders.md", reason: "What Orders is for and how listing works", content: prose }]);
      t.scenario([{ mode: "plan", match: "Write the prose of the wiki page", text: reply, result: reply }]);
      await t.tap(page("Orders"));
      await t.see(t.page.getByRole("region", { name: "Tables and diagrams only so far" }));
      await t.tap(t.page.getByRole("button", { name: "Draft the text" }));
      await t.see(t.page.getByRole("button", { name: /threadline\/wiki\/orders\.md/ }).first(), 30_000);
      if (existsSync(wikiFile("orders.md"))) throw new Error("the draft was saved before it was reviewed");
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes("Write the prose of the wiki page")) ?? "";
      if (!prompt.includes("POST /orders") || !prompt.includes("path/to/file.ext:first-last")) throw new Error("the agent didn't get the page's structure");
      await t.tap(t.page.getByRole("button", { name: /threadline\/wiki\/orders\.md/ }).first());
      await t.see("Orders keeps the orders customers place");
      await t.tap(t.page.getByRole("button", { name: "Accept", exact: true }));
      await t.see("Saved to the wiki.");
      await t.until(() => existsSync(wikiFile("orders.md")) && readFileSync(wikiFile("orders.md"), "utf8").includes("threadline:prose:start"), { what: "the prose in the page" });
      if (existsSync(wikiFile("customers.md"))) throw new Error("a page nobody wrote text for became a file");
    });
    await t.step("The code moves: the page follows, the text and hand edits stay", async () => {
      const file = wikiFile("orders.md");
      writeFileSync(file, readFileSync(file, "utf8") + "\n## Notes from the team\n\nAsk before changing refunds.\n");
      const router = join(t.repo, "app/orders/router.py");
      writeFileSync(router, readFileSync(router, "utf8") + '\n\n@router.delete("/{order_id}", status_code=204)\ndef cancel_order(order_id: int) -> None:\n    """Cancel an open order."""\n');
      git(t.repo, "commit", "-qam", "Cancel orders");
      await t.until(() => (t.rpc("docs.get", { repo: t.repo }), readFileSync(file, "utf8").includes("DELETE /orders/{order_id}")), { what: "the page regenerated", timeout: 30_000 });
      const text = readFileSync(file, "utf8");
      if (!text.includes("Orders keeps the orders customers place") || !text.includes("Ask before changing refunds.")) throw new Error("regenerating dropped what people wrote");
      await t.page.reload();
      await t.tap(tab());
      await t.tap(page("Orders"));
      await t.see(t.page.getByRole("list", { name: "Endpoint, Handler, Where" }).getByRole("listitem").filter({ hasText: "DELETE" }).filter({ hasText: "/orders/{order_id}" }), 15_000);
      await t.see("Ask before changing refunds.");
    });
    await t.step("Text about code that changed is flagged", async () => {
      await t.until(() => JSON.parse(readFileSync(join(t.repo, "threadline/docs.json"), "utf8")).docs.some((d) => d.path === "threadline/wiki/orders.md" && d.pins?.length > 0), { what: "the prose pinned to the code it names", timeout: 20_000 });
      const service = join(t.repo, "app/orders/service.py");
      writeFileSync(service, readFileSync(service, "utf8").replace("return [o for o in ORDERS if status is None or o.status == status]", "return [o for o in ORDERS if status is None or o.status == status.lower()]"));
      git(t.repo, "commit", "-qam", "Match the status in any case");
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: /^To review: \d+$/ }), 30_000);
      await t.until(async () => (await t.rpc("docs.get", { repo: t.repo })).docs.some((d) => d.stale_pins === 1), { what: "the stale paragraph", timeout: 30_000 });
      await t.tap(t.page.getByRole("button", { name: /^To review: \d+$/ }));
      await t.see(t.page.getByRole("menuitemcheckbox", { name: "1 paragraph out of date" }), 30_000);
      await t.page.keyboard.press("Escape");
      await t.tap(tab());
      await t.tap(t.page.getByRole("button", { name: /^Orders/ }).first());
      await t.see(t.page.getByRole("region", { name: "The code this paragraph describes changed" }), 20_000);
    });
    await t.step("A gap opened from the health view drafts the area's page", async () => {
      const reply = docsBlock([{ path: "threadline/wiki/health.md", reason: "What Health is for", content: "## What it is\n\nHealth answers whether the service is up." }]);
      t.scenario([{ mode: "plan", match: "Write the prose of the wiki page", text: reply, result: reply }]);
      await t.tap(t.page.getByRole("button", { name: /^Docs health \d+ of 100/ }));
      const row = t.page.getByRole("region", { name: "Gaps" }).getByRole("listitem", { name: /^Health: / });
      await t.tap(row.getByRole("button", { name: /^Draft (this|overview)$/ }).first());
      await t.see(t.page.getByRole("button", { name: /threadline\/wiki\/health\.md/ }).first(), 30_000);
    });
    await t.step("A shop with screens and a sparse app get one too", async () => {
      for (const [name, area] of [["shop", "Shop"], ["pocket", "Missions"]]) {
        await t.open(t.fixture(name), { name: "docs" });
        await t.see(tab(), 30_000);
        await t.tap(tab());
        await t.tap(page(area));
        await t.see(t.page.getByRole("heading", { name: "Entry points" }));
        await t.see(t.page.getByRole("heading", { name: "How it talks to other areas" }));
      }
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.tap(tab());
      await t.tap(t.page.getByRole("button", { name: /architecture$/ }));
      await t.see(t.page.getByRole("heading", { name: "Areas", exact: true }));
    });
  },

  "Ask the docs": async (t) => {
    const question = "How are orders listed by status?";
    const ask = () => t.page.getByRole("toolbar", { name: "Docs health" }).getByRole("button", { name: "Ask" });
    const box = () => t.page.getByLabel("Question");
    const run = (args, env = {}) =>
      new Promise((resolve) => {
        execFile(BIN, args, { cwd: t.repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock, ...env }, timeout: 120_000 }, (err, stdout, stderr) => resolve({ out: stdout + stderr, code: err?.code ?? 0 }));
      });
    let doc;
    let code;
    await t.step("Orders API → Docs → Ask", async () => {
      await t.open(t.fixture("api"), { name: "docs" });
      await t.until(async () => {
        const v = await t.rpc("docs.get", { repo: t.repo });
        return !v.reading_code && v.wiki.length > 0;
      }, { what: "the generated pages", timeout: 30_000 });
      const found = await t.rpc("docs.ask", { repo: t.repo, question, passages_only: true });
      doc = found.passages.find((p) => p.path === "docs/orders.md");
      code = found.passages.find((p) => p.source === "code" && p.path.startsWith("app/orders/"));
      if (!doc || !code || found.passages[0].source === "code") throw new Error(`the passages are off: ${JSON.stringify(found.passages.map((p) => [p.n, p.path, p.start]))}`);
      await t.tap(ask());
      await t.see(t.page.getByRole("heading", { name: "Ask the docs" }));
    });
    await t.step("An answer with its sources", async () => {
      const reply = `Orders are listed with GET /orders, optionally by status [${doc.n}]. The service keeps the ones whose status matches [${code.n}].`;
      t.scenario([{ mode: "plan", match: "Answer this question about the repository", text: reply, result: reply }]);
      await box().fill(question);
      await box().press("Enter");
      const answer = t.page.getByRole("region", { name: "Answer" });
      await t.see(answer.getByText(/Orders are listed with GET \/orders/), 30_000);
      await t.see(t.page.getByRole("region", { name: "Sources" }).getByText(`docs/orders.md:${doc.start} · Orders`));
      const prompt = t.calls("claude").map((c) => c.prompt ?? "").find((p) => p.includes("Answer this question about the repository")) ?? "";
      if (!prompt.includes(`[${doc.n}] docs/orders.md`) || !prompt.includes("reply with exactly NOT_FOUND")) throw new Error("the agent didn't get the passages");
    });
    await t.step("A citation opens the code at its line, or the doc at its heading", async () => {
      await t.tap(t.page.getByRole("button", { name: new RegExp(`^Source ${code.n}: `) }));
      await t.see(t.page.getByRole("region", { name: `Source: ${code.path}` }));
      await t.tap(t.page.getByRole("button", { name: "Close the code" }));
      await t.tap(t.page.getByRole("button", { name: new RegExp(`^Source ${doc.n}: `) }));
      await t.see(t.page.getByRole("heading", { name: "Orders", level: 1 }));
      await t.see("Totals are decimals with two places.");
    });
    await t.step("Nothing found is said, not guessed", async () => {
      await t.tap(ask());
      await box().fill("zebra unicorn telescope?");
      await box().press("Enter");
      await t.see("Not found in the docs or code");
      t.scenario([{ mode: "plan", match: "Answer this question about the repository", text: "It probably uses Stripe.", result: "It probably uses Stripe." }]);
      await box().fill("Which payment provider handles orders?");
      await box().press("Enter");
      await t.see("Not found in the docs or code", 30_000);
      if (await t.page.getByText("It probably uses Stripe.").count()) throw new Error("an answer with no source was shown");
    });
    await t.step("Save the answer as a how-to", async () => {
      const reply = `Listed by status [${doc.n}].`;
      const howTo = docsBlock([{ path: "docs/how-to/list-orders-by-status.md", reason: "From an answered question", content: "# How to list orders by status\n\n1. Call `GET /orders?status=paid`.\n" }]);
      t.scenario([
        { mode: "plan", match: "Answer this question about the repository", text: reply, result: reply },
        { mode: "plan", match: "Turn this answered question into a how-to", text: howTo, result: howTo },
      ]);
      await box().fill(question);
      await box().press("Enter");
      await t.see(t.page.getByRole("region", { name: "Answer" }).getByText("Listed by status"), 30_000);
      await t.tap(t.page.getByRole("button", { name: "Save as a how-to" }));
      await t.see(t.page.getByRole("button", { name: /docs\/how-to\/list-orders-by-status\.md/ }).first(), 30_000);
    });
    await t.step("⌘K asks too", async () => {
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+k");
      const palette = t.page.getByRole("dialog", { name: "Command palette" });
      await palette.getByRole("combobox").fill(question);
      await t.tap(palette.getByRole("option", { name: /^Ask the docs: / }));
      await t.see(t.page.getByRole("region", { name: "Answer" }).getByText("Listed by status"), 30_000);
    });
    await t.step("threadline docs ask and the ask_docs tool", async () => {
      const said = await run(["docs", "ask", question, "--repo", t.repo]);
      if (said.code !== 0 || !said.out.includes("Listed by status") || !said.out.includes(`[${doc.n}] docs/orders.md:${doc.start} · Orders`)) throw new Error(`docs ask: ${said.code} ${said.out}`);
      const plain = await run(["ask", "zebra unicorn telescope?", "--repo", t.repo], { THREADLINE_FEATURE: "" });
      if (plain.code !== 1 || !plain.out.includes("Not found in the docs or code.")) throw new Error(`ask outside a feature: ${plain.code} ${plain.out}`);
      const m = await mcp(t);
      const reply = JSON.stringify(await m.tool("ask_docs", { question, passages_only: true }));
      m.close();
      if (!reply.includes("Closest passages") || !reply.includes("docs/orders.md")) throw new Error(`ask_docs: ${reply.slice(0, 400)}`);
    });
    await t.step("Without an agent the passages are the answer", async () => {
      writeFileSync(join(t.fakeDir, "uninstalled"), "");
      await t.restartDaemon();
      await t.page.reload();
      await box().fill(question);
      await box().press("Enter");
      await t.see("Set up an agent for a written answer", 30_000);
      await t.see(t.page.getByRole("region", { name: "Closest passages" }).getByText(/docs\/orders\.md/).first());
      await t.tap(t.page.getByRole("button", { name: "Set up an agent" }));
      await t.see(t.page.getByRole("heading", { name: "Agents" }).first());
      rmSync(join(t.fakeDir, "uninstalled"));
    });
    await t.step("A sparse app answers from its own docs", async () => {
      await t.restartDaemon();
      await t.open(t.fixture("pocket"), { name: "docs", view: "ask" });
      const found = await t.rpc("docs.ask", { repo: t.repo, question: "Where are the missions?", passages_only: true });
      if (!found.passages.length) throw new Error("nothing was found in the sparse app");
      const n = found.passages[0].n;
      t.scenario([{ mode: "plan", match: "Answer this question about the repository", text: `Missions live in their own screen [${n}].`, result: `Missions live in their own screen [${n}].` }]);
      await box().fill("Where are the missions?");
      await box().press("Enter");
      await t.see(t.page.getByRole("region", { name: "Answer" }).getByText("Missions live in their own screen"), 30_000);
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Ask the docs" }));
      await box().fill("Where are the missions?");
      await box().press("Enter");
      await t.see(t.page.getByRole("region", { name: "Answer" }).getByText("Missions live in their own screen"), 30_000);
    });
  },

  "Export a docs site": async (t) => {
    const out = (name) => join(t.work, "sites", `${name}-${Math.random().toString(36).slice(2, 8)}`);
    const read = (dir, file) => readFileSync(join(dir, file), "utf8");
    const dialog = () => t.page.getByRole("dialog", { name: "Export a docs site" });
    const exportTo = async (tool, dir) => {
      await t.tap(dialog().getByRole("radio", { name: tool }));
      await dialog().getByLabel("Folder").fill(dir);
      await t.tap(dialog().getByRole("button", { name: /^Export/ }));
      await t.see(dialog().getByText(/^Wrote \d+ pages/), 20_000);
    };
    await t.step("Orders API → Docs → Export site", async () => {
      await t.open(t.fixture("api"), { name: "docs" });
      await t.until(async () => {
        const v = await t.rpc("docs.get", { repo: t.repo });
        return !v.reading_code && v.wiki.length > 0;
      }, { what: "the generated pages", timeout: 30_000 });
      await t.page.reload();
      await t.more("Export site");
      await t.see(dialog());
    });
    await t.step("A preview with the sidebar, nothing installed", async () => {
      const frame = t.page.frameLocator('iframe[title="Preview"]');
      await t.see(frame.getByRole("heading", { name: "Orders API" }), 20_000);
      await t.see(frame.getByText("Wiki", { exact: true }));
      await t.see(frame.getByRole("link", { name: "API reference" }));
      await t.see(dialog().getByText(/\d+ pages in Home, Wiki/));
    });
    const mk = out("mkdocs");
    await t.step("MkDocs: nav by purpose, front matter, diagrams kept", async () => {
      await exportTo("MkDocs", mk);
      await t.see(dialog().getByText("mkdocs serve"));
      const yml = read(mk, "mkdocs.yml");
      if (!/nav:\n  - Home: index\.md\n  - "Wiki":\n      - ".* architecture": wiki\/index\.md/.test(yml) || !yml.includes('- "Reference":') || !yml.includes("name: mermaid")) throw new Error(`mkdocs.yml is off:\n${yml}`);
      if (!read(mk, "docs/index.md").startsWith('---\ntitle: "Orders API"\n')) throw new Error("the home page has no front matter");
      const wiki = read(mk, "docs/wiki/orders.md");
      if (!wiki.includes("```mermaid\nsequenceDiagram") || wiki.includes("](../../app/") || !wiki.includes("`app/orders/router.py:")) throw new Error(`the wiki page is off:\n${wiki.slice(0, 1500)}`);
      if (!read(mk, "docs/wiki/tour.md").includes("](orders.md)") || !read(mk, "docs/wiki/tour.md").includes("](../index.md)")) throw new Error(`links between pages are off:\n${read(mk, "docs/wiki/tour.md")}`);
      if (!read(mk, "preview.html").includes("<nav>") || existsSync(join(mk, "docs/agents.md"))) throw new Error("the preview is missing or agent files were exported");
    });
    await t.step("Starlight and Docusaurus get their own config", async () => {
      const star = out("starlight");
      await exportTo("Starlight", star);
      const config = read(star, "astro.config.mjs");
      if (!config.includes("mermaid(),") || !/label: 'Wiki',\n\s+items: \[\n\s+\{ label: '.* architecture', slug: 'wiki' \}/.test(config)) throw new Error(`astro.config.mjs is off:\n${config}`);
      if (read(star, "src/content/docs/wiki/orders.md").includes("\n# Orders\n") || !existsSync(join(star, "src/content.config.ts"))) throw new Error("the Starlight pages are off");
      const docu = out("docusaurus");
      await exportTo("Docusaurus", docu);
      if (!read(docu, "sidebars.js").includes("'wiki/orders'") || !read(docu, "docusaurus.config.js").includes("mermaid: true") || !read(docu, "docs/index.md").includes("slug: /")) throw new Error("the Docusaurus export is off");
    });
    await t.step("The repository itself is refused", async () => {
      await dialog().getByLabel("Folder").fill(t.repo);
      await t.tap(dialog().getByRole("button", { name: /^Export/ }));
      await t.see(dialog().getByText("Choose a folder of its own for the site, not the repository's root."));
    });
    await t.step("threadline docs export, on a sparse app too", async () => {
      const run = (repo, args) =>
        new Promise((resolve) => {
          execFile(BIN, [...args, "--repo", repo], { cwd: repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock }, timeout: 120_000 }, (err, stdout, stderr) => resolve({ out: stdout + stderr, code: err?.code ?? 0 }));
        });
      const cli = out("cli");
      const done = await run(t.repo, ["docs", "export", cli, "--tool", "docusaurus"]);
      if (done.code !== 0 || !/Wrote \d+ pages/.test(done.out) || !done.out.includes("Nothing was deployed") || !existsSync(join(cli, "sidebars.js"))) throw new Error(`docs export: ${done.code} ${done.out}`);
      const pocket = t.fixture("pocket");
      await t.rpc("repo.open", { path: pocket });
      const sparse = out("pocket");
      const small = await run(pocket, ["docs", "export", sparse]);
      if (small.code !== 0 || !existsSync(join(sparse, "astro.config.mjs")) || !existsSync(join(sparse, "src/content/docs/index.md"))) throw new Error(`docs export on the sparse app: ${small.code} ${small.out}`);
    });
    await t.step("Dark", async () => {
      await t.page.keyboard.press("Escape");
      await t.theme("dark");
      await t.more("Export site");
      await t.see(t.page.frameLocator('iframe[title="Preview"]').getByRole("heading", { name: "Orders API" }), 20_000);
    });
  },
  "Edit a doc in place": async (t) => {
    const GUIDE = [
      "---",
      "title: Returns",
      "---",
      "",
      "# Returns   ",
      "",
      "A customer can send an order back within *30 days*.",
      "The refund goes to the card that paid.",
      "",
      "* Keep the receipt",
      "* Pack it again",
      "",
      "- [ ] Print the label",
      "- [x] Book the courier",
      "",
      "<!-- threadline:generated:start · edits between these markers are replaced -->",
      "## Routes",
      "",
      "| Method | Path |",
      "|---|---|",
      "| POST | /returns |",
      "<!-- threadline:generated:end -->",
      "",
      "Questions go to support.",
      "",
    ].join("\n");
    const SHOTS = process.env.DOCS_SHOTS;
    const shots = async (name) => {
      if (!SHOTS) return;
      mkdirSync(SHOTS, { recursive: true });
      for (const theme of ["light", "dark"]) {
        await t.page.evaluate((th) => document.documentElement.setAttribute("data-theme", th), theme);
        await t.page.waitForTimeout(300); // why: the theme's colour transition has no event to wait for; only runs when DOCS_SHOTS is set
        await t.page.screenshot({ path: join(SHOTS, `${name}-${theme}.png`) });
      }
      await t.page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
    };
    const file = () => readFileSync(join(t.repo, "docs", "returns.md"), "utf8");
    /** The lines that differ from the committed file, as git counts them. */
    const diff = () => git(t.repo, "diff", "--unified=0", "--", "docs/returns.md").split("\n").filter((l) => /^[+-]/.test(l) && !/^(\+\+\+|---) /.test(l));
    const article = t.page.getByRole("article");
    const editor = article.getByRole("textbox", { name: "Editing Returns" });
    /** The file has `needle` (or lost it, with `gone`) and the editor says so. */
    const saved = async (needle, gone = false) => {
      if (needle) await t.until(() => file().includes(needle) !== gone, { what: `the file to ${gone ? "lose" : "have"} “${needle}”` });
      await t.see(article.getByRole("status").filter({ hasText: /^Saved$/ }));
    };
    const focused = () => t.until(() => editor.evaluate((el) => document.activeElement === el), { what: "the caret to be in the editor" });
    const mod = process.platform === "darwin" ? "Meta" : "Control";
    await t.step("Open Returns and click into its text: the editor is there, the caret where the click was", async () => {
      await t.open(t.fixture("shop", { files: { "docs/returns.md": GUIDE } }), { name: "docs", path: "docs/returns.md" });
      await t.see(article.getByRole("heading", { name: "Returns", level: 1 }));
      await shots("edit-before");
      await t.tap(article.getByText("Questions go to support."));
      await t.see(editor);
      await focused();
      const last = editor.locator("p", { hasText: "Questions go to support." });
      const box = await last.boundingBox();
      await last.click({ position: { x: box.width - 2, y: box.height - 6 } });
      await t.page.keyboard.type(" Or ask in chat.");
      await saved("Or ask in chat.");
      if (diff().join("\n") !== "-Questions go to support.\n+Questions go to support. Or ask in chat.") throw new Error(`the diff isn't one line:\n${diff().join("\n")}`);
      if (!file().startsWith("---\ntitle: Returns\n---\n\n# Returns   \n\nA customer can send an order back within *30 days*.\nThe refund goes to the card that paid.\n\n* Keep the receipt\n")) throw new Error("text that wasn't touched changed");
    });
    await t.step("“/” opens the blocks; a heading and a to-do come from the menu and from Markdown shortcuts", async () => {
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("/");
      const menu = t.page.getByRole("listbox", { name: "Blocks" });
      for (const name of ["Text", "Heading 1", "To-do list", "Bulleted list", "Numbered list", "Toggle", "Quote", "Callout", "Divider", "Code", "Table", "Image", "Page link"]) await t.see(menu.getByRole("option", { name: new RegExp(`^${name}`) }));
      await shots("edit-slash");
      await t.page.keyboard.type("heading 2");
      await t.until(async () => (await menu.getByRole("option").count()) === 1, { what: "the menu to narrow to one block" });
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("After the refund");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("[] Tell the customer");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("> Patience");
      await saved("> Patience");
      const added = diff().filter((l) => l.startsWith("+")).join("\n");
      if (!added.includes("+## After the refund") || !added.includes("+- [ ] Tell the customer") || !added.includes("+> Patience")) throw new Error(added);
    });
    await t.step("Selected text gets a toolbar; ⌘B and the link key work in the editor without opening the palette", async () => {
      await editor.getByText("Patience", { exact: true }).dblclick();
      const bar = t.page.getByRole("toolbar", { name: "Formatting" });
      await t.see(bar);
      await shots("edit-toolbar");
      await t.tap(bar.getByRole("button", { name: "Italic" }));
      await t.page.keyboard.press(`${mod}+b`);
      await saved("> ***Patience***");
      await t.page.keyboard.press(`${mod}+k`);
      const ask = t.page.getByPlaceholder(/Paste a link/);
      await t.see(ask);
      if (await t.page.getByRole("dialog").count()) throw new Error("the app's ⌘K palette opened over the editor");
      await ask.fill("https://example.com/help");
      await t.page.keyboard.press("Enter");
      await saved("](https://example.com/help)");
    });
    await t.step("A table from the menu grows a row; undo takes it back", async () => {
      for (let i = 0; i < 3; i++) await t.page.keyboard.press("ArrowDown");
      await t.page.keyboard.type("/table");
      await t.page.keyboard.press("Enter");
      await t.page.keyboard.type("Reason");
      const tools = t.page.getByRole("toolbar", { name: "Table" });
      await t.tap(tools.getByRole("button", { name: "Add row" }));
      const rows = () => file().split("\n").filter((l) => l.startsWith("| ") && !l.includes("Method") && !l.includes("/returns")).length;
      await t.until(() => rows() === 5, { what: "the table to have a header, a rule and three rows" });
      await shots("edit-table");
      await t.page.keyboard.press(`${mod}+z`);
      await t.until(() => rows() === 4, { what: "undo to take the row back" });
      await t.tap(tools.getByRole("button", { name: "Delete table" }));
      await t.until(() => rows() === 0, { what: "the table to go" });
    });
    await t.step("A block’s handle turns it into something else, duplicates and deletes it", async () => {
      const line = editor.getByText("Keep the receipt");
      await line.hover();
      const handle = t.page.getByRole("button", { name: "Drag to move, click for more" });
      await t.tap(handle);
      const menu = t.page.getByRole("menu");
      await t.see(menu.getByRole("menuitem", { name: "Duplicate" }));
      await shots("edit-handle");
      await t.tap(menu.getByRole("menuitem", { name: "Duplicate" }));
      await t.until(() => file().split("Keep the receipt").length === 3, { what: "the block to be duplicated" });
      await editor.getByText("Keep the receipt").nth(1).hover();
      await t.tap(handle);
      await t.tap(t.page.getByRole("menu").getByRole("menuitem", { name: "Delete" }));
      await t.until(() => file().split("Keep the receipt").length === 2, { what: "the copy to be deleted" });
      if (!file().includes("* Keep the receipt\n* Pack it again\n")) throw new Error("a list that ended as it began was rewritten");
      await editor.getByText("Or ask in chat.").hover();
      await t.tap(handle);
      await t.tap(t.page.getByRole("menu").getByRole("menuitem", { name: "Heading 3" }));
      await saved("### Questions go to support. Or ask in chat.");
    });
    await t.step("The generated section can’t be typed into or deleted, and comes through byte for byte", async () => {
      await t.see(editor.getByText("Generated · kept current from the code"));
      await t.page.keyboard.press(`${mod}+a`);
      await t.page.keyboard.press("Backspace");
      await t.see(editor.getByRole("listitem").filter({ hasText: "/returns" }).first());
      const kept = GUIDE.slice(GUIDE.indexOf("<!-- threadline:generated:start"), GUIDE.indexOf("<!-- threadline:generated:end -->") + 33);
      if (!file().includes(kept)) throw new Error("the generated section changed");
    });
    await t.step("Esc goes back to reading; a to-do ticks without opening the editor", async () => {
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await editor.count()) === 0, { what: "the editor to close" });
      const before = file();
      await t.tap(article.getByRole("checkbox").first());
      await t.until(() => file() !== before, { what: "the tick to reach the file" });
      if (file() !== before.replace("- [ ] Print the label", "- [x] Print the label")) throw new Error("ticking a box changed more than the box");
      if (await editor.count()) throw new Error("ticking a box opened the editor");
      await t.page.keyboard.press(`${mod}+k`);
      await t.see(t.page.getByRole("dialog"));
      await t.page.keyboard.press("Escape");
    });
    await t.step("Edits that never reached the file are offered back", async () => {
      const text = file().replace("Pack it again", "Pack it again, with the label on top");
      await t.page.evaluate(([repo, value]) => localStorage.setItem(`threadline.docs.draft:${repo}:docs/returns.md`, JSON.stringify({ text: value, at: Date.now() - 120_000 })), [t.repo, text]);
      await t.page.reload();
      await t.see(/Edits to this doc from 2m ago weren’t saved\./);
      await shots("edit-draft");
      await t.tap(t.page.getByRole("button", { name: "Restore them" }));
      await saved("Pack it again, with the label on top");
    });
    await t.step("A file changed on disk meanwhile is not overwritten", async () => {
      await t.tap(editor.getByText("with the label on top"));
      writeFileSync(join(t.repo, "docs", "returns.md"), `${file()}\nAdded in another editor.\n`);
      await t.page.keyboard.type("!");
      await t.see(/The file changed on disk\./);
      if (!file().endsWith("Added in another editor.\n")) throw new Error("the other editor's line was overwritten");
      await t.tap(t.page.getByRole("button", { name: "Use the file’s version" }));
      await t.see(article.getByText("Added in another editor."));
    });
  },
  "Edit a doc on a sparse app": async (t) => {
    const article = t.page.getByRole("article");
    await t.step("Open the pocket fixture’s README and type into it", async () => {
      await t.open(t.fixture("pocket"), { name: "docs", path: "README.md" });
      const before = readFileSync(join(t.repo, "README.md"), "utf8");
      await t.tap(article.getByRole("button", { name: "Edit" }));
      const editor = article.getByRole("textbox", { name: /^Editing / });
      await t.see(editor);
      await t.until(() => editor.evaluate((el) => document.activeElement === el), { what: "the caret to be in the editor" });
      await t.page.keyboard.type("Edited here. ");
      await t.until(() => readFileSync(join(t.repo, "README.md"), "utf8").includes("Edited here. "), { what: "the edit to reach the file" });
      await t.see(article.getByRole("status").filter({ hasText: /^Saved$/ }));
      const after = readFileSync(join(t.repo, "README.md"), "utf8");
      const [a, b] = [before.split("\n"), after.split("\n")];
      const changed = a.filter((l, i) => l !== b[i]).length;
      if (a.length !== b.length || changed !== 1 || !after.includes("Edited here. ")) throw new Error(`${changed} lines changed`);
      await t.page.keyboard.press("Escape");
      await t.see(article.getByText(/Edited here\./));
    });
  },

  "Open a very long doc": async (t) => {
    const sections = 3000;
    await t.step("A backend with 1,051 endpoints and a 3,000-section doc", async () => {
      await t.open(t.fixture("bigco", { files: { ...bigRepoFiles(), "docs/every-item-in-one-long-page.md": longDoc(sections) } }), { name: "docs" });
      await t.until(
        async () => {
          const v = await t.rpc("docs.get", { repo: t.repo });
          return v.generated.some((g) => g.page === "api" && g.items === BIG.endpoints) && v.docs.some((d) => d.path === "docs/every-item-in-one-long-page.md") && v.docs.some((d) => d.path === "threadline/reference/api/accounts.md");
        },
        { timeout: 90_000, what: "the docs and the reference pages" }, // why: the daemon reads 1,051 routes and writes 43 reference pages and the wiki before the list settles
      );
      await t.page.reload();
    });
    const main = t.page.locator("main");
    const nodes = () => t.page.evaluate(() => document.querySelectorAll("main *").length);
    await t.step("It opens without blocking the window", async () => {
      const row = main.getByRole("button", { name: "Every item, in one long page", exact: true });
      const stalls = [];
      // why: a busy CI runner can stall one opening; a page that really blocks does it after every reload.
      while (stalls.length < 3 && !stalls.some((ms) => ms <= STALL_BUDGET_MS)) {
        if (stalls.length) await t.open(t.repo, { name: "docs" });
        await t.see(row, 30_000);
        stalls.push(
          await longestStall(t.page, async () => {
            await t.tap(row);
            await t.see(main.getByRole("heading", { name: "Every item, in one long page", level: 1 }));
            await t.see(main.getByRole("heading", { name: "Section 1", exact: true }));
          }),
        );
      }
      console.log(`       longest stall: ${stalls.join(", ")} ms`);
      if (Math.min(...stalls) > STALL_BUDGET_MS) throw new Error(`opening the doc blocked the main thread for ${stalls.join(", ")} ms (budget ${STALL_BUDGET_MS})`);
      const n = await nodes();
      if (n > 8000) throw new Error(`${n} elements mounted for a doc that shows one screen of it`);
      await t.see(main.getByText(`60 of ${sections.toLocaleString("en-US")} rows`));
    });
    await t.step("Typing in the search does not draw the doc again", async () => {
      const stall = await longestStall(t.page, async () => {
        await main.getByLabel("Search titles and text").pressSequentially("section", { delay: 20 });
        await t.see(main.getByRole("region", { name: "Results" }).getByRole("button").first());
      });
      if (stall > STALL_BUDGET_MS) throw new Error(`typing blocked the main thread for ${stall} ms (budget ${STALL_BUDGET_MS})`);
      await main.getByLabel("Search titles and text").fill("");
    });
    await t.step("A link to a section far down lands on it", async () => {
      await t.tap(main.getByRole("button", { name: "Show 300 more rows" }));
      const stall = await longestStall(t.page, async () => {
        await t.tap(main.getByRole("link", { name: "Section 290", exact: true }));
        const heading = main.getByRole("heading", { name: "Section 290", exact: true });
        await t.see(heading);
        await t.until(async () => (await heading.boundingBox())?.y < 400, { what: "the heading in view" });
      });
      if (stall > STALL_BUDGET_MS) throw new Error(`jumping blocked the main thread for ${stall} ms (budget ${STALL_BUDGET_MS})`);
      const n = await nodes();
      if (n > 12_000) throw new Error(`${n} elements mounted after one jump`);
    });
    await t.step("Scrolling back up brings the earlier sections", async () => {
      await main.getByRole("heading", { name: "Section 290", exact: true }).hover();
      await t.page.mouse.wheel(0, -6000);
      await t.see(main.getByRole("heading", { name: "Section 285", exact: true }));
    });
    await t.step("The API reference is an index with a page per group, in the language of the repository's docs", async () => {
      await t.tap(main.getByRole("button", { name: "API 레퍼런스", exact: true }));
      await t.see(main.getByRole("heading", { name: "API 레퍼런스", level: 1 }));
      await t.see(main.getByText("엔드포인트 1,051개. FastAPI routes에서 읽었어요."));
      const stall = await longestStall(t.page, async () => {
        await t.tap(main.getByRole("link", { name: "accounts", exact: true }));
        await t.see(main.getByRole("heading", { name: "API · accounts", level: 1 }));
      });
      if (stall > STALL_BUDGET_MS) throw new Error(`opening a group blocked the main thread for ${stall} ms (budget ${STALL_BUDGET_MS})`);
      await t.see(main.getByText("accounts 묶음의 엔드포인트 25개."));
      await t.see(main.locator("aside").getByRole("button", { name: "accounts", exact: true }));
    });
    await t.step("Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(main.getByRole("heading", { name: "API · accounts", level: 1 }));
    });
  },

  "Read long documents": async (t) => {
    const article = t.page.getByRole("article");
    const outline = t.page.getByRole("complementary", { name: "About this doc" }).getByRole("navigation", { name: "On this page" });
    const current = () => outline.locator('[aria-current="location"]').innerText();
    const sideways = () => t.page.evaluate(() => {
      const pane = document.querySelector("article").closest('[class*="main"]');
      return Math.max(pane.scrollWidth - pane.clientWidth, document.documentElement.scrollWidth - window.innerWidth);
    });
    const go = async (doc) => {
      await t.page.evaluate(([repo, path]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "docs", path })), [t.repo, doc.path]);
      await t.page.reload();
      await t.see(article.getByRole("heading", { name: doc.title, level: 1 }), 30_000);
      const over = await sideways();
      if (over > 0) throw new Error(`${doc.path} makes the page ${over}px wider than its pane`);
    };
    /** Full lines of the doc's paragraphs hold between `min` and `max` characters and never end inside a Korean word. */
    const measured = async (min, max) => {
      const { full, split } = await t.page.evaluate(linesOf);
      if (split.length) throw new Error(`a Korean word is cut between lines: ${split[0]}`);
      if (full.length < 4) throw new Error(`only ${full.length} full lines to measure`);
      const average = Math.round(full.reduce((a, b) => a + b, 0) / full.length);
      if (average < min || average > max) throw new Error(`a line holds ${average} characters (${min} to ${max} reads well)`);
    };
    await t.step("A long Korean doc: a line is easy to follow and no word is cut", async () => {
      await t.open(t.fixture("bigco", { files: readingFiles() }), { name: "docs", path: READING.korean.path });
      await go(READING.korean);
      await measured(45, 70);
      const gaps = await article.getByRole("heading", { level: 2 }).nth(1).evaluate((h) => {
        const box = h.getBoundingClientRect();
        return { above: box.top - h.previousElementSibling.getBoundingClientRect().bottom, below: h.nextElementSibling.getBoundingClientRect().top - box.bottom };
      });
      if (gaps.above < gaps.below * 2) throw new Error(`a heading sits ${gaps.above}px below what came before and ${gaps.below}px above its own text`);
    });
    await t.step("On this page follows the reader and takes them to a heading", async () => {
      await t.see(outline);
      await t.until(async () => (await current()) === "1. 배경과 목표", { what: "the first heading to be marked" });
      await article.getByRole("heading", { name: "3. 전체 흐름", exact: true }).evaluate((h) => {
        const pane = h.closest('[class*="main"]');
        pane.scrollTop += h.getBoundingClientRect().top - pane.getBoundingClientRect().top - 60;
      });
      await t.until(async () => (await current()) === "3. 전체 흐름", { what: "the outline to follow the scroll" });
      await t.tap(outline.getByRole("button", { name: "5. 되돌리는 방법", exact: true }));
      const heading = article.getByRole("heading", { name: "5. 되돌리는 방법", exact: true });
      await t.until(async () => (await heading.boundingBox()).y < 200, { what: "the heading picked to be at the top" });
      if ((await current()) !== "5. 되돌리는 방법") throw new Error(`the outline marks ${await current()}`);
    });
    await t.step("A long outline scrolls in its own place, and the doc's properties stay in view", async () => {
      await t.page.setViewportSize({ width: 1440, height: 640 });
      const about = t.page.getByRole("complementary", { name: "About this doc" });
      const type = about.getByRole("button", { name: "Change type" });
      const list = outline.getByRole("list");
      await t.until(async () => list.evaluate((el) => el.scrollHeight > el.clientHeight + 20), { what: "the outline to be longer than its place" });
      if ((await type.boundingBox()).y > 560) throw new Error("the doc's type is below the fold");
      await t.tap(type);
      const menu = await t.page.getByRole("menu", { name: "Change type" }).boundingBox();
      if (menu.y < 0 || menu.y + menu.height > 640 || menu.height < 120) throw new Error(`the menu runs from ${Math.round(menu.y)} to ${Math.round(menu.y + menu.height)} in a 640px window`);
      await t.page.keyboard.press("Escape");
      await t.page.setViewportSize({ width: 1440, height: 900 });
    });
    await t.step("A link inside the doc lands on its heading", async () => {
      await article.getByRole("link", { name: "용어 정리", exact: true }).click();
      const heading = article.getByRole("heading", { name: "2. 용어 정리", exact: true });
      await t.until(async () => (await heading.boundingBox()).y < 200, { what: "the heading linked to" });
    });
    await t.step("Wide tables scroll inside themselves and say there is more", async () => {
      await go(READING.tables);
      const wide = article.getByRole("group", { name: "Table" });
      if ((await wide.count()) !== 1) throw new Error(`${await wide.count()} tables scroll; only the nine-column one is wider than the text`);
      await wide.scrollIntoViewIfNeeded();
      await t.until(async () => (await wide.getAttribute("data-more")) === "end", { what: "the right edge to fade" });
      await wide.evaluate((el) => (el.scrollLeft = el.scrollWidth));
      await t.until(async () => (await wide.getAttribute("data-more")) === "start", { what: "the left edge to fade once at the end" });
      const bar = await wide.evaluate((el) => el.offsetHeight - el.clientHeight);
      const overlay = await t.page.evaluate(() => { const d = document.createElement("div"); d.className = document.querySelector("[data-scroll-x]").className; d.style.cssText = "width:40px;height:40px;overflow:scroll"; document.body.append(d); const n = d.offsetHeight - d.clientHeight; d.remove(); return n === 0; });
      if (!overlay && bar < 8) throw new Error("the table that scrolls shows no scrollbar");
      const cell = await wide.getByRole("cell", { name: "중앙 물류센터 1층" }).evaluate((el) => Math.round(el.getBoundingClientRect().height));
      if (cell > 64) throw new Error(`a row of short values is ${cell}px tall`);
      if ((await sideways()) > 0) throw new Error("the page scrolls sideways with the table");
    });
    await t.step("Code says its language, and a long block starts folded", async () => {
      await go(READING.code);
      await t.see(article.getByText("json", { exact: true }));
      const more = article.getByRole("button", { name: "Show all 137 lines" });
      const block = () => more.or(article.getByRole("button", { name: "Show fewer lines" })).locator("xpath=..").evaluate((el) => Math.round(el.getBoundingClientRect().height));
      if ((await block()) > 520) throw new Error(`the folded block is ${await block()}px tall`);
      await t.tap(more);
      await t.until(async () => (await block()) > 2000, { what: "the block to open" });
      await t.tap(article.getByRole("button", { name: "Show fewer lines" }));
      await t.until(async () => (await block()) < 520, { what: "the block to fold" });
    });
    await t.step("An English README", async () => {
      await go(READING.readme);
      await measured(65, 105);
      const lines = await article.locator("td code", { hasText: "ALLOWED_DIFFERENCE" }).evaluate((el) => new Set([...el.querySelectorAll("span")].map((c) => Math.round(c.getBoundingClientRect().top))).size);
      if (lines !== 1) throw new Error(`a setting's name is cut over ${lines} lines in a table of three columns`);
    });
    await t.step("Solarized dark, in Korean", async () => {
      await t.lang("ko");
      await t.theme("solarized-dark");
      await t.see(t.page.getByRole("navigation", { name: "이 문서의 목차" }).getByRole("button", { name: "Getting started" }));
    });
    await t.step("A narrow window keeps the outline above the doc", async () => {
      await t.page.setViewportSize({ width: 1180, height: 800 });
      const fold = article.getByRole("navigation", { name: "이 문서의 목차" });
      await t.tap(fold.getByRole("button", { name: /^이 문서의 목차/ }));
      await t.tap(fold.getByRole("button", { name: "Configuration", exact: true }));
      const heading = article.getByRole("heading", { name: "Configuration" });
      await t.until(async () => (await heading.boundingBox()).y < 200, { what: "the heading picked" });
      if ((await sideways()) > 0) throw new Error("the page scrolls sideways");
    });
  },
  "Read a short README": async (t) => {
    await t.step("The title is the first thing under the doc's path", async () => {
      await t.open(t.fixture("pocket"), { name: "docs", path: "README.md" });
      const title = t.page.getByRole("article").getByRole("heading", { name: "Pocket", level: 1 });
      await t.see(title);
      const from = await title.evaluate((h) => h.getBoundingClientRect().top - h.closest('[class*="main"]').getBoundingClientRect().top);
      if (from > 90) throw new Error(`the title starts ${Math.round(from)}px down the pane`);
    });
    await t.step("Two headings don't need an outline, and the properties stay beside the doc", async () => {
      await t.see(t.page.getByRole("complementary", { name: "About this doc" }).getByRole("button", { name: "Change type" }));
      if (await t.page.getByRole("navigation", { name: "On this page" }).count()) throw new Error("an outline of two headings");
    });
  },
  "Endpoints as a list in the reference": async (t) => {
    const group = "threadline/reference/api/ledger-entries.md";
    const main = t.page.locator("main");
    const list = main.locator("[data-doc-endpoints]").first();
    const rows = list.getByRole("listitem");
    /** Every mounted row: its height, whether its path is one line, and whether anything sticks out of the list. */
    const measure = () =>
      list.evaluate((el) => ({
        over: el.scrollWidth - el.clientWidth,
        tallest: Math.max(...[...el.children].map((r) => r.getBoundingClientRect().height)),
        paths: Math.max(...[...el.children].map((r) => r.children[1]?.getBoundingClientRect().height ?? 0)),
        outside: [...el.querySelectorAll("*")].filter((n) => n.getBoundingClientRect().right > el.getBoundingClientRect().right + 1).length,
      }));
    const fits = async (what) => {
      const m = await measure();
      if (m.over > 1 || m.outside > 0) throw new Error(`${what}: the list runs ${m.over}px past its pane (${m.outside} elements outside)`);
      if (m.paths > 24) throw new Error(`${what}: a path wraps (${m.paths}px tall)`);
      if (m.tallest > 110) throw new Error(`${what}: a row is ${m.tallest}px tall`);
    };
    await t.step("A backend whose biggest group has 120 endpoints", async () => {
      const files = bigRepoFiles();
      files["app/ledger_entries/__init__.py"] = "";
      files["app/ledger_entries/router.py"] = wideGroup();
      files["app/main.py"] += "\nfrom app.ledger_entries.router import router as ledger_entries\n\napp.include_router(ledger_entries)\n";
      await t.open(t.fixture("bigco", { files }), { name: "docs" });
      await t.until(
        async () => {
          const v = await t.rpc("docs.get", { repo: t.repo });
          return !v.reading_code && v.wiki.length > 0 && v.docs.some((d) => d.path === group);
        },
        { timeout: 90_000, what: "the reference pages and the wiki" }, // why: the daemon reads 1,171 routes and writes 44 reference pages and the wiki before the group exists
      ); // why: the daemon reads 1,171 routes and writes 44 reference pages before the group exists
      await t.open(t.repo, { name: "docs", path: group });
      await t.see(main.getByRole("heading", { name: "API · ledger_entries", level: 1 }), 60_000); // why: the first read of a 115-doc list on a shared runner takes most of this
    });
    await t.step("One row per endpoint: method, whole path, summary", async () => {
      await t.see(rows.first());
      if ((await main.getByRole("table").count()) > 0 && (await main.getByRole("columnheader", { name: "Summary" }).count()) > 0) throw new Error("the endpoints are still a table");
      const first = rows.first();
      await t.see(first.getByText("/ledger-entries/settlement-periods/{period_id}/adjustments/{adjustment_id}/approval-steps/step-1", { exact: true }).or(first.locator('[title$="/approval-steps/step-1"]')).first());
      await t.see(first.getByText(/승인 단계를 확인하고/));
      await fits("1440");
    });
    await t.step("Sixty rows, then the rest when asked", async () => {
      if ((await rows.count()) !== 60) throw new Error(`${await rows.count()} rows mounted, expected 60`);
      await t.see(main.getByText(/^60 of 120 (rows|endpoints)$/));
      await t.tap(main.getByRole("button", { name: /^Show 60 more/ }));
      await t.until(async () => (await rows.count()) === 120, { what: "all 120 rows" });
      await fits("120 rows");
    });
    await t.step("A path links to its endpoint further down", async () => {
      const path = await rows.nth(1).locator("[title]").first().getAttribute("title");
      await t.tap(rows.nth(1).getByRole("link"));
      await t.until(async () => ((await main.getByRole("heading", { name: new RegExp(`${path.split("/").pop()}$`) }).first().boundingBox())?.y ?? 9999) < 400, { what: `the heading of ${path} in view` });
    });
    await t.step("Narrow and wide windows, Korean, dark", async () => {
      const size = t.page.viewportSize();
      await t.lang("ko");
      await t.theme("dark");
      for (const [w, h] of [[1024, 800], [1728, 1084]]) {
        await t.page.setViewportSize({ width: w, height: h });
        await t.see(rows.first());
        await fits(String(w));
      }
      if (size) await t.page.setViewportSize(size);
    });
    await t.step("A wiki page lists its entry points the same way", async () => {
      await t.lang("en");
      const v = await t.rpc("docs.get", { repo: t.repo });
      const area = v.wiki.find((w) => w.kind === "area" && w.path.endsWith("/ledger-entries.md") || w.kind === "area" && w.title === "ledger_entries") ?? v.wiki.find((w) => w.kind === "area");
      await t.open(t.repo, { name: "docs", path: area.path });
      await t.see(rows.first(), 30_000);
      await fits("wiki");
    });
  },

  "Docs counts agree": async (t) => {
    const main = t.page.locator("main");
    const num = (s) => Number(String(s).replaceAll(",", ""));
    let score;
    await t.step("A backend with 42 domains and 100+ docs", async () => {
      await t.open(t.fixture("bigco", { files: bigRepoFiles() }), { name: "docs" });
      await t.until(
        async () => {
          const v = await t.rpc("docs.get", { repo: t.repo });
          score = v.score;
          return !v.reading_code && v.wiki.length > 0 && v.generated.length > 0;
        },
        { timeout: 90_000, what: "the reference pages and the wiki" }, // why: the daemon reads 1,051 routes and writes 43 reference pages and the wiki before the counts settle
      );
      await t.page.reload();
    });
    await t.step("The strip and the health view count the same docs", async () => {
      const strip = t.page.getByRole("toolbar", { name: "Docs health" });
      await t.see(strip.getByText(/^[\d,]+ docs$/), 60_000); // why: the first read of a 113-doc list with its score on a shared runner
      const total = num((await strip.getByText(/^[\d,]+ docs$/).textContent()).split(" ")[0]);
      await t.tap(strip.getByRole("button", { name: /^Docs health \d+ of 100/ }));
      await t.see(main.getByRole("heading", { name: "Docs health" }));
      const line = await main.getByTestId("docs-unscored").textContent();
      const some = /^([\d,]+) of ([\d,]+) docs are scored/.exec(line);
      const all = /^All ([\d,]+) docs are scored/.exec(line);
      if (!some && !all) throw new Error(`the health view doesn't say how many docs it scores: ${line}`);
      const scored = num((some ?? all)[1]);
      if (num((some ?? all)[some ? 2 : 1]) !== total) throw new Error(`the strip says ${total} docs, the health view: ${line}`);
      const parts = main.getByRole("region", { name: "Breakdown" });
      for (const part of ["Freshness", "Copies", "Orphans"]) {
        const text = await parts.getByRole("listitem").filter({ hasText: part }).textContent();
        const of = /of ([\d,]+) scored docs/.exec(text);
        if (!of || num(of[1]) !== scored) throw new Error(`${part} counts other docs than the ${scored} scored: ${text}`);
      }
    });
    await t.step("What is scored is called what the Map calls it", async () => {
      if (score.source !== "domains") throw new Error(`expected domains, got ${score.source}`);
      await t.see(main.getByText(`Scored per domain, ${score.areas.length} domains`));
      await t.see(main.getByRole("region", { name: "Breakdown" }).getByText(new RegExp(`of ${score.areas.length} domains have`)));
    });
    await t.step("Gaps are groups of what is missing, worst first, that open to their areas", async () => {
      const gaps = main.getByRole("region", { name: "Gaps" });
      await t.see(gaps.locator(":scope > ul > li").first());
      const labels = await gaps.locator(":scope > ul > li").evaluateAll((list) => list.map((li) => li.getAttribute("aria-label")));
      if (new Set(labels).size !== labels.length || labels.length > 12) throw new Error(`groups: ${labels.join(" | ")}`);
      if (!labels.some((l) => /^Domains with no /.test(l ?? ""))) throw new Error(`no group names what is missing: ${labels.join(" | ")}`);
      const group = gaps.getByRole("listitem", { name: labels.find((l) => /^Domains with no /.test(l ?? "")), exact: true });
      const head = group.getByRole("button").first();
      if ((await head.getAttribute("aria-expanded")) !== "true") await t.tap(head);
      const areas = group.getByRole("listitem");
      await t.see(areas.first());
      const n = await areas.count();
      if (n > 9) throw new Error(`${n} rows mounted in a group capped at 8`);
      for (let i = 0; i < Math.min(n, 8); i++) {
        const row = areas.nth(i);
        if ((await row.getAttribute("aria-label")) === null) continue;
        const names = await row.getByRole("button").evaluateAll((list) => list.map((b) => b.textContent.trim()).filter((x) => /^Draft/.test(x)));
        if (new Set(names).size !== names.length) throw new Error(`an area repeats an action: ${names.join(", ")}`);
        if (!/\d+ of 100/.test(await row.textContent())) throw new Error("an area's dot has no score beside it");
      }
      await t.tap(group.getByRole("checkbox", { name: "Choose all" }));
      await t.see(group.getByRole("button", { name: /^Draft for the \d+ chosen$/ }));
      await t.tap(group.getByRole("checkbox", { name: "Choose all" }));
    });

    await t.step("The wiki overview counts domains and areas apart", async () => {
      const domains = await t.rpc("domains.get", { repo: t.repo });
      await t.tap(main.getByRole("tab", { name: "Wiki" }));
      await t.tap(main.getByRole("region", { name: "Start here" }).getByRole("button").first());
      const glance = main.getByRole("table").first();
      await t.see(glance.getByRole("columnheader", { name: "값" }), 30_000);
      const cells = await glance.getByRole("row").evaluateAll((rows) => rows.map((r) => [...r.children].map((c) => c.textContent.trim())));
      const count = cells.find((r) => r[0] === "도메인")?.[1];
      const total = domains.areas.reduce((sum, a) => sum + a.domains.length, 0);
      if (num(count) !== total) throw new Error(`the wiki says ${count} domains, the Map has ${total}`);
      if (cells.some((r) => r[0] === "영역" && num(r[1]) === total && domains.areas.length !== total)) throw new Error("domains are still counted as areas");
      if (cells[0].some((c) => c === "")) throw new Error("the table has an empty header cell");
    });
    await t.step("Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(main.getByRole("tab", { name: "위키" }), 60_000); // why: changing the theme reloads the page and the 113-doc list with it
    });
  },

  "A database reference in groups": async (t) => {
    const main = t.page.locator("main");
    const index = "threadline/reference/database.md";
    const group = "threadline/reference/database/settlement-ledger.md";
    const first = "settlement_adjustment_approval_history_00";
    let view;
    await t.step("A backend with 528 tables in 54 folders, some temporary", async () => {
      await t.open(t.fixture("bigco", { files: { ...bigRepoFiles(), ...bigDatabaseFiles() } }), { name: "docs" });
      await t.until(
        async () => {
          view = await t.rpc("docs.get", { repo: t.repo });
          return !view.reading_code && view.generated.some((g) => g.page === "database" && g.items > 400) && view.docs.some((d) => d.path === group);
        },
        { timeout: 120_000, what: "the database reference and its pages" }, // why: the daemon reads 528 models and 1,051 routes and writes about 100 reference pages before the group exists
      );
    });
    await t.step("The reference is an index: a row per group and every table one link away", async () => {
      await t.open(t.repo, { name: "docs", path: index });
      await t.see(main.getByRole("heading", { name: "데이터베이스 레퍼런스", level: 1 }), 60_000); // why: the first read of a 170-file docs list on a shared runner
      await t.see(main.getByRole("link", { name: "settlement_ledger", exact: true }));
      if ((await main.locator("article h2").count()) > 0) throw new Error("the index still holds table sections");
      await t.tap(main.getByRole("button", { name: /^이름순으로 본 테이블 \d+개$/ }));
      await t.see(main.getByRole("link", { name: first, exact: true }));
    });
    await t.step("Parts don't count as documents and fold under the page", async () => {
      const whole = view.docs.filter((d) => !/^threadline\/reference\/[^/]+\/[^/]+\.md$/.test(d.path)).length;
      await t.see(t.page.getByRole("toolbar", { name: "Docs health" }).getByText(`${whole} docs`, { exact: true }));
      const scored = view.score.parts.find((p) => p.part === "freshness").of;
      if (scored > whole) throw new Error(`${scored} docs are scored but only ${whole} documents exist`);
      if (view.score.broken.some((b) => b.target.includes("reference/database.md#"))) throw new Error("a link to a table's old place on the single page is reported as broken");
    });
    await t.step("A group page: one row per column, only the facts there are", async () => {
      await t.tap(main.getByRole("link", { name: "settlement_ledger", exact: true }));
      await t.see(main.getByRole("heading", { name: "데이터베이스 · settlement_ledger", level: 1 }), 30_000);
      await t.see(main.getByRole("heading", { name: first, level: 2 }));
      const list = main.locator("[data-doc-fields]").first();
      const rows = list.getByRole("listitem");
      await t.see(rows.filter({ hasText: "id" }).filter({ hasText: "Integer" }).filter({ hasText: "PK" }).first());
      await t.see(rows.filter({ hasText: "approval_state" }).filter({ hasText: "기본값" }).filter({ hasText: "waiting" }));
      await t.see(rows.filter({ hasText: "FK" }).getByRole("link", { name: "inventory_adjustment_approval_history_00.id" }));
      const plain = rows.filter({ hasText: "approved_at" });
      if (!/널 허용/.test(await plain.textContent())) throw new Error("a nullable column doesn't say so");
      const m = await list.evaluate((el) => ({ over: el.scrollWidth - el.clientWidth, tallest: Math.max(...[...el.children].map((r) => r.getBoundingClientRect().height)), cells: document.querySelectorAll("article td:empty").length }));
      if (m.over > 1 || m.tallest > 80 || m.cells > 0) throw new Error(`the column list doesn't fit: ${JSON.stringify(m)}`);
    });
    await t.step("A temporary table has no marker in its name, and tables without columns are one fold", async () => {
      const heads = await main.locator("article h2").allTextContents();
      if (heads.some((h) => h.startsWith("#"))) throw new Error(`a heading keeps the marker: ${heads.find((h) => h.startsWith("#"))}`);
      const text = await t.rpc("docs.read", { repo: t.repo, path: group });
      if (!/settlement_picked_rows/.test(text) || /#settlement_picked_rows/.test(text) || !/`임시 테이블`/.test(text)) throw new Error("the temporary table isn't named without its marker and tagged");
    });
    await t.step("A key follows to the other group's page", async () => {
      await t.tap(main.locator("[data-doc-fields]").first().getByRole("link", { name: "inventory_adjustment_approval_history_00.id" }));
      await t.see(main.getByRole("heading", { name: "데이터베이스 · inventory_ledger", level: 1 }), 30_000);
      await t.until(async () => ((await main.getByRole("heading", { name: "inventory_adjustment_approval_history_00", level: 2 }).boundingBox())?.y ?? 9999) < 500, { what: "the table the key points at, in view" });
    });
    await t.step("An old link to the single page lands on the table", async () => {
      await t.open(t.repo, { name: "docs", path: index, anchor: first });
      await t.see(main.getByRole("heading", { name: "데이터베이스 · settlement_ledger", level: 1 }), 60_000); // why: a full reload of the docs list, then the hop from the index to the part
      await t.see(main.getByRole("heading", { name: first, level: 2 }));
    });
    await t.step("Korean, dark, narrow and wide", async () => {
      const size = t.page.viewportSize();
      await t.lang("ko");
      await t.theme("dark");
      for (const [w, h] of [[1024, 800], [1728, 1084]]) {
        await t.page.setViewportSize({ width: w, height: h });
        const list = main.locator("[data-doc-fields]").first();
        await t.see(list.getByRole("listitem").first(), 60_000); // why: changing the theme reloads the page and the docs list with it
        const over = await list.evaluate((el) => el.scrollWidth - el.clientWidth);
        if (over > 1) throw new Error(`the column list runs ${over}px past its pane at ${w}`);
      }
      if (size) await t.page.setViewportSize(size);
    });
  },
};
