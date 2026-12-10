const docsBlock = (changes) => "One doc describes the cart total.\n\n```docs\n" + JSON.stringify(changes) + "\n```";

export default {
  "Read a doc": async (t) => {
    await t.open(t.fixture(), { name: "docs" });
    await t.step("The docs are listed", async () => {
      await t.see(t.page.getByRole("treeitem").filter({ hasText: /checkout/i }).first());
      await t.see(t.page.getByRole("treeitem").filter({ hasText: /README|Shop/ }).first());
    });
    await t.step("Open checkout.md", async () => {
      await t.tap(t.page.getByRole("button", { name: "Checkout", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Checkout" }));
      await t.see("Each line is price times quantity.");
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
};
