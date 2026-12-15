// Map journeys for MAP-19: a feature that changes one screen, compared with the repository's capture.
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { captureFeature, captureOnRepo, LOOKS_SCRIPT, lookScreen } from "./looks.mjs";
import { FIXTURES } from "./paths.mjs";

export const SHOP_DIFF = "Before and after: a feature changes one screen";
export const POCKET_DIFF = "Before and after on a sparse app";

const shots = process.env.DIFF_SHOTS;

/** Light and dark screenshots of the screen as it is, kept with the run's evidence; DIFF_SHOTS also copies them there. */
async function both(t, name, again) {
  await t.step(`${name} in dark`, async () => {
    await t.theme("dark");
    await again();
  });
  await t.step(`${name} in light`, async () => {
    await t.theme("light");
    await again();
  });
  if (shots) {
    for (const theme of ["dark", "light"]) {
      await t.theme(theme);
      await again();
      await t.page.waitForTimeout(400);
      await t.page.screenshot({ path: join(shots, `${name.replaceAll(" ", "-").toLowerCase()}-${theme}.png`) });
    }
  }
}

const compareDialog = (t) => t.page.getByRole("dialog", { name: /^Compare / });

async function compareViews(t, screenName) {
  const dialog = compareDialog(t);
  await t.see(dialog.getByText(/% of the screen changed/), 15_000);
  await t.see(dialog.getByRole("img", { name: /^Before/ }));
  await t.see(dialog.getByRole("img", { name: /^After/ }));
  await dialog.press("2");
  await t.see(dialog.getByRole("slider", { name: "Divider position" }));
  await dialog.press("3");
  await t.see(dialog.getByText(/changed area/));
  if (!(await dialog.getByRole("radio", { name: /Overlay/ }).getAttribute("aria-checked"))?.includes("true")) throw new Error("Overlay isn't picked");
  if (!(await dialog.getByText(screenName).first().isVisible())) throw new Error(`the dialog doesn't name ${screenName}`);
}

export const BEFORE_AFTER = {
  [SHOP_DIFF]: async (t) => {
    const map = {
      areas: [
        {
          name: "Shop",
          screens: [lookScreen("home", "Home", "/", ["index.html", "src/cart.js"]), lookScreen("cart", "Cart", "/cart", ["src/cart.js"])],
        },
      ],
    };
    const looks = { home: { file: "index.html", word: "never-there" }, cart: { file: "src/cart.js", word: "freeShipping", box: [24, 600, 312, 72] } };
    const deals = lookScreen("deals", "Deals", "/deals", ["src/deals.js"]);
    await t.open(t.fixture("shop", { files: { "threadline/map.json": map, "journeys/looks.mjs": LOOKS_SCRIPT, "journeys/looks.json": looks } }), { name: "map" });
    let f;
    await t.step("Home and Cart are captured on the repository", async () => {
      await captureOnRepo(t, "home");
      await captureOnRepo(t, "cart");
    });
    await t.step("A feature adds a free-shipping bar to the cart and a new Deals screen", async () => {
      const next = { ...map, areas: [{ ...map.areas[0], screens: [...map.areas[0].screens, deals] }] };
      const cart = `${readFileSync(join(FIXTURES, "shop", "src", "cart.js"), "utf8")}\nexport const freeShipping = 50;\n`;
      t.scenario([{ mode: "edit", match: "Build", edits: { "src/cart.js": cart, "src/deals.js": "export const deals = [];\n", "threadline/map.json": JSON.stringify(next, null, 2) + "\n", "journeys/looks.json": JSON.stringify({ ...looks, deals: { file: "src/deals.js", word: "deals" } }) }, text: "Added a free-shipping bar and a Deals screen." }]);
      f = await t.feature("Free shipping bar\nShow how far the cart is from free shipping.");
      const s = await captureFeature(t, f.id);
      const by = Object.fromEntries(s.screens.map((x) => [x.id, x.visual?.kind]));
      if (by.cart !== "changed" || by.home !== "same" || by.deals !== "new") throw new Error(`compared as ${JSON.stringify(by)}`);
      const seen = s.screens.find((x) => x.id === "cart").visual;
      if (!seen.shots[0]?.regions.length || seen.share > 0.2) throw new Error(`the change isn’t boxed: ${JSON.stringify(seen)}`);
    });
    await t.step("On the map, only Cart gets the feature's badge", async () => {
      await t.page.reload();
      const badge = t.page.getByRole("button", { name: `Compare Cart before and after ${f.id}` });
      await t.see(badge, 15_000);
      if (await t.page.getByRole("button", { name: `Compare Home before and after ${f.id}` }).count()) throw new Error("Home looks the same but has a badge");
    });
    await t.step("The badge opens Compare: side by side, swipe and overlay", async () => {
      await t.tap(t.page.getByRole("button", { name: `Compare Cart before and after ${f.id}` }));
      await compareViews(t, "Cart");
    });
    await both(t, "Compare overlay", async () => {
      await t.tap(t.page.getByRole("button", { name: `Compare Cart before and after ${f.id}` }));
      await t.see(compareDialog(t).getByRole("radio", { name: /Overlay/ }), 15_000);
      await compareDialog(t).press("3");
      await t.see(compareDialog(t).getByText(/changed area/));
    });
    await both(t, "Compare side by side", async () => {
      await t.tap(t.page.getByRole("button", { name: `Compare Cart before and after ${f.id}` }));
      await t.see(compareDialog(t).getByRole("img", { name: /^After/ }), 15_000);
    });
    await t.step("Build lists Screens this changed: Cart changed, Deals new, Home the same in one line", async () => {
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      await t.see(panel, 15_000);
      await t.see(panel.getByRole("listitem", { name: "Cart" }).getByText(/% changed/));
      await t.see(panel.getByRole("listitem", { name: "Deals" }).getByText("New screen", { exact: true }));
      await t.see(panel.getByText("1 screen looks the same: Home"));
      if (await panel.getByRole("listitem", { name: "Home" }).count()) throw new Error("Home has a block of its own");
      await panel.scrollIntoViewIfNeeded();
    });
    await both(t, "Build screens this changed", async () => {
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      const panel = t.page.getByRole("region", { name: "Screens this changed" });
      await t.see(panel.getByRole("listitem", { name: "Cart" }), 15_000);
      await panel.scrollIntoViewIfNeeded();
    });
    await t.step("Checks lists the same screens with thumbnails and opens Compare", async () => {
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("tab", { name: /Checks/ }));
      const list = t.page.getByRole("region", { name: "Screens this changed" });
      await t.see(list.getByRole("listitem", { name: "Cart" }), 15_000);
      await t.see(list.getByRole("listitem", { name: "Deals" }).getByText("New", { exact: true }));
      await t.see(list.getByText("1 screen looks the same: Home"));
      await t.tap(list.getByRole("button", { name: `Compare Cart · ${f.id}` }));
      await t.see(compareDialog(t).getByText(/% of the screen changed/), 15_000);
      await compareDialog(t).press("Escape");
    });
  },

  [POCKET_DIFF]: async (t) => {
    const map = JSON.parse(readFileSync(join(FIXTURES, "pocket", "threadline", "map.json"), "utf8"));
    for (const s of map.areas.flatMap((a) => a.screens)) for (const j of s.journeys) j.command = "node threadline/journeys/looks.mjs";
    const budget = map.areas.flatMap((a) => a.screens).find((s) => s.files.some((p) => p.endsWith("budget.tsx")));
    if (!budget) throw new Error("the pocket map has no budget screen");
    const looks = { [budget.id]: { file: budget.files.find((p) => p.endsWith("budget.tsx")), word: "overspent", box: [20, 160, 320, 120], color: [196, 41, 47] } };
    await t.open(t.fixture("pocket", { files: { "threadline/map.json": map, "threadline/journeys/looks.mjs": LOOKS_SCRIPT, "threadline/journeys/looks.json": looks } }), { name: "map" });
    let f;
    await t.step("The budget screen is captured on the repository", async () => {
      await captureOnRepo(t, budget.id);
    });
    await t.step("A feature warns when the budget is overspent", async () => {
      const path = looks[budget.id].file;
      const body = `${readFileSync(join(FIXTURES, "pocket", path), "utf8")}\nexport const overspent = true;\n`;
      t.scenario([{ mode: "edit", match: "Build", edits: { [path]: body }, text: "Shows an overspent warning." }]);
      f = await t.feature("Overspent warning\nWarn on the budget screen when spending passes the budget.");
      const s = await captureFeature(t, f.id);
      if (s.screens.length !== 1 || s.screens[0].visual?.kind !== "changed") throw new Error(`compared as ${JSON.stringify(s.screens.map((x) => [x.id, x.visual?.kind]))}`);
    });
    await t.step("Its long-named card on the map has the badge and opens Compare", async () => {
      await t.page.reload();
      const badge = t.page.getByRole("button", { name: `Compare ${budget.name} before and after ${f.id}` });
      await t.see(badge, 15_000);
      await t.tap(badge);
      await compareViews(t, budget.name);
    });
    await both(t, "Pocket compare", async () => {
      await t.tap(t.page.getByRole("button", { name: `Compare ${budget.name} before and after ${f.id}` }));
      await t.see(compareDialog(t).getByRole("img", { name: /^After/ }), 15_000);
    });
  },
};
