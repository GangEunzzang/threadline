import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "../lib/repo.mjs";
import { richShop } from "../lib/rich.mjs";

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
      await t.tap(t.page.getByRole("button", { name: "1 may be out of date" }));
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
      await richShop(t, { stages: false });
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
      await t.tap(t.page.getByRole("button", { name: "Tidy", exact: true }));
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
      await t.tap(t.page.getByRole("button", { name: "1 repo meta hidden" }));
      await t.see(t.page.getByRole("region", { name: "Repo meta" }).getByText("MIT License"));
      await t.tap(t.page.getByRole("button", { name: "Hide repo meta" }));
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
      await t.see(account.getByText("No how-to", { exact: true }));
    });
    await t.step("Draft this on Account's missing how-to", async () => {
      const reply = docsBlock([{ path: "docs/account/how-to.md", reason: "Account had no how-to", content: "# How to see past orders\n\n1. Sign in.\n2. Open Order history.\n" }]);
      t.scenario([{ mode: "plan", match: "\"Account\" area", text: reply, result: reply }]);
      const account = t.page.getByRole("region", { name: "Gaps" }).getByRole("listitem", { name: /^Account: \d+ of 100/ });
      await t.tap(account.getByRole("listitem").filter({ hasText: "No how-to" }).getByRole("button", { name: "Draft this" }));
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
      await t.tap(t.page.getByRole("menuitem", { name: "Reference", exact: true }));
      await t.until(() => existsSync(join(t.repo, "threadline/docs.json")) && JSON.parse(readFileSync(join(t.repo, "threadline/docs.json"), "utf8")).docs.some((d) => d.path === "docs/runbooks/deploy.md" && d.purpose === "reference" && d.purpose_by === "hand"), { what: "the purpose in threadline/docs.json" });
      await t.see(t.page.getByRole("region", { name: "Reference" }).getByRole("button", { name: "Deploy" }));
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
      await t.see(gaps.getByRole("button", { name: "Draft this" }).first());
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Docs health" }));
    });
  },
};
