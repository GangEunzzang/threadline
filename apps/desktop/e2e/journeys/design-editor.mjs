import { richShop } from "../lib/rich.mjs";

const editor = (t) => t.page.getByRole("region", { name: "Design editor" });
const canvas = (t) => t.page.getByRole("application", { name: "Design canvas" });
const tab = (t, name) => editor(t).getByRole("tab", { name });
const layers = (t) => t.page.getByRole("tree", { name: "Layers" });

/** Where a point of an element inside the design frame is on the page, once the stage has stopped moving (it fits and zooms after it opens). `fx` and `fy` are fractions of its box. */
async function at(t, selector, fx = 0.5, fy = 0.5, nth = 0) {
  const p = await t.page.evaluate(
    async ([sel, fx, fy, nth]) => {
      const read = () => {
        const frame = document.querySelector("[data-design-stage] iframe");
        const node = frame?.contentDocument?.querySelectorAll(sel)[nth];
        if (!frame || !node) return null;
        const outer = frame.getBoundingClientRect();
        const z = outer.width / frame.offsetWidth;
        const r = node.getBoundingClientRect();
        return { x: outer.left + (r.left + r.width * fx) * z, y: outer.top + (r.top + r.height * fy) * z, w: r.width, h: r.height, z };
      };
      const frames = (n) => new Promise((done) => (function next(left) { left ? requestAnimationFrame(() => next(left - 1)) : done(); })(n));
      let last = read();
      for (let i = 0; i < 120; i++) {
        await frames(3);
        const now = read();
        if (last && now && Math.abs(now.x - last.x) < 0.5 && Math.abs(now.y - last.y) < 0.5 && now.z === last.z) return now;
        last = now;
      }
      return last;
    },
    [selector, fx, fy, nth],
  );
  if (!p) throw new Error(`nothing in the design matches ${selector}`);
  return p;
}

/** Reads something from the design's page. */
const inFrame = (t, fn, arg) => t.page.evaluate(([code, arg]) => new Function("doc", "arg", `return (${code})(doc, arg)`)(document.querySelector("[data-design-stage] iframe").contentDocument, arg), [fn.toString(), arg]);

async function clickIn(t, selector, options = {}) {
  const p = await at(t, selector, options.fx, options.fy, options.nth);
  if (options.shift) await t.page.keyboard.down("Shift");
  await t.page.mouse.click(p.x, p.y, { clickCount: options.double ? 2 : 1 });
  if (options.shift) await t.page.keyboard.up("Shift");
  return p;
}

async function drag(t, from, to, steps = 12) {
  await t.page.mouse.move(from.x, from.y);
  await t.page.mouse.down();
  for (let i = 1; i <= steps; i++) await t.page.mouse.move(from.x + ((to.x - from.x) * i) / steps, from.y + ((to.y - from.y) * i) / steps);
  await t.page.mouse.up();
}

const saved = (t, n) => t.see(editor(t).getByText(`Saved as v${n}`), 10_000);
const feature = (t, id) => t.rpc("feature.get", { repo: t.repo, id });
const file = (t, id, path) => t.rpc("design.file", { repo: t.repo, id, path });

async function openEditor(t, name) {
  await t.tap(t.page.getByRole("button", { name: `Edit ${name} by hand` }));
  await t.see(editor(t));
  await t.see(layers(t).getByRole("treeitem").first(), 15_000);
}

const MOD = process.platform === "darwin" ? "Meta" : "Control";

const messy = (rows) => `<!-- drafted by an agent, by hand -->
<HTML>
<head>
  <title>A · Dense list</title>
  <meta name="threadline:covers" content="1">
  <style>
    body { margin: 0; font: 14px/1.5 system-ui, sans-serif; color: #222 }
    .Bar { display: flex; gap: 12px; align-items: center; padding: 12px 24px; background: #111; color: #fff !important }
    .Bar B { color: #fff }
    .list { display: grid; grid-template-columns: repeat(5, 1fr); gap: 8px; padding: 24px }
    .cell { display: flex; flex-direction: column; gap: 2px; padding: 8px; border: 1px solid #ddd; border-radius: 6px }
    .badge { position: absolute; left: 40px; top: 70px; padding: 2px 8px; background: #fde68a; border-radius: 99px }
    @media (max-width: 600px) { .list { grid-template-columns: 1fr } }
  </style>
  <script>document.body.insertAdjacentHTML("beforeend", "<div id='never'>a script ran</div>")</script>
</head>
<BODY class=page data-x='a "quoted" value'>
  <div class="Bar" STYLE="color:red;background:url('a;b.png') ; margin-top:0px;">
    <B>Orders</B>
    <img src=missing.png alt="A &quot;logo&quot;" width=20 height=20>
    <button onclick="document.title='clicked'" disabled>Export</button>
    <select><option>Newest<option>Oldest</select>
    <svg viewBox="0 0 10 10" width="16" height="16"><path d="M0 0L10 10"/></svg>
  </div>
  <span class="badge">3 new</span>
  <p>First line<br>Second &amp; third</p>
  <ul>
    <li>One
    <li>Two
  </ul>
  <div class="list">
${Array.from({ length: rows }, (_, i) => `    <div class="cell"><b>Order ${1000 + i}</b><span>${(i * 7) % 90} items</span><small>Due in ${i % 9} days</small></div>`).join("\n")}
  </div>
</BODY>
</HTML>
`;

export default {
  "Edit a design by hand and send the edits": async (t) => {
    let nw;
    let id;
    const DIR = "threadline/designs/pick-a-delivery-slot-at/v2";
    await t.step("Northwind with designs to pick from", async () => {
      nw = await richShop(t);
      id = nw.ids.slots;
      await t.goFeature(id);
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await t.see(/options side by side/, 15_000);
    });
    await t.step("Edit option A", async () => {
      await openEditor(t, "A · Day strip, prices on tiles");
      await t.see(editor(t).getByText("Nothing selected", { exact: true }));
      await t.see(editor(t).getByText(/design tokens · values outside them are marked off-system/));
    });
    await t.step("Click selects a layer and Esc walks out of it", async () => {
      await clickIn(t, "a.btn");
      await t.see(editor(t).getByText("Button · Continue to payment").first());
      const crumbs = t.page.getByRole("navigation", { name: "Layers around the selection" });
      await t.see(crumbs.getByRole("button", { name: "Card" }));
      await canvas(t).press("Escape");
      await t.see(layers(t).getByRole("treeitem", { selected: true }).getByText("Card"));
      await canvas(t).press("Enter");
      await t.see(layers(t).getByRole("treeitem", { selected: true }).getByText("Heading · Order summary"));
    });
    await t.step("Double-click the button and retype it", async () => {
      await clickIn(t, "a.btn", { double: true });
      const field = t.page.getByRole("textbox", { name: "Edit text" });
      await t.see(field);
      await field.fill("Pay now");
      await field.press("Enter");
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("a.btn").textContent)) === "Pay now", { what: "the button to say Pay now" });
      await tab(t, /Edits/).click();
      await t.see(editor(t).getByText("Button text “Continue to payment” → “Pay now”"));
      await saved(t, 2);
    });
    await t.step("Bind the fill to a design token", async () => {
      await tab(t, "Properties").click();
      await clickIn(t, "a.btn");
      const fill = editor(t).getByRole("textbox", { name: "Fill" });
      if ((await fill.inputValue()) !== "accent") throw new Error(`the fill reads ${await fill.inputValue()}, not the accent token it already matches`);
      await editor(t).getByRole("button", { name: "Pick a token for Fill" }).click();
      await t.tap(t.page.getByRole("option", { name: /^ink/ }));
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("a.btn").getAttribute("style"))).includes("background-color:var(--ink, #1d1d1f)"), { what: "the token in the button's style" });
      if ((await fill.inputValue()) !== "ink") throw new Error("the field doesn't show the ink token");
    });
    await t.step("A typed value is kept and marked off-system", async () => {
      await clickIn(t, "aside.card", { fx: 0.5, fy: 0.02 });
      const pad = editor(t).getByRole("textbox", { name: "Padding left and right" });
      await pad.fill("28");
      await pad.press("Enter");
      await t.until(async () => (await inFrame(t, (doc) => getComputedStyle(doc.querySelector("aside.card")).paddingLeft)) === "28px", { what: "28px of padding" });
      await t.see(editor(t).getByRole("textbox", { name: "Fill" }));
      await tab(t, /Edits/).click();
      await t.see(editor(t).getByText("Card “Order summary” side padding 20px → 28px"));
      await tab(t, "Properties").click();
    });
    await t.step("Drag a slot past its neighbour", async () => {
      const first = await clickIn(t, ".slot", { nth: 0 });
      const second = await at(t, ".slot", 0.9, 0.5, 1);
      await drag(t, first, second);
      await t.until(async () => (await inFrame(t, (doc) => [...doc.querySelectorAll(".slot b")].slice(0, 2).map((b) => b.textContent).join())) === "12–15,9–12", { what: "the first two slots to trade places" });
    });
    await t.step("Resize the summary card by its handle", async () => {
      const card = await clickIn(t, "aside.card", { fx: 0.5, fy: 0.02 });
      const before = card.w;
      const edge = await at(t, "aside.card", 1, 0.5);
      await drag(t, edge, { x: edge.x - 80 * edge.z, y: edge.y });
      await t.until(async () => Math.abs((await inFrame(t, (doc) => doc.querySelector("aside.card").getBoundingClientRect().width)) - (before - 80)) < 3, { what: "the card to be 80px narrower" });
      const style = await inFrame(t, (doc) => doc.querySelector("aside.card").getAttribute("style"));
      if (!/width: ?\d+px/.test(style)) throw new Error(`the width isn't in the card's style: ${style}`);
    });
    await t.step("Undo, then look at the history", async () => {
      await canvas(t).press(`${MOD}+z`);
      await t.until(async () => !/width/.test((await inFrame(t, (doc) => doc.querySelector("aside.card").getAttribute("style"))) ?? ""), { what: "the resize to be undone" });
      await tab(t, "History").click();
      await t.see(editor(t).getByRole("list", { name: "History" }).getByText(/Card “Order summary” width \d+px → \d+px/));
      await t.see(editor(t).getByText("Undone steps stay here until you make a new change."));
      await tab(t, /Edits/).click();
      await t.see(editor(t).getByText("4 edits to send"));
      await t.page.waitForTimeout(900);
      await saved(t, 2);
    });
    await t.step("Reload: the edits are a saved version next to the agent's", async () => {
      await t.goFeature(id);
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await t.see(t.page.getByText("Edited by hand"), 15_000);
      const f = await feature(t, id);
      const round = f.design.rounds.find((r) => r.round === 2);
      const versions = round.versions.filter((v) => v.key === "A").map((v) => `${v.revision}:${v.by}`);
      if (versions.join() !== "1:agent,2:person") throw new Error(`versions are ${versions}`);
      const html = await file(t, id, `${DIR}/A.r2.html`);
      if (!html.includes(">Pay now</a>") || !html.includes("var(--ink, #1d1d1f)")) throw new Error("the saved revision lacks the edits");
      const original = await file(t, id, `${DIR}/A.html`);
      if (!original.includes(">Continue to payment</a>")) throw new Error("the agent's version changed");
      if (html.slice(0, html.indexOf("<body")) !== original.slice(0, original.indexOf("<body"))) throw new Error("the head changed though nothing in it was edited");
    });
    await t.step("Look at the agent's version, then go back", async () => {
      await openEditor(t, "A · Day strip, prices on tiles");
      await tab(t, /Edits/).click();
      await t.see(editor(t).getByText("4 edits to send"));
      await editor(t).getByLabel("Versions of this option").selectOption("1");
      await t.see(editor(t).getByText("Showing v1. Your edits are kept."));
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("a.btn")?.textContent)) === "Continue to payment", { what: "the agent's version in the frame" });
      await t.tap(editor(t).getByRole("button", { name: "Back to my edits" }));
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("a.btn")?.textContent)) === "Pay now", { what: "the edited version in the frame" });
    });
    await t.step("Restore the agent's version, then undo that", async () => {
      await editor(t).getByLabel("Versions of this option").selectOption("1");
      await t.tap(editor(t).getByRole("button", { name: "Restore this version" }));
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("a.btn")?.textContent)) === "Continue to payment", { what: "the restored design in the frame" });
      await t.see(editor(t).getByText("No edits yet"));
      await tab(t, "History").click();
      await t.see(editor(t).getByRole("list", { name: "History" }).getByText("Restored version 1"));
      await tab(t, /Edits/).click();
      await t.see(layers(t).getByRole("treeitem").first());
      await canvas(t).press(`${MOD}+z`);
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("a.btn")?.textContent)) === "Pay now", { what: "the edits back after undo" });
      await t.see(editor(t).getByText("4 edits to send"));
      await clickIn(t, "a.btn");
      await t.see(editor(t).getByText("Button · Pay now").first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await openEditor(t, "A · Day strip, prices on tiles");
      await clickIn(t, "a.btn");
      await t.see(editor(t).getByText("Button · Pay now").first());
    });
    await t.step("Send the edits to the agent", async () => {
      await t.theme("light");
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await openEditor(t, "A · Day strip, prices on tiles");
      t.scenario([{ mode: "edit", match: "Hand edits to design option A", sleep_ms: 300, edits: { [`${DIR}/A.r3.html`]: (await file(t, id, `${DIR}/A.r2.html`)).replace("<title>A · Day strip, prices on tiles</title>", "<title>A · Day strip, with your edits</title>") }, text: "Kept your four edits and carried the ink fill through." }]);
      await t.tap(editor(t).getByRole("button", { name: "Send 4 edits to the agent" }).first());
      await t.until(async () => (await feature(t, id)).design.edits.every((e) => e.sent), { what: "the edits to be marked sent" });
      const prompt = await t.until(() => t.calls().map((c) => c.prompt ?? "").find((p) => p.includes("Hand edits to design option A")), { what: "the agent to get the hand-edits message" });
      for (const want of ["Button text “Continue to payment” → “Pay now”", "- Element: `body > div.wrap > div.two > aside.card > a.btn`", "- After: `background-color: var(--ink, #1d1d1f)`", "- Token: `--ink`", "Keep exactly these 4 changes"]) {
        if (!prompt.includes(want)) throw new Error(`the message lacks: ${want}`);
      }
      await t.idle(id);
    });
    await t.step("The chat keeps the edits as a folded note", async () => {
      await t.goFeature(id);
      const note = t.page.locator("details").filter({ hasText: "4 hand edits to design A" });
      await t.see(note.locator("summary"), 15_000);
      if (await note.getByText("Token:").isVisible()) throw new Error("the note is open before it is clicked");
      await note.locator("summary").click();
      await t.see(note.getByText("body > div.wrap > div.two > aside.card > a.btn").first());
      const f = await feature(t, id);
      const round = f.design.rounds.find((r) => r.round === 2);
      if (round.variants.find((v) => v.key === "A").path !== `${DIR}/A.r3.html`) throw new Error("the agent's next version isn't the option's latest");
    });
  },

  "Hand edits after the build are not in code until sent": async (t) => {
    let nw;
    let id;
    await t.step("Northwind: a design that was picked and built", async () => {
      nw = await richShop(t);
      id = nw.ids.coupon;
      const f = await feature(t, id);
      if (!f.build_started || f.design?.approved?.key !== "A") throw new Error("the coupon feature isn't built from design A");
      await t.goFeature(id);
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await t.see(t.page.getByText(/is approved\./).first(), 15_000);
    });
    await t.step("Edit the approved design", async () => {
      await t.tap(t.page.getByRole("button", { name: "Edit", exact: true }).first());
      await t.see(layers(t).getByRole("treeitem").first(), 15_000);
      await clickIn(t, "a.btn.ghost", { double: true });
      const field = t.page.getByRole("textbox", { name: "Edit text" });
      await field.fill("Remove code");
      await field.press("Enter");
      await saved(t, 2);
      await t.see(editor(t).getByRole("button", { name: /Not in code yet/ }));
    });
    await t.step("The Design step says what the code lacks", async () => {
      await t.tap(editor(t).getByRole("button", { name: "All options" }));
      await t.see("1 hand edit is not in code yet.");
      const f = await feature(t, id);
      if (f.design.approved.path !== "threadline/designs/apply-coupon-codes-in-the/v1/A.r2.html") throw new Error(`the approved design is ${f.design.approved.path}`);
      if (!f.design.edits[0].after_build || f.design.edits[0].sent) throw new Error("the edit isn't flagged as made after the build");
    });
    await t.step("Review and send: the build gets exactly that change", async () => {
      t.scenario([{ mode: "edit", match: "Hand edits to design option A", sleep_ms: 200, edits: { "src/cart/Coupon.tsx": "export function Coupon() {\n  return 'Remove code';\n}\n" }, text: "The button now says Remove code." }]);
      await t.tap(t.page.getByRole("button", { name: "Review and send" }));
      await tab(t, /Edits/).click();
      await t.see(editor(t).getByText("1 edit not in code yet"));
      await t.tap(editor(t).getByRole("button", { name: "Send 1 edit to the agent" }).first());
      await t.until(async () => (await feature(t, id)).design.edits.every((e) => e.sent), { what: "the edit to be sent" });
      const prompt = await t.until(() => t.calls().map((c) => c.prompt ?? "").find((p) => p.includes("Hand edits to design option A")), { what: "the agent to get the hand-edits message" });
      if (!prompt?.includes("Apply exactly this change to the code") || !prompt.includes("- Before: `Applied`") || !prompt.includes("- After: `Remove code`")) throw new Error("the build message lacks the change");
      await t.idle(id);
      await t.tap(editor(t).getByRole("button", { name: "All options" }));
      await t.see(t.page.getByText(/is approved\./).first());
      if (await t.page.getByText("is not in code yet").count()) throw new Error("the flag stays after sending");
    });
  },

  "Edit a messy design in a repository with no tokens": async (t) => {
    const TITLE = "Order list";
    const DIR = "threadline/designs/order-list/v1";
    const source = messy(96);
    let id;
    await t.step("A sparse repository whose agent drew rough HTML", async () => {
      await t.open(t.fixture("pocket", { files: { "threadline/config.json": { agent: "claude_code", checks: "true" } } }));
      const f = await t.feature(`${TITLE}\nShow every open order.\n\n## Done when\n- Orders are listed`, { build: false });
      id = f.id;
      t.scenario([{ mode: "edit", match: "You are designing", edits: { [`${DIR}/A.html`]: source }, text: "A: a dense list." }]);
      await t.rpc("design.start", { repo: t.repo, id, brief: "", allow_commands: null, references: null });
      await t.idle(id);
      await t.goFeature(id);
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await t.see(/option.* side by side/, 15_000);
    });
    await t.step("The editor opens it: scripts stay off, every element is a layer", async () => {
      await openEditor(t, "A · Dense list");
      if (await inFrame(t, (doc) => !!doc.getElementById("never"))) throw new Error("a script in the design ran");
      const count = await inFrame(t, (doc) => doc.body.querySelectorAll("*").length);
      if (count < 400) throw new Error(`only ${count} elements`);
      await t.see(layers(t).getByText("List · Order 1000"));
      await t.see(layers(t).getByText("Bar · Orders"));
      if (await editor(t).getByText("can’t be edited by hand").count()) throw new Error("the editor refused the design");
    });
    await t.step("No tokens: values are saved as typed, with a way to set a system up", async () => {
      await t.see(editor(t).getByText("No design tokens in this repository"));
      await t.see(editor(t).getByRole("button", { name: "Set up a design system" }));
    });
    await t.step("Retype a button: only that text changes in the file", async () => {
      await clickIn(t, "button", { double: true });
      const field = t.page.getByRole("textbox", { name: "Edit text" });
      await field.fill("Export CSV");
      await field.press("Enter");
      await saved(t, 2);
      const html = await file(t, id, `${DIR}/A.r2.html`);
      if (html !== source.replace(">Export</button>", ">Export CSV</button>")) throw new Error("the saved file differs from the source by more than the edit");
    });
    await t.step("An !important rule and a quoted style survive a colour change", async () => {
      await clickIn(t, ".Bar", { fx: 0.9, fy: 0.5 });
      await t.see(editor(t).getByText("Bar · Orders").first());
      const colour = editor(t).getByRole("textbox", { name: "Text Colour" });
      await colour.fill("#ffcc00");
      await colour.press("Enter");
      await t.until(async () => (await inFrame(t, (doc) => getComputedStyle(doc.querySelector(".Bar")).color)) === "rgb(255, 204, 0)", { what: "the bar's text colour" });
      await t.page.waitForTimeout(900);
      await saved(t, 2);
      const html = await file(t, id, `${DIR}/A.r2.html`);
      if (!html.includes(`STYLE="color:#ffcc00 !important;background:url('a;b.png') ; margin-top:0px;"`)) throw new Error(`the bar's style reads: ${/STYLE="[^"]*"/.exec(html)?.[0]}`);
    });
    await t.step("Move a positioned badge freely, and nudge it", async () => {
      const badge = await clickIn(t, ".badge");
      await drag(t, badge, { x: badge.x + 60 * badge.z, y: badge.y + 20 * badge.z });
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector(".badge").style.left)) !== "", { what: "the badge to move" });
      const left = parseFloat(await inFrame(t, (doc) => doc.querySelector(".badge").style.left));
      if (Math.abs(left - 100) > 8) throw new Error(`the badge is at ${left}px, not near 100px`);
      await canvas(t).press("Shift+ArrowRight");
      await t.until(async () => parseFloat(await inFrame(t, (doc) => doc.querySelector(".badge").style.left)) === left + 10, { what: "a 10px nudge" });
    });
    await t.step("Duplicate, group and delete from the keyboard", async () => {
      await clickIn(t, ".cell", { nth: 0, fx: 0.98, fy: 0.5 });
      await t.see(editor(t).getByText("Cell · Order 1000").first());
      await canvas(t).press(`${MOD}+d`);
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelectorAll(".cell").length)) === 97, { what: "a copy of the cell" });
      await canvas(t).press(`${MOD}+g`);
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector(".list > div:not(.cell) > .cell") != null)), { what: "the copy wrapped in a group" });
      await canvas(t).press("Backspace");
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelectorAll(".cell").length)) === 96, { what: "the group deleted" });
    });
    await t.step("Select several: a box, Shift-click, then align them", async () => {
      const first = await at(t, ".cell", 0.5, 0.5, 5);
      const corner = await at(t, ".list", 0, 0);
      const last = await at(t, ".cell", 0.5, 0.5, 6);
      await canvas(t).press("Escape");
      await canvas(t).press("Escape");
      await canvas(t).press("Escape");
      await drag(t, { x: corner.x + 4, y: first.y - 2 }, { x: last.x, y: first.y + 6 });
      await t.see(editor(t).getByText("2 layers"));
      await clickIn(t, ".cell", { nth: 7, fx: 0.98, fy: 0.5, shift: true });
      await t.see(editor(t).getByText("3 layers"));
      await t.tap(editor(t).getByRole("button", { name: "Align centre" }));
      await t.until(async () => (await inFrame(t, (doc) => [5, 6, 7].map((i) => doc.querySelectorAll(".cell")[i].style.justifySelf).join())) === "center,center,center", { what: "three cells centred in their grid tracks" });
      await canvas(t).press(`${MOD}+z`);
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelectorAll(".cell")[5].style.justifySelf)) === "", { what: "one undo for the whole alignment" });
    });
    await t.step("Copy a layer and paste it after another", async () => {
      await clickIn(t, ".badge");
      await canvas(t).press(`${MOD}+c`);
      await clickIn(t, "p");
      await canvas(t).press(`${MOD}+v`);
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector("p + .badge") != null && doc.querySelectorAll(".badge").length === 2)), { what: "a second badge after the paragraph" });
      await canvas(t).press("Backspace");
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelectorAll(".badge").length)) === 1, { what: "the pasted badge deleted" });
    });
    await t.step("A box can’t go inside a paragraph", async () => {
      const cell = layers(t).getByRole("treeitem").filter({ hasText: "Bar · Orders" });
      const para = layers(t).getByRole("treeitem").filter({ hasText: "Text · First line" });
      const from = await cell.boundingBox();
      const to = await para.boundingBox();
      await drag(t, { x: from.x + 70, y: from.y + from.height / 2 }, { x: to.x + 70, y: to.y + to.height / 2 });
      await t.see(editor(t).getByText(/That layer can’t go there/));
      if (await inFrame(t, (doc) => doc.querySelector("p .Bar") != null)) throw new Error("the bar went inside the paragraph");
    });
    await t.step("Layers: hide one, rename one, move one into another", async () => {
      const bar = layers(t).getByRole("treeitem").filter({ hasText: "Bar · Orders" });
      await bar.hover();
      await t.tap(layers(t).getByRole("button", { name: "Hide Bar · Orders" }));
      await t.until(async () => (await inFrame(t, (doc) => getComputedStyle(doc.querySelector(".Bar")).display)) === "none", { what: "the bar hidden" });
      await t.tap(layers(t).getByRole("button", { name: "Show Bar · Orders" }));
      await bar.dblclick();
      const name = layers(t).getByRole("textbox", { name: "Rename Bar · Orders" });
      await name.fill("Top bar");
      await name.press("Enter");
      await t.see(layers(t).getByText("Top bar", { exact: true }));
      const badge = layers(t).getByRole("treeitem").filter({ hasText: "3 new" });
      const from = await badge.boundingBox();
      const to = await layers(t).getByRole("treeitem").filter({ hasText: /^Top bar$/ }).boundingBox();
      await drag(t, { x: from.x + 60, y: from.y + from.height / 2 }, { x: to.x + 60, y: to.y + to.height / 2 });
      await t.until(async () => (await inFrame(t, (doc) => doc.querySelector(".Bar > .badge") != null)), { what: "the badge inside the bar" });
    });
    await t.step("Dragging stays smooth with about 500 elements", async () => {
      const cell = await clickIn(t, ".cell", { nth: 40, fx: 0.98, fy: 0.5 });
      const frames = await t.page.evaluate(() => {
        window.__frames = [];
        let last = performance.now();
        const tick = (now) => {
          window.__frames.push(now - last);
          last = now;
          window.__raf = requestAnimationFrame(tick);
        };
        window.__raf = requestAnimationFrame(tick);
      });
      void frames;
      await t.page.mouse.move(cell.x, cell.y);
      await t.page.mouse.down();
      for (let i = 1; i <= 90; i++) await t.page.mouse.move(cell.x + Math.sin(i / 8) * 180, cell.y + i * 2);
      const times = await t.page.evaluate(() => {
        cancelAnimationFrame(window.__raf);
        return window.__frames.slice(2);
      });
      await t.page.mouse.move(cell.x, cell.y);
      await t.page.mouse.up();
      const sorted = [...times].sort((a, b) => a - b);
      const p90 = sorted[Math.floor(sorted.length * 0.9)] ?? 0;
      const mean = times.reduce((a, b) => a + b, 0) / Math.max(1, times.length);
      console.log(`       drag frames: ${times.length}, mean ${mean.toFixed(1)}ms, p90 ${p90.toFixed(1)}ms`);
      const limit = process.env.CI ? 60 : 24;
      if (mean > limit) throw new Error(`dragging averaged ${mean.toFixed(1)}ms a frame`);
    });
    await t.step("Leaving right after a change still saves it", async () => {
      await clickIn(t, "button", { double: true });
      const field = t.page.getByRole("textbox", { name: "Edit text" });
      await field.fill("Export all");
      await field.press("Enter");
      await t.tap(editor(t).getByRole("button", { name: "All options" }));
      await t.until(async () => (await file(t, id, `${DIR}/A.r2.html`)).includes(">Export all</button>"), { what: "the last change in the saved file" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await openEditor(t, "A · Dense list");
      await clickIn(t, "button");
      await t.see(editor(t).getByText("Button · Export all").first());
    });
  },
};
