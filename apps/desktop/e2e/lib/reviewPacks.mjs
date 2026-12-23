// All work and Done journeys for WS-19: finished features reviewed one page at a time from the keyboard.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { captureFeature, captureOnRepo, LOOKS_SCRIPT, lookScreen } from "./looks.mjs";
import { FIXTURES } from "./paths.mjs";

export const PACKS = "Review finished features one by one";
export const PACKS_POCKET = "A review pack on a sparse app";

const shots = process.env.DIFF_SHOTS;
const main = (t) => t.page.locator("main");
const pack = (t, id) => main(t).getByRole("article", { name: new RegExp(`^${id} · `) });

async function snapBoth(t, name, again) {
  for (const theme of ["dark", "light"]) {
    await t.step(`${name} in ${theme}`, async () => {
      await t.theme(theme);
      await again();
      if (shots) {
        await t.page.waitForTimeout(400);
        await t.page.screenshot({ path: join(shots, `${name.replaceAll(" ", "-").toLowerCase()}-${theme}.png`) });
      }
    });
  }
}

export const REVIEW_PACKS = {
  [PACKS]: async (t) => {
    const map = { areas: [{ name: "Shop", screens: [lookScreen("cart", "Cart", "/cart", ["src/cart.js"])] }] };
    const looks = { cart: { file: "src/cart.js", word: "freeShipping", box: [24, 600, 312, 72] } };
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "journeys/looks.mjs": LOOKS_SCRIPT, "journeys/looks.json": looks } }), { name: "work" });
    let bar;
    let docs;
    await t.step("Two finished features: one changes the cart screen, one only the docs", async () => {
      await captureOnRepo(t, "cart");
      const cart = `${readFileSync(join(FIXTURES, "shop", "src", "cart.js"), "utf8")}\nexport const freeShipping = 50;\n`;
      t.scenario([
        { mode: "edit", match: "free-shipping", edits: { "src/cart.js": cart }, text: "Added a free-shipping bar." },
        { mode: "edit", match: "Build", edits: { "docs/returns.md": "# Returns\n\nThirty days, no questions.\n" }, text: "Wrote the returns page." },
      ]);
      docs = await t.feature("Returns page\nExplain the 30-day return policy in the docs.");
      bar = await t.feature("Free shipping bar\nShow how far the cart is from free shipping.", { message: "Build the free-shipping bar" });
      await captureFeature(t, bar.id);
    });
    await t.step("All work's Done inbox opens the review, newest first", async () => {
      await t.page.reload();
      await t.tap(main(t).getByRole("button", { name: /^Done inbox/ }));
      const runs = Number((await main(t).getByRole("heading", { name: /finished since you last looked/ }).innerText()).match(/\d+/)?.[0]);
      const features = Number((await main(t).getByRole("button", { name: /^Review one by one · \d+ features/ }).innerText()).match(/(\d+) features/)?.[1]);
      await t.tap(main(t).getByRole("button", { name: /^Review one by one/ }));
      await t.see(main(t).getByText(`${runs} finished in ${features} features`));
      await t.see(main(t).getByRole("tab", { name: new RegExp(`To review\\s*${features}`) }));
      await t.see(pack(t, bar.id), 15_000);
    });
    await t.step("The pack shows what was asked, the diff by area, the screen it changed, a replay, checks and the PR", async () => {
      const p = pack(t, bar.id);
      await t.see(p.getByRole("region", { name: "What was asked" }).getByText("Show how far the cart is from free shipping."));
      const changes = p.getByRole("region", { name: "Changes" });
      await t.see(changes.getByText("Shop", { exact: true }));
      await t.see(changes.getByText(/1 file · \+\d+ −\d+/));
      const screens = p.getByRole("region", { name: "Screens this changed" });
      await t.see(screens.getByRole("listitem", { name: "Cart" }).getByText(/% changed/));
      await t.see(p.getByRole("region", { name: "Latest run" }).getByRole("img", { name: "Open the screen" }), 15_000);
      await t.see(p.getByText("Checks not run"));
      await t.see(p.getByText(/^No pull request/));
    });
    await snapBoth(t, "Review pack", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Done/ }));
      await t.tap(main(t).getByRole("button", { name: "Review one by one" }));
      await t.see(pack(t, bar.id).getByRole("region", { name: "Screens this changed" }).getByRole("listitem", { name: "Cart" }), 15_000);
    });
    await t.step("J and K move between packs", async () => {
      await t.page.keyboard.press("j");
      await t.see(pack(t, docs.id), 15_000);
      await t.see(pack(t, docs.id).getByText("It changes no screen on the map."));
      await t.page.keyboard.press("k");
      await t.see(pack(t, bar.id), 15_000);
    });
    await t.step("R sends the pack back to the agent with a note", async () => {
      t.scenario([{ mode: "edit", match: "greener", edits: { "src/cart.js": "export const freeShipping = 40;\n" }, text: "Made it greener." }]);
      await t.page.keyboard.press("r");
      const note = main(t).getByRole("textbox", { name: "What should the agent change?" });
      await t.see(note);
      await note.fill("Make the bar greener");
      await note.press("Enter");
      await t.see(t.page.getByRole("status").filter({ hasText: `Sent ${bar.id} back to the agent` }));
      await t.until(() => t.calls().some((c) => JSON.stringify(c).includes("Make the bar greener")), { what: "the note to reach the agent" });
      await t.see(pack(t, docs.id), 15_000);
    });
    await t.step("A approves the pack on screen; the sent-back one returns once the agent is done", async () => {
      await t.idle(bar.id);
      await pack(t, docs.id).getByRole("button", { name: /^Approve/ }).and(t.page.locator(":enabled")).waitFor();
      await t.page.keyboard.press("a");
      await t.see(pack(t, bar.id), 15_000);
      await t.see(main(t).getByRole("tab", { name: /To review\s*1/ }));
      await pack(t, bar.id).getByRole("button", { name: /^Approve/ }).and(t.page.locator(":enabled")).waitFor();
      await t.page.keyboard.press("a");
      await t.see(main(t).getByText(/All caught up/), 15_000);
    });
    await t.step("Under All, select both and approve them together", async () => {
      await t.tap(main(t).getByRole("tab", { name: /^All/ }));
      await t.tap(main(t).getByRole("checkbox", { name: "Select all" }));
      await t.tap(t.page.getByRole("button", { name: "Approve 2" }));
      await t.until(async () => (await main(t).getByRole("checkbox", { checked: true }).count()) === 0, { what: "the selection to clear" });
    });
    await t.step("The shortcuts dialog lists the review keys", async () => {
      await t.page.keyboard.press("Meta+/");
      const dialog = t.page.getByRole("dialog");
      if (!(await dialog.count())) await t.page.keyboard.press("Control+/");
      await t.see(t.page.getByRole("dialog").getByText("Send back to the agent with a note"));
      await t.page.keyboard.press("Escape");
    });
  },

  [PACKS_POCKET]: async (t) => {
    const map = JSON.parse(readFileSync(join(FIXTURES, "pocket", "threadline", "map.json"), "utf8"));
    for (const s of map.areas.flatMap((a) => a.screens)) for (const j of s.journeys) j.command = "node threadline/journeys/looks.mjs";
    const budget = map.areas.flatMap((a) => a.screens).find((s) => s.files.some((p) => p.endsWith("budget.tsx")));
    const path = budget.files.find((p) => p.endsWith("budget.tsx"));
    const looks = { [budget.id]: { file: path, word: "overspent", box: [20, 160, 320, 120], color: [196, 41, 47] } };
    await t.open(t.fixture("pocket", { files: { "threadline/map.json": map, "threadline/journeys/looks.mjs": LOOKS_SCRIPT, "threadline/journeys/looks.json": looks } }), { name: "done" });
    let f;
    await t.step("A feature on the budget screen is built and captured", async () => {
      await captureOnRepo(t, budget.id);
      const body = `${readFileSync(join(FIXTURES, "pocket", path), "utf8")}\nexport const overspent = true;\n`;
      t.scenario([{ mode: "edit", match: "Build", edits: { [path]: body }, text: "Shows an overspent warning." }]);
      f = await t.feature("Overspent warning\nWarn on the budget screen when spending passes the budget.");
      await captureFeature(t, f.id);
    });
    await t.step("Done opens its pack with the budget screen changed", async () => {
      await t.page.reload();
      await t.tap(main(t).getByRole("button", { name: "Review one by one" }));
      const screens = pack(t, f.id).getByRole("region", { name: "Screens this changed" });
      await t.see(screens.getByRole("listitem", { name: budget.name }).getByText(/% changed/), 15_000);
      await t.see(pack(t, f.id).getByRole("region", { name: "Changes" }).getByText(/^1 file · \+\d+ −\d+$/));
    });
    await t.step("Compare opens from the pack", async () => {
      await t.tap(pack(t, f.id).getByRole("button", { name: new RegExp(`^Compare ${budget.name.replace(/[()]/g, ".")}`) }));
      await t.see(t.page.getByRole("dialog", { name: /^Compare / }).getByText(/% of the screen changed/), 15_000);
      await t.page.keyboard.press("Escape");
    });
    await snapBoth(t, "Review pack pocket", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Done/ }));
      await t.tap(main(t).getByRole("button", { name: "Review one by one" }));
      await t.see(pack(t, f.id).getByRole("region", { name: "Screens this changed" }), 15_000);
    });
  },
};
