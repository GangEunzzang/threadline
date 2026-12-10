export default {
  "Build a feature in the chat": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await t.feature("Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count", { build: false });
      await t.goFeature(f.id);
      await t.see("Show the cart count in the header");
    });
    t.scenario([{ mode: "edit", match: "header", plan: ["Read the header", "Add the count"], edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Added the count to the header.", sleep_ms: 800 }]);
    await t.step("Ask the agent to build it", async () => {
      await t.say("Build the header count");
      await t.see("Added the count to the header.", 20_000);
    });
    await t.step("The change is listed", async () => {
      const after = await t.idle(f.id);
      if (!after.files.some((c) => c.path === "src/header.js")) throw new Error(`files: ${after.files.map((c) => c.path).join(", ")}`);
      await t.see("src/header.js");
    });
  },
};
