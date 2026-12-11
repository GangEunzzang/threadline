import { richShop } from "../lib/rich.mjs";

const TITLE = "Pick a cancel reason";
const SPEC = `${TITLE}\nCustomers pick why they cancel.\n\n## Done when\n- A reason is required`;
const DIR = "threadline/designs/pick-a-cancel-reason/v1";

const page = (key, name, color) =>
  `<!doctype html><html><head><meta charset="utf-8"><title>${key} · ${name}</title><meta name="threadline:reference" content="index.html"></head>` +
  `<body style="font-family:sans-serif;margin:24px"><h1 style="color:${color}">Cancel order</h1><p>${name}</p><label><input type="radio" name="r"> Too slow</label><br><label><input type="radio" name="r"> Changed my mind</label><br><button>Cancel order</button></body></html>\n`;

const DRAFT = {
  mode: "edit",
  match: "You are designing",
  sleep_ms: 600,
  edits: { [`${DIR}/A.html`]: page("A", "Radio list", "#5b4be1"), [`${DIR}/B.html`]: page("B", "Dropdown", "#0a7"), [`${DIR}/C.html`]: page("C", "Chips", "#c33") },
  text: "A: radio list. B: dropdown. C: chips.",
};

/** No preview command, so the agent draws plain HTML options instead of live pages of the app. */
const repo = (t) => t.fixture("shop", { files: { "threadline/config.json": { agent: "claude_code", checks: "npm test" } } });

async function designStep(t) {
  const f = await t.feature(SPEC, { build: false });
  await t.goFeature(f.id);
  await t.see("See it before it’s built");
  return f;
}

export default {
  "Draft three designs and approve one": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("Open the Design step of an approved feature", async () => {
      f = await designStep(t);
    });
    t.scenario([DRAFT]);
    await t.step("Draft 3 designs", async () => {
      await t.page.getByPlaceholder(/Keep it calm/).fill("Keep it calm");
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      await t.see("3 options side by side", 20_000);
      await t.see(t.page.getByRole("region", { name: "C · Chips" }));
      await t.idle(f.id);
    });
    await t.step("Open option B", async () => {
      await t.tap(t.page.getByRole("button", { name: "Open B · Dropdown" }));
      await t.see(t.page.getByRole("button", { name: "Approve this design" }));
    });
    await t.step("Approve it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Approve this design" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design?.approved, { what: "the approved design" });
      await t.see(t.page.getByText(/is approved\./).first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see("Design B approved. Tell the agent to build it.");
    });
  },

  "Drafts are not built changes": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("Open the Design step of an approved feature", async () => {
      f = await designStep(t);
    });
    t.scenario([DRAFT]);
    await t.step("Draft 3 designs", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      await t.see("3 options side by side", 20_000);
      await t.idle(f.id);
    });
    await t.step("Build shows nothing built yet", async () => {
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      const build = after.stages.find((s) => s.id === "build");
      if (/files? changed/.test(build?.note ?? "")) throw new Error(`build stage says "${build.note}" with only design drafts`);
      const tab = (await t.page.getByRole("tab", { name: /Build/ }).first().innerText()).replace(/\s+/g, " ");
      if (/Build \d/.test(tab)) throw new Error(`Build tab counts changes: ${tab}`);
    });
  },

  "Skip design": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("Open the Design step of an approved feature", async () => {
      f = await designStep(t);
    });
    await t.step("Skip design", async () => {
      await t.tap(t.page.getByRole("button", { name: "Skip design" }));
      await t.see("Design was skipped for this feature.");
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      const design = after.stages.find((s) => s.id === "design");
      if (design?.status !== "skipped") throw new Error(`design stage is ${design?.status}`);
    });
    await t.step("Design again opens it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Design again" }));
      await t.see("See it before it’s built");
    });
  },

  "Designs library lists drafted screens": async (t) => {
    await t.open(repo(t));
    await t.step("Empty library", async () => {
      await t.nav("Designs");
      await t.see("No designs yet");
    });
    t.scenario([DRAFT]);
    await t.step("A feature drafts designs", async () => {
      const f = await t.feature(SPEC, { build: false });
      await t.rpc("design.start", { repo: t.repo, id: f.id, brief: "", allow_commands: null, references: null });
      await t.idle(f.id);
    });
    await t.step("The screen shows in Designs", async () => {
      await t.nav("Designs");
      await t.see(t.page.getByRole("article").getByText("Pick a cancel reason"), 10_000);
      await t.see(t.page.getByRole("heading", { name: "Unsorted" }));
      await t.see(t.page.getByRole("article").getByText(/^FEAT-1 · /).first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("button", { name: "Design system" }));
    });
  },

  "Fork a design system": async (t) => {
    await t.open(repo(t));
    await t.step("Open Design system", async () => {
      await t.nav("Designs");
      await t.tap(t.page.getByRole("button", { name: "Design system" }));
      await t.see(t.page.getByText(/No design tokens yet/));
    });
    await t.step("Choose a starting point", async () => {
      await t.tap(t.page.getByRole("button", { name: "Choose a starting point" }).first());
      await t.see("Fork an open-source system and make it yours, or import a tokens file. Agents design and build with whatever you pick.");
    });
    await t.step("Fork the first system", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Fork .+ as / }));
      await t.see("Live preview", 15_000);
    });
    await t.step("Tokens are in the repository", async () => {
      await t.tap(t.page.getByRole("button", { name: "Design system" }).or(t.page.getByText("Design system", { exact: true })).first());
      await t.see(t.page.getByText(/Colors · \d+/), 10_000);
    });
  },

  "Pick an option on the board": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("Open the Design step of an approved feature", async () => {
      f = await designStep(t);
    });
    t.scenario([DRAFT]);
    await t.step("Three options side by side", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      await t.see("3 options side by side", 20_000);
      await t.idle(f.id);
      await t.see(t.page.getByText("Shows 0 of 1").first());
    });
    await t.step("Actual size", async () => {
      await t.tap(t.page.getByRole("tab", { name: "Actual size" }));
      const box = await t.page.getByRole("region", { name: "A · Radio list" }).boundingBox();
      if (!box || box.width < 1200) throw new Error(`option is ${box?.width}px wide`);
      await t.tap(t.page.getByRole("tab", { name: "Fit" }));
    });
    await t.step("Pick C", async () => {
      await t.tap(t.page.getByRole("region", { name: "C · Chips" }).getByRole("button", { name: "Pick this" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design?.approved?.key === "C", { what: "C approved" });
      await t.see(t.page.getByRole("region", { name: "C · Chips" }).getByText("Picked"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Design/ }));
      await t.see(t.page.getByText("Picked").first());
    });
  },

  "Designs gallery files designs under screens": async (t) => {
    await t.step("Northwind with designs on three screens", async () => {
      await richShop(t);
      await t.nav("Designs");
      await t.see(t.page.getByRole("heading", { name: "Checkout", exact: true }), 15_000);
    });
    await t.step("Scrub through a screen's versions", async () => {
      const card = t.page.getByRole("article").filter({ hasText: "Pick a delivery slot at checkout" });
      await t.see(card.getByText("v2 of 2"));
      await t.tap(card.getByRole("button", { name: "Earlier version" }));
      await t.see(card.getByText("v1 of 2"));
      await t.see(card.getByText("A · Day strip ·"));
    });
    await t.step("One screen from the tree", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Cart/ }));
      await t.see(t.page.getByRole("article").getByText("Apply coupon codes in the cart"));
      if (await t.page.getByRole("heading", { name: "Checkout", exact: true }).count()) throw new Error("Checkout still shows");
    });
    await t.step("Shipped only", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Everything/ }));
      await t.tap(t.page.getByRole("tab", { name: "Shipped" }));
      await t.see(t.page.getByRole("article").getByText("Save cards for faster checkout"));
      if (await t.page.getByRole("article").getByText("Pick a delivery slot at checkout").count()) throw new Error("an open design shows under Shipped");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Checkout", exact: true }));
    });
  },

  "A screen with no designs": async (t) => {
    await t.step("Northwind on Designs", async () => {
      await richShop(t);
      await t.nav("Designs");
      await t.see(t.page.getByRole("heading", { name: "Checkout", exact: true }), 15_000);
    });
    await t.step("Pick a screen with none", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Search/ }));
      await t.see("No designs for this screen yet");
      if (await t.page.getByRole("heading", { name: "Search", exact: true }).count()) throw new Error("an empty Search group shows");
    });
    await t.step("Show all designs", async () => {
      await t.tap(t.page.getByRole("button", { name: "Show all designs" }));
      await t.see(t.page.getByRole("heading", { name: "Checkout", exact: true }));
    });
    await t.step("A filter that leaves nothing says so", async () => {
      await t.page.getByLabel("Feature", { exact: true }).selectOption({ index: 0 });
      await t.tap(t.page.getByRole("tab", { name: "Shipped" }));
      await t.tap(t.page.getByRole("navigation", { name: "Areas and screens" }).getByRole("button", { name: /^Cart/ }));
      await t.see("Nothing matches these filters");
      await t.tap(t.page.getByRole("button", { name: "Clear filters" }));
      await t.see(t.page.getByRole("article").getByText("Apply coupon codes in the cart"));
    });
  },

  "Sign in to a page before capturing it": async (t) => {
    await t.open(repo(t));
    await t.step("Open the Design step", async () => {
      await designStep(t);
    });
    await t.step("The sign-in button says what it signs in to, with a tooltip", async () => {
      const button = t.page.getByRole("button", { name: "Sign in to the page…" }).first();
      await t.see(button);
      if (!/sign in once in the window that opens/.test((await button.getAttribute("title")) ?? "")) throw new Error("no tooltip");
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "페이지 로그인…" }).first());
    });
  },
};
