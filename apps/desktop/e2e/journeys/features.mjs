export default {
  "Start a feature from the list": async (t) => {
    const repo = t.fixture();
    await t.step("Open the shop repository", async () => {
      await t.open(repo);
      await t.see("Start your first feature");
    });
    await t.step("Describe a new feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "New feature" }).first());
      await t.page.locator("textarea").first().fill("Show the cart count in the header\nCustomers should see how many items are in the cart.");
    });
    await t.step("Start the spec", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start spec" }));
      await t.see(t.page.getByText("Show the cart count in the header").first());
    });
    await t.step("Back on the list it shows as in progress", async () => {
      await t.nav("Features");
      await t.see("Show the cart count in the header");
      const list = await t.rpc("features.list", { repo: t.repo });
      if (list.length !== 1) throw new Error(`expected 1 feature, found ${list.length}`);
    });
  },
};
