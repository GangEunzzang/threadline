import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { richShop } from "../lib/rich.mjs";

const docsBlock = (changes) => "One doc describes the cart total.\n\n```docs\n" + JSON.stringify(changes) + "\n```";

/** A filter that hides every doc also closes the one that was open. */
async function noDocOpen(t) {
  await t.until(async () => (await t.page.locator("article code").count()) === 0 && !(await t.page.locator("article h1").count()), { what: "the open doc to close" });
}

export default {
  "Read a doc": async (t) => {
    await t.open(t.fixture(), { name: "docs" });
    await t.step("The docs are listed", async () => {
      await t.see(t.page.getByRole("region", { name: "Unsorted" }).getByRole("button", { name: "Checkout", exact: true }));
      await t.see(t.page.getByRole("region", { name: "Engineering" }).getByRole("button", { name: "Shop", exact: true }));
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
    await t.step("7 days keeps the docs committed this week", async () => {
      await t.tap(t.page.getByRole("tab", { name: "7 days" }));
      await t.see(t.page.getByRole("region", { name: "Unsorted" }).getByRole("button", { name: "Checkout", exact: true }));
      await t.tap(t.page.getByRole("tab", { name: "Any time" }));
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

  "Docs grouped by kind on the tree": async (t) => {
    await t.step("Northwind with a shipped feature", async () => {
      await richShop(t);
      await t.nav("Docs");
      await t.see(t.page.getByRole("region", { name: "Engineering" }).getByText("Architecture"), 15_000);
    });
    await t.step("Kinds, with the shipped feature's doc under Product", async () => {
      await t.see(t.page.getByRole("region", { name: "Product" }).getByText(/FEAT-1/).first());
      await t.see(t.page.getByRole("region", { name: "Changelog" }).getByText("Changelog").first());
      await t.see(t.page.getByRole("region", { name: "Unsorted" }).getByText("Gift wrapping"));
    });
    await t.step("A screen shows only its docs", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Checkout/ }));
      await t.see(t.page.getByText("Checkout screens").first());
      if (await t.page.getByRole("button", { name: "Architecture", exact: true }).count()) throw new Error("a repository doc shows under Checkout");
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Everything/ }));
    });
    await t.step("File the unsorted doc under Product", async () => {
      await t.tap(t.page.getByRole("region", { name: "Unsorted" }).getByRole("button", { name: "File under…" }));
      await t.tap(t.page.getByRole("group", { name: "Kind" }).getByRole("menuitem", { name: "Product" }));
      await t.until(async () => (await t.rpc("repo.setup", { repo: t.repo })).config.filed?.["doc:docs/notes/gift-wrap.md"] === "kind:product", { what: "the filing in threadline/config.json" });
      await t.see(t.page.getByRole("region", { name: "Product" }).getByText("Gift wrapping"));
      if (await t.page.getByRole("region", { name: "Unsorted" }).count()) throw new Error("Unsorted still shows");
    });
    await t.step("Dark, in Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(t.page.getByRole("region", { name: "엔지니어링" }));
    });
  },

  "A screen with no docs": async (t) => {
    const tree = t.page.getByRole("navigation", { name: "Areas and screens" });
    await t.step("An Expo app whose docs sit under no screen, last committed two months ago", async () => {
      const old = `${Math.floor(Date.now() / 1000) - 60 * 86_400} +0000`;
      Object.assign(process.env, { GIT_AUTHOR_DATE: old, GIT_COMMITTER_DATE: old });
      let repo;
      try {
        repo = t.fixture("pocket");
      } finally {
        delete process.env.GIT_AUTHOR_DATE;
        delete process.env.GIT_COMMITTER_DATE;
      }
      await t.open(repo, { name: "docs" });
      await t.see(t.page.getByRole("region", { name: "Engineering" }).getByRole("button", { name: "Pocket", exact: true }));
    });
    await t.step("Every screen shows its count, long names cut short", async () => {
      await t.see(tree.getByRole("button", { name: /^Budget \(money left.*0$/ }));
      const sideways = await tree.evaluate((n) => n.scrollWidth > n.clientWidth);
      if (sideways) throw new Error("the tree scrolls sideways");
    });
    await t.step("Pick a screen with no docs", async () => {
      await t.tap(tree.getByRole("button", { name: /^Budget/ }));
      await t.see("No docs for this screen yet");
      await t.see(t.page.getByRole("button", { name: "Show all docs" }));
      await noDocOpen(t);
    });
    await t.step("File a doc here", async () => {
      await t.tap(t.page.getByRole("button", { name: "File a doc here…" }));
      await t.tap(t.page.getByRole("menuitem", { name: "Pocket Mobile — architecture" }));
      await t.until(async () => (await t.rpc("repo.setup", { repo: t.repo })).config.filed?.["doc:mobile/ARCHITECTURE.md"] === "screen:budget", { what: "the filing in threadline/config.json" });
      await t.see(t.page.getByRole("button", { name: "Pocket Mobile — architecture", exact: true }));
      await t.see(tree.getByRole("button", { name: /^Budget.*1$/ }));
    });
    await t.step("Back to everything; the highlight follows", async () => {
      await t.tap(tree.getByRole("button", { name: /^Everything/ }));
      const current = await tree.locator("[aria-current=true]").allTextContents();
      if (current.length !== 1 || !current[0].startsWith("Everything")) throw new Error(`highlighted: ${current.join(", ")}`);
    });
    await t.step("A filter that leaves nothing says so", async () => {
      await t.tap(t.page.getByRole("tab", { name: "7 days" }));
      await t.see("Nothing changed in 7 days");
      await noDocOpen(t);
      await t.tap(t.page.getByRole("button", { name: "Clear filters" }));
      await t.see(t.page.getByRole("button", { name: "Pocket", exact: true }));
    });
    await t.step("Hide empty screens", async () => {
      await t.tap(tree.getByRole("button", { name: "Hide empty screens" }));
      await t.see(tree.getByRole("button", { name: /^Budget/ }));
      if (await tree.getByRole("button", { name: /^Categories/ }).count()) throw new Error("an empty screen still shows");
      await t.tap(tree.getByRole("button", { name: "Hide empty screens" }));
      await t.see(tree.getByRole("button", { name: /^Categories/ }));
    });
    await t.step("Dark, in Korean", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(tree.or(t.page.getByRole("navigation", { name: "영역과 화면" })).getByRole("button", { name: /^Categories/ }));
      await t.see("이 화면의 문서 없음");
    });
  },
};
