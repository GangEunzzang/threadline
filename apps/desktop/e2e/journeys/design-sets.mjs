import { existsSync, mkdirSync, readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { checkout, CHECKOUT_TOKENS } from "../lib/designs.mjs";

const SPEC = "Checkout v2\nCustomers pick a delivery slot before paying.\n\n## Done when\n- A slot is picked before paying\n- The total shows before the pay button";
const DIR = "threadline/designs/checkout-v2";
const A = "A · Summary on the right";

/** The mobile app's own tokens: some share a name with the web set, some say the same thing in other words, and dark differs. */
const MOBILE_CSS = `:root {
  --color-brand: #0a7d55;
  --brand-pressed: #086646;
  --color-on-brand: #ffffff;
  --color-text: #101014;
  --ink-muted: #5b5d66;
  --line: #dcdde2;
  --paper: #fdfdf8;
  --paper-alt: #f1f1ea;
  --radius: 20px;
  --control-radius: 14px;
  --space: 10px;
  --tap: 44px;
}
@media (prefers-color-scheme: dark) {
  :root {
    --color-text: #f5f5f7;
    --paper: #000000;
    --paper-alt: #1c1c1e;
  }
}
`;

const drafts = (round) => ({
  mode: "edit",
  match: "You are designing",
  edits: { [`${DIR}/v${round}/A.html`]: checkout("A"), [`${DIR}/v${round}/B.html`]: checkout("B"), [`${DIR}/v${round}/C.html`]: checkout("C") },
  text: "A, B, C.",
});

/** A repository from before sets: one design system Threadline kept in `threadline/design-system`, and a mobile app with tokens of its own. */
const withLegacy = (t) =>
  t.fixture("shop", {
    files: {
      "threadline/config.json": { agent: "claude_code", checks: "npm test" },
      "threadline/design-system/tokens.json": { name: "Greengrocer UI", base: null, tokens: CHECKOUT_TOKENS },
      "threadline/design-system/tokens.css": `/* Greengrocer UI */\n:root {\n${Object.entries(CHECKOUT_TOKENS).map(([k, v]) => `  ${k}: ${v};`).join("\n")}\n}\n`,
      "mobile/package.json": { name: "greengrocer-mobile", private: true },
      "mobile/theme.css": MOBILE_CSS,
    },
  });

const rail = (t) => t.page.getByRole("navigation", { name: "Design sets" });
const sets = (t) => t.rpc("ds.sets", { repo: t.repo });
const setNamed = async (t, name) => (await sets(t)).sets.find((s) => s.name === name);
const editor = (t) => t.page.getByRole("region", { name: "Design editor" });
const looks = (t) => t.page.getByRole("radiogroup", { name: "Show as" });
const dialog = (t, path) => t.page.evaluate((p) => window.__tl.dialogs.push(p), path);

async function menu(t, name, item) {
  await t.tap(t.page.getByRole("button", { name: `More for ${name}` }));
  await t.tap(t.page.getByRole("menuitem", { name: item }));
}

async function goSystem(t) {
  await t.page.evaluate(([repo]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "system" })), [t.repo]);
  await t.page.reload();
  await t.see(rail(t));
}

/** The computed style of an element in the design on the editor's canvas. */
const painted = (t, selector, prop) =>
  t.page.evaluate(
    ([selector, prop]) => {
      const doc = document.querySelector("[data-design-stage] iframe")?.contentDocument;
      const el = selector === "body" ? doc?.body : doc?.querySelector(selector);
      return el ? getComputedStyle(el).getPropertyValue(prop) : null;
    },
    [selector, prop],
  );

async function keep(t, name) {
  const out = process.env.SHOTS_OUT;
  if (!out) return;
  mkdirSync(out, { recursive: true });
  await t.page.waitForTimeout(250);
  await t.page.screenshot({ path: join(out, `${name}.png`) });
}

export default {
  "Add a second design set and switch and compare a design": async (t) => {
    const repo = withLegacy(t);
    await t.open(repo);
    const name = basename(t.repo);
    let first;
    await t.step("The system from before is one set named after the repository", async () => {
      await goSystem(t);
      await t.see(t.page.getByRole("heading", { name, level: 1 }));
      await t.see(t.page.getByText(`Colors · ${Object.values(CHECKOUT_TOKENS).filter((v) => v.startsWith("#")).length}`));
      const view = await sets(t);
      first = view.sets[0];
      if (view.sets.length !== 1 || first.name !== name || first.kind !== "managed" || view.default !== first.id) throw new Error(`sets are ${JSON.stringify(view.sets)}`);
      if (existsSync(join(t.repo, "threadline/design-sets"))) throw new Error("looking at the design system wrote files");
      await keep(t, "sets-one-light");
    });
    await t.step("New set: learn from the mobile app's code", async () => {
      const before = readFileSync(join(t.repo, "threadline/design-system/tokens.json"), "utf8");
      await t.tap(t.page.getByRole("button", { name: "New set" }));
      await t.see("Other ways to start");
      await t.page.getByLabel("App folder to learn from").selectOption("mobile");
      await t.tap(t.page.getByRole("button", { name: "Learn", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "mobile code", level: 1 }), 15_000);
      await t.see(t.page.getByText(/Follows the code/));
      await t.see(rail(t).getByText("From code · mobile", { exact: false }));
      if (existsSync(join(t.repo, "threadline/design-system"))) throw new Error("the old folder is still there");
      const moved = readFileSync(join(t.repo, "threadline/design-sets", first.id, "tokens.json"), "utf8");
      if (moved !== before) throw new Error("the old set's tokens changed when it moved");
      const view = await sets(t);
      if (view.default !== first.id || view.sets.length !== 2) throw new Error(`after adding: ${JSON.stringify(view)}`);
      if (!view.sets[1].themes.includes("dark")) throw new Error("the dark values in the mobile theme were not read");
    });
    await t.step("Rename it to Mobile and look at its dark theme", async () => {
      await menu(t, "mobile code", "Rename…");
      const field = t.page.getByRole("textbox", { name: "Set name" });
      await field.fill("Mobile");
      await field.press("Enter");
      await t.see(t.page.getByRole("heading", { name: "Mobile", level: 1 }));
      await t.tap(t.page.getByRole("tab", { name: "dark" }));
      await t.see("3 values differ in dark");
      await t.see(t.page.getByText("#000000 ·", { exact: false }).first());
    });
    await t.step("Fork a third set, give it a dark theme and notes", async () => {
      await t.tap(t.page.getByRole("button", { name: "New set" }));
      await t.tap(t.page.getByRole("button", { name: /Primer/ }).first());
      await t.page.getByPlaceholder(/ UI$/).fill("Brand");
      await t.tap(t.page.getByRole("button", { name: "Fork Primer as Brand" }));
      await t.see("Live preview", 15_000);
      await t.tap(t.page.getByRole("button", { name: "Add dark" }));
      const surface = t.page.getByRole("textbox", { name: "Value of --color-surface-alt" });
      await surface.fill("#0D1117");
      await t.tap(t.page.getByRole("button", { name: "Save to repository" }));
      await t.until(async () => (await setNamed(t, "Brand"))?.themes.includes("dark"), { what: "the dark theme to be saved" });
      await t.tap(t.page.getByRole("button", { name: "Design system" }).or(t.page.getByText("Design system", { exact: true })).first());
      await t.see(t.page.getByRole("heading", { name: "Brand", level: 1 }));
      await t.page.getByLabel("Component notes").fill("Buttons are 40px tall. One primary button per screen.");
      await t.until(async () => (await t.rpc("ds.get", { repo: t.repo, set: "brand" })).notes.includes("40px"), { what: "the notes to save themselves" });
      await keep(t, "sets-three-light");
    });
    await t.step("Export it, delete it, and bring it back from the file", async () => {
      const file = join(t.work, "exports", "brand.tokens.json");
      await dialog(t, file);
      await menu(t, "Brand", "Export as JSON…");
      await t.see(/Exported to /);
      const json = JSON.parse(readFileSync(file, "utf8"));
      if (json.color?.brand?.$value !== "#1F883D" || json.color.brand.$type !== "color") throw new Error(`the file's brand colour is ${JSON.stringify(json.color?.brand)}`);
      if (json.$extensions?.["dev.threadline"]?.themes?.dark?.["--color-surface-alt"] !== "#0D1117") throw new Error("the dark theme is not in the file");
      await menu(t, "Brand", "Delete…");
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Delete set" }));
      await t.until(async () => !(await setNamed(t, "Brand")), { what: "Brand to be gone" });
      await t.tap(t.page.getByRole("button", { name: "New set" }));
      await dialog(t, file);
      await t.tap(t.page.getByRole("button", { name: "Import a file…" }));
      await t.see("Live preview", 15_000);
      const back = await t.rpc("ds.get", { repo: t.repo, set: "brand" });
      if (back.source.name !== "Brand" || !back.notes.includes("40px") || back.themes[0]?.tokens[0]?.value !== "#0D1117") throw new Error(`what came back: ${JSON.stringify({ name: back.source.name, notes: back.notes, themes: back.themes })}`);
    });
    let f;
    await t.step("A feature drafts designs with the repository's default set", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
      await t.see("See it before it’s built");
      const pick = t.page.getByLabel("Design set", { exact: true });
      if ((await pick.inputValue()) !== first.id) throw new Error(`the feature starts with ${await pick.inputValue()}`);
      t.scenario([drafts(1), drafts(2)]);
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      await t.idle(f.id);
      await t.see("3 options side by side", 20_000);
      const prompt = t.calls("claude").pop().prompt;
      if (!prompt.includes(`Design set: ${name}.`)) throw new Error("the prompt doesn't name the design set");
      if (!prompt.includes(`Design tokens: threadline/design-sets/${first.id}/tokens.css`)) throw new Error("the prompt doesn't point at the set's tokens");
      if (prompt.includes("mobile/theme.css") || prompt.includes("design-sets/brand")) throw new Error("the prompt lists another set's tokens");
      if (!prompt.includes("write `var(--name)` wherever a token covers the value")) throw new Error("the prompt doesn't ask for variables");
      await t.see(`Drawn with ${name}.`);
    });
    await t.step("In the editor, pick Mobile: the canvas shows the design with its values", async () => {
      await t.tap(t.page.getByRole("button", { name: `Edit ${A} by hand` }));
      await t.see(t.page.getByRole("tree", { name: "Layers" }).getByRole("treeitem").first(), 15_000);
      if ((await painted(t, ".pay", "background-color")) !== "rgb(79, 70, 229)") throw new Error(`as drawn the button is ${await painted(t, ".pay", "background-color")}`);
      await t.tap(looks(t).getByRole("radio", { name: "Mobile", exact: true }));
      await t.until(async () => (await painted(t, ".pay", "background-color")) === "rgb(10, 125, 85)", { what: "the pay button in Mobile's brand colour" });
      if ((await painted(t, ".card", "border-radius")) !== "20px") throw new Error(`the card's radius is ${await painted(t, ".card", "border-radius")}`);
      if ((await painted(t, "body", "background-color")) !== "rgb(245, 245, 247)") throw new Error("a variable with no match changed anyway");
      await t.see(editor(t).getByText(/\d+ tokens have no match in Mobile/).first());
      if ((await t.rpc("design.file", { repo: t.repo, id: f.id, path: `${DIR}/v1/A.html` })) !== checkout("A")) throw new Error("switching sets changed the design file");
      await keep(t, "sets-switch-light");
    });
    await t.step("Pair the tokens with no match: one, then every suggestion", async () => {
      const panel = t.page.locator("[data-match-panel]");
      await t.see(panel.getByText(/No match in Mobile · \d+/));
      const n = async () => Number(/· (\d+)/.exec(await panel.getByText(/No match in Mobile · \d+/).innerText())[1]);
      const before = await n();
      await t.tap(panel.getByRole("button", { name: "Use --paper-alt for --color-surface-alt" }));
      await t.until(async () => (await painted(t, "body", "background-color")) === "rgb(241, 241, 234)", { what: "the page background in Mobile's paper" });
      if ((await n()) !== before - 1) throw new Error(`still ${await n()} without a match`);
      await t.tap(panel.getByRole("button", { name: /Use all \d+ suggestions/ }));
      await t.until(async () => (await painted(t, ".slot", "border-top-left-radius")) === "14px", { what: "the control radius from Mobile" });
      const saved = (await sets(t)).maps.find((m) => m.to === "mobile-code");
      if (saved?.from !== first.id || saved.pairs["--radius-control"] !== "--control-radius" || saved.pairs["--color-border"] !== "--line") throw new Error(`pairings saved: ${JSON.stringify(saved)}`);
      await t.see(panel.getByText(/Paired by you · \d+/));
    });
    await t.step("The fill picker lists the tokens of the set the design was drawn with", async () => {
      await t.tap(looks(t).getByRole("radio", { name: new RegExp(`^${name}`) }));
      await t.until(async () => (await painted(t, ".pay", "background-color")) === "rgb(79, 70, 229)", { what: "the design as drawn" });
      const at = await t.page.evaluate(() => {
        const frame = document.querySelector("[data-design-stage] iframe");
        const outer = frame.getBoundingClientRect();
        const z = outer.width / frame.offsetWidth;
        const r = frame.contentDocument.querySelector(".pay").getBoundingClientRect();
        return { x: outer.left + (r.left + r.width / 2) * z, y: outer.top + (r.top + r.height / 2) * z };
      });
      await t.page.mouse.click(at.x, at.y);
      await t.tap(editor(t).getByRole("button", { name: "Pick a token for Fill" }));
      const list = t.page.getByRole("listbox", { name: "Pick a token for Fill" });
      await t.see(list.getByRole("option", { name: /color-brand-hover/ }));
      if (await list.getByRole("option", { name: /paper/ }).count()) throw new Error("the picker offers another set's tokens");
      await t.page.keyboard.press("Escape");
    });
    await t.step("Compare: the same design under three sets, side by side", async () => {
      await t.tap(editor(t).getByRole("button", { name: "Compare" }));
      const compare = t.page.locator("[data-compare]");
      await t.until(async () => (await compare.locator("iframe").count()) === 3, { what: "three frames" });
      const docs = await compare.locator("iframe").evaluateAll((frames) => frames.map((f) => ({ title: f.title, doc: f.srcdoc })));
      if (docs[0].doc !== checkout("A")) throw new Error("the first frame is not the design as drawn");
      if (!/--color-brand: #0a7d55 !important/.test(docs[1].doc) || !/--color-surface-alt: #f1f1ea !important/.test(docs[1].doc)) throw new Error("the Mobile frame lacks Mobile's values or the saved pairings");
      if (!/--color-brand: #1F883D !important/.test(docs[2].doc)) throw new Error("the Brand frame lacks Brand's values");
      await keep(t, "sets-compare-light");
      if (!(await compare.getByRole("button", { name: "Brand · dark" }).isDisabled())) throw new Error("a fourth set can be added");
      await t.tap(compare.getByRole("button", { name: "Brand", exact: true }));
      await t.tap(compare.getByRole("button", { name: "Brand · dark" }));
      await t.until(async () => (await compare.locator("iframe").nth(2).getAttribute("srcdoc")).includes("--color-surface-alt: #0D1117 !important"), { what: "the dark theme's surface" });
      await t.tap(compare.getByRole("button", { name: /Show what Brand · dark has no match for/ }));
      await t.see(t.page.locator("[data-match-panel]").getByText("Every token this design reads has a match in Brand · dark."));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: `Edit ${A} by hand` }));
      await t.see(looks(t));
      await t.tap(looks(t).getByRole("radio", { name: "Mobile", exact: true }));
      await t.until(async () => (await painted(t, ".pay", "background-color")) === "rgb(10, 125, 85)", { what: "Mobile on the canvas" });
      await keep(t, "sets-switch-dark");
      await t.page.getByRole("application", { name: "Design canvas" }).focus();
      await t.page.keyboard.press("Shift+C");
      await t.until(async () => (await t.page.locator("[data-compare] iframe").count()) === 3, { what: "the compare view from the keyboard" });
      await keep(t, "sets-compare-dark");
      await t.page.keyboard.press("Escape");
      await t.see(t.page.getByRole("tree", { name: "Layers" }));
    });
    await t.step("The options canvas shows every option as Mobile", async () => {
      await t.tap(editor(t).getByRole("button", { name: "All options" }));
      await t.tap(t.page.getByRole("tab", { name: "Canvas" }));
      await t.page.getByLabel("Show as").selectOption({ label: "Mobile" });
      await t.until(async () => (await t.page.locator("iframe[data-shown-as]").count()) === 3, { what: "three options shown as Mobile" });
      const doc = await t.page.locator("iframe[data-shown-as]").first().getAttribute("srcdoc");
      if (!doc.includes("--radius: 20px !important")) throw new Error("the option does not carry Mobile's values");
    });
    await t.step("Pick Mobile for the next round", async () => {
      await t.page.getByLabel("Design set for the next round").selectOption({ label: "Mobile" });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design_set === "mobile-code", { what: "the feature's set" });
      const asked = t.calls("claude").length;
      await t.say("Make it feel like the mobile app");
      await t.until(() => t.calls("claude").length > asked, { what: "the agent to be asked for round 2" });
      await t.idle(f.id);
      const prompt = t.calls("claude").pop().prompt;
      if (!prompt.includes("Design set: Mobile.") || !prompt.includes("Design tokens: mobile/theme.css")) throw new Error(`round 2 was not drawn with Mobile: ${prompt.split("\n").filter((l) => /Design (set|tokens)/.test(l)).join(" | ")}`);
      if (prompt.includes(`design-sets/${first.id}`)) throw new Error("round 2 still lists the first set's tokens");
      const round = (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design.rounds[1];
      if (round.set !== "mobile-code") throw new Error(`round 2 is recorded with ${round.set}`);
      await t.see("Drawn with Mobile.", 20_000);
    });
  },

  "Design sets in a repository with no tokens": async (t) => {
    await t.open(
      t.fixture("pocket", {
        files: {
          "mobile/src/Banner.tsx": "export const banner = { color: '#123456' };\nexport const edge = { borderColor: '#123456' };\nexport const ink = { color: '#654321' };\n",
          "mobile/docs/api/index.html": "<style>body { color: #ABCDEF; }</style>\n",
        },
      }),
    );
    const name = basename(t.repo);
    await t.step("One empty set named after the repository", async () => {
      await goSystem(t);
      await t.see(t.page.getByRole("heading", { name, level: 1 }));
      await t.see(t.page.getByText(/No design tokens yet/));
      await t.see(rail(t).getByText("No tokens", { exact: false }));
      await keep(t, "sets-pocket-empty");
    });
    await t.step("Values outside the system: one row per value, and none from the docs folder", async () => {
      const outside = t.page.getByRole("complementary", { name: "Values outside the system" });
      await t.see(outside.getByRole("heading", { name: "2 values outside the system" }));
      const rows = outside.getByRole("listitem");
      await t.see(rows.filter({ hasText: "#123456" }).getByText("2 places"));
      await t.see(rows.filter({ hasText: "#654321" }).getByText("mobile/src/Banner.tsx:3"));
      if ((await rows.count()) !== 2) throw new Error(`${await rows.count()} rows for two values`);
      if (await outside.getByText("#ABCDEF").count()) throw new Error("a colour from the docs folder is listed");
      await t.see(outside.getByRole("button", { name: "Ask an agent to fix these" }));
    });
    await t.step("Learning from code says what it looks for when there is nothing", async () => {
      await t.tap(t.page.getByRole("button", { name: "Choose a starting point" }));
      await t.page.getByLabel("App folder to learn from").selectOption("mobile");
      await t.tap(t.page.getByRole("button", { name: "Learn", exact: true }));
      await t.see(/No design tokens found in mobile\. Tokens are CSS custom properties/);
    });
    await t.step("Start blank and add the first tokens", async () => {
      await t.tap(t.page.getByRole("button", { name: "Create", exact: true }));
      await t.see("This set has no tokens yet. Add the first one below.", 15_000);
      const add = t.page.getByRole("form", { name: "Add a token" });
      for (const [token, value] of [["--color-brand", "#0a7d55"], ["--space-3", "12px"], ["--shadow-pop", "0 8px 24px rgba(0,0,0,0.2)"]]) {
        await add.getByRole("textbox", { name: "--token-name" }).fill(token);
        await add.getByRole("textbox", { name: "value" }).fill(value);
        await t.tap(add.getByRole("button", { name: "Add", exact: true }));
      }
      await t.tap(t.page.getByRole("button", { name: "Save to repository" }));
      await t.until(async () => (await sets(t)).sets[0]?.tokens === 3, { what: "three tokens saved" });
      const view = await sets(t);
      if (view.sets.length !== 1 || view.sets[0].name !== "New set" || view.default !== view.sets[0].id) throw new Error(`the empty set should have made way: ${JSON.stringify(view.sets)}`);
      await t.tap(t.page.getByRole("button", { name: "Design system" }).or(t.page.getByText("Design system", { exact: true })).first());
      await t.see("Colors · 1");
      await t.see("Spacing · 1");
      await t.see("Shadows · 1");
    });
    await t.step("A second set for the mobile folder is what a feature there designs with", async () => {
      await t.rpc("ds.set_create", { repo: t.repo, name: "Pocket app", from: { from: "preset", preset: "material" } });
      await t.rpc("ds.set_app", { repo: t.repo, set: "pocket-app", app: "mobile" });
      t.scenario([{ mode: "edit", match: "Build it", edits: { "mobile/src/cart.js": "export const cart = [];\n" }, text: "Done." }]);
      const built = await t.feature("Empty the cart\nA button empties the cart.\n\n## Done when\n- The cart is empty", { build: true });
      const other = await t.feature("Write the readme\nSay what the app is.\n\n## Done when\n- It reads well", { build: false });
      const forBuilt = (await t.rpc("ds.sets", { repo: t.repo, feature: built.id })).for_feature;
      const forOther = (await t.rpc("ds.sets", { repo: t.repo, feature: other.id })).for_feature;
      if (forBuilt !== "pocket-app") throw new Error(`a feature that works in mobile/ gets ${forBuilt}`);
      if (forOther !== "new-set") throw new Error(`a feature with no files gets ${forOther}`);
      await goSystem(t);
      await t.see(rail(t).getByText("Pocket app"));
      await t.theme("dark");
      await t.see(rail(t).getByText("Pocket app"));
      await keep(t, "sets-pocket-dark");
    });
  },
};
