async function passingRun(t) {
  await t.rpc("map.run", { repo: t.repo, screen: "home" });
  await t.until(async () => {
    const runs = await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null });
    return runs.some((r) => r.finished_ms && r.exit_code === 0);
  }, { what: "the home run to pass" });
}

export default {
  "Run a screen's journeys": async (t) => {
    await t.open(t.fixture(), { name: "map" });
    await t.step("See the shop's screens", async () => {
      await t.see(t.page.getByText("Home", { exact: true }));
      await t.see("Not run yet");
    });
    await t.step("Run the Home screen", async () => {
      await t.tap(t.page.getByRole("button", { name: "Run", exact: true }));
      await t.see(t.page.getByText("Passing", { exact: true }), 20_000);
    });
    await t.step("The run opens with its step", async () => {
      await t.see(t.page.getByText("1 of 1 step", { exact: false }).first());
      await t.see(t.page.getByText("Open the page").first());
    });
    await t.step("Open its runs", async () => {
      const row = t.page.getByRole("button", { name: /journey/ }).first();
      if ((await row.getAttribute("aria-expanded")) !== "true") await t.tap(row);
      await t.tap(t.page.getByRole("tab", { name: "Runs" }));
      await t.see("1 of 1 passed");
      await t.see(t.page.getByText("Open the page").first());
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByText("통과", { exact: true }));
    });
  },

  "Draft the map from code": async (t) => {
    await t.open(t.fixture("shop", { drop: ["threadline/map.json"] }), { name: "map" });
    await t.step("An empty map offers a draft", async () => {
      await t.see("Map your app’s screens");
    });
    await t.step("Draft it from the code", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft the map from code" }));
      const json = await t.see(t.page.getByLabel("Map as JSON"), 15_000);
      if (!(await json.inputValue()).includes('"index.html"')) throw new Error("the draft has no index.html screen");
    });
    await t.step("Save the draft", async () => {
      await t.tap(t.page.getByRole("button", { name: "Save map" }));
      await t.see(t.page.getByRole("button", { name: "Edit map" }));
      await t.see(t.page.getByText("Not run yet", { exact: true }));
      const map = await t.rpc("map.get", { repo: t.repo });
      if (!map.exists) throw new Error("threadline/map.json was not written");
    });
  },

  "Click through the prototype": async (t) => {
    await t.open(t.fixture(), { name: "map" });
    await t.step("A screen has a passing run", async () => {
      await passingRun(t);
      await t.page.reload();
      await t.see(t.page.getByText("Passing", { exact: true }));
    });
    await t.step("Open the prototype", async () => {
      await t.tap(t.page.getByRole("button", { name: "Prototype" }));
      await t.see(t.page.getByRole("dialog").getByText("Open the page").first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Passing", { exact: true }));
    });
  },
};
