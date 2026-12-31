import { richShop } from "../lib/rich.mjs";

const palette = (t, name = "Command palette") => t.page.getByRole("dialog", { name });
const search = (t) => palette(t).getByRole("combobox");

async function openPalette(t) {
  await t.page.locator("body").click({ position: { x: 700, y: 10 } });
  await t.page.keyboard.press("ControlOrMeta+k");
  await t.see(palette(t));
}

export default {
  "Jump anywhere with ⌘K": async (t) => {
    await t.open(t.fixture());
    await t.rpc("feature.create", { repo: t.repo, description: "Show the cart count in the header" });
    await t.page.reload();
    await t.step("⌘K opens the palette", () => openPalette(t));
    await t.step("Type settings and press Enter", async () => {
      await search(t).fill("settings");
      await t.see(palette(t).getByRole("option", { name: /Settings/ }).first());
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByRole("heading", { name: "General" }));
    });
    await t.step("⌘K, type the feature's title, Enter", async () => {
      await openPalette(t);
      await search(t).fill("cart count");
      await t.see(palette(t).getByRole("option", { name: /FEAT-1/ }).first());
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByText("FEAT-1 · Show the cart count in the header").first());
    });
    await t.step("Nothing matches shows plainly; Esc closes", async () => {
      await openPalette(t);
      await search(t).fill("zzzz");
      await t.see(palette(t).getByText("Nothing matches “zzzz”."));
      await t.page.keyboard.press("Escape");
      await t.until(async () => !(await palette(t).isVisible()), { what: "the palette to close" });
    });
  },

  "Keyboard shortcuts sheet": async (t) => {
    await t.open(t.fixture());
    await t.step("⌘/ opens the shortcuts sheet", async () => {
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+/");
      await t.see(palette(t, "Keyboard shortcuts"));
      await t.see(palette(t, "Keyboard shortcuts").getByText("Command palette").first());
    });
    await t.step("Shortcuts sheet in dark", async () => {
      await t.theme("dark");
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+/");
      await t.see(palette(t, "Keyboard shortcuts"));
    });
    await t.step("Change shortcuts opens the editor", async () => {
      await t.tap(palette(t, "Keyboard shortcuts").getByRole("button", { name: "Change shortcuts" }));
      await t.see(t.page.getByRole("heading", { name: /Keyboard shortcuts|Shortcuts/ }).first());
      if (await palette(t, "Keyboard shortcuts").isVisible()) throw new Error("the sheet stayed open");
    });
  },

  "Palette in Korean": async (t) => {
    await t.open(t.fixture());
    await t.step("⌘K in Korean", async () => {
      await t.lang("ko");
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+k");
      await t.see(palette(t, "명령 팔레트"));
      await t.see(t.page.getByPlaceholder("기능, 화면, API, 문서, 세션, 페이지, 동작 검색…"));
      const text = await palette(t, "명령 팔레트").innerText();
      const english = ["Go to", "Actions", "Settings", "New feature"].filter((w) => text.includes(w));
      if (english.length) throw new Error(`English in the Korean palette: ${english.join(", ")}`);
    });
  },

  "Do the next step from ⌘K": async (t) => {
    await t.open(t.fixture());
    const f = await t.feature("Show the cart count in the header\n\n## Done when\n- The header shows the count", { build: false });
    await t.rpc("design.skip", { repo: t.repo, id: f.id });
    await t.goFeature(f.id);
    t.scenario([{ mode: "edit", text: "Built the count." }]);
    await t.step("⌘K lists the feature's next step first", async () => {
      await openPalette(t);
      const first = palette(t).getByRole("option").first();
      await t.see(first);
      await t.until(async () => (await first.innerText()).includes("Next step: Start building"), { what: "the next step to be the first option" });
    });
    await t.step("Enter does it", async () => {
      await t.page.keyboard.press("Enter");
      await t.see("Built the count.", 20_000);
    });
  },

  "Search screens and docs from ⌘K": async (t) => {
    await t.step("Northwind", async () => {
      await richShop(t, { stages: false });
    });
    await t.step("⌘K, type checkout", async () => {
      await openPalette(t);
      await search(t).fill("checkout");
      await t.see(palette(t).getByText("Screens", { exact: true }), 15_000);
      await t.see(palette(t).getByRole("option", { name: /^Checkout\s*Screen/ }).first());
      await t.see(palette(t).getByRole("option", { name: /Checkout screens\s*Doc/ }).first());
    });
    await t.step("Pick the Checkout screen", async () => {
      await t.tap(palette(t).getByRole("option", { name: /^Checkout\s*Screen/ }).first());
      await t.see(t.page.getByRole("button", { name: "Map" }).first());
      await t.until(async () => (await t.page.evaluate(() => Object.entries(localStorage).find(([k]) => k.startsWith("threadline.view."))?.[1] ?? "")).includes('"screen":"checkout"'), { what: "the screen page" });
    });
    await t.step("⌘K, type deploy, pick the doc", async () => {
      await openPalette(t);
      await search(t).fill("deploy");
      await t.tap(palette(t).getByRole("option", { name: /^Deploy\s*Doc/ }).first());
      await t.see(t.page.getByRole("heading", { name: "Deploy" }));
    });
  },

  "Star Threadline on GitHub": async (t) => {
    const card = (name = "Enjoying Threadline?") => t.page.getByRole("complementary", { name });
    const fromMenu = async (more = "Help and settings", star = "Star on GitHub") => {
      await t.tap(t.page.getByRole("button", { name: more }));
      await t.tap(t.page.getByRole("menuitem", { name: star }));
    };
    const starCalls = () => t.calls("gh").filter((c) => c.args.join(" ").includes("--method PUT"));
    t.gh({ auth: true, replies: [{ args: "viewerHasStarred", stdout: "false\n" }] });
    await t.open(t.fixture());
    await t.step("With nothing finished yet the card stays away", async () => {
      await t.see(t.page.getByRole("button", { name: "Help and settings" }));
      if (await card().count()) throw new Error("asked for a star before any work was finished");
      if (t.calls("gh").some((c) => c.args.join(" ").includes("viewerHasStarred"))) throw new Error("asked GitHub before it was needed");
    });
    await t.step("The menu opens the card at the bottom right", async () => {
      await fromMenu();
      await t.see(card().getByRole("button", { name: "Star on GitHub" }));
      const box = await card().boundingBox();
      const { width, height } = t.page.viewportSize();
      if (width - box.x - box.width > 40 || height - box.y - box.height > 40) throw new Error(`not at the bottom right: ${JSON.stringify(box)}`);
      if (starCalls().length) throw new Error("starred without a click");
    });
    await t.step("When gh can't star, the button opens GitHub instead", async () => {
      await t.tap(card().getByRole("button", { name: "Star on GitHub" }));
      await t.tap(card().getByRole("button", { name: "Open GitHub" }));
      await t.until(async () => (await t.page.evaluate(() => window.__tl.opened)).some((o) => o.url === "https://github.com/GangEunzzang/threadline"), { what: "the browser to open" });
      await t.until(async () => !(await card().count()), { what: "the card to close" });
    });
    await t.step("The card in Korean", async () => {
      await t.page.evaluate(() => localStorage.setItem("threadline.lang", "ko"));
      await t.page.reload();
      await fromMenu("도움말과 설정", "GitHub에 별 주기");
      await t.see(card("Threadline이 도움이 됐나요?").getByRole("button", { name: "GitHub에 별 주기" }));
      await t.page.evaluate(() => localStorage.setItem("threadline.lang", "en"));
    });
    await t.step("One click stars it with the gh sign-in and says thanks", async () => {
      t.gh({ auth: true, replies: [{ args: "viewerHasStarred", stdout: "false\n" }, { args: "user/starred/GangEunzzang/threadline", stdout: "" }] });
      await t.page.reload();
      await fromMenu();
      await t.tap(card().getByRole("button", { name: "Star on GitHub" }));
      await t.see(card("Thank you for the star"));
      await t.tap(card("Thank you for the star").getByRole("button", { name: "Close" }));
    });
    await t.step("In Korean and dark, for someone who already starred", async () => {
      t.gh({ auth: true, replies: [{ args: "viewerHasStarred", stdout: "true\n" }] });
      await t.theme("dark");
      await t.page.evaluate(() => localStorage.setItem("threadline.lang", "ko"));
      await t.page.reload();
      await fromMenu("도움말과 설정", "GitHub에 별 주기");
      await t.see(card("별을 주셔서 고마워요"));
    });
  },

  "A few finished features bring up the star card once": async (t) => {
    const card = () => t.page.getByRole("complementary", { name: "Enjoying Threadline?" });
    t.gh({ auth: true, replies: [{ args: "viewerHasStarred", stdout: "false\n" }] });
    await richShop(t);
    await t.step("The card comes up by itself on All work", async () => {
      await t.tap(t.page.getByRole("button", { name: /^All work/ }).first());
      await t.see(card(), 30_000);
    });
    await t.step("Later puts it away, also after a reload", async () => {
      await t.tap(card().getByRole("button", { name: "Later" }));
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: "Help and settings" }));
      await t.page.waitForTimeout(1500); // why: proves the card does not come back
      if (await card().count()) throw new Error("it came back right after Later");
    });
  },

  "Find a domain then an endpoint then a table from ⌘K": async (t) => {
    await t.open(t.fixture("ledger"), { name: "map" });
    await t.see(t.page.getByRole("heading", { name: "8 domains" }), 30_000);
    await t.step("An endpoint by its path opens in its domain", async () => {
      await openPalette(t);
      await search(t).fill("/staff/payments");
      const hit = palette(t).getByRole("option", { name: /POST \/api\/v1\/staff\/payments\/\{payment_id\}\/refund.*Endpoint/ });
      await t.see(hit);
      await t.tap(hit);
      await t.see(t.page.getByRole("heading", { name: "Payments", exact: true }));
      await t.see(t.page.getByRole("group", { name: "POST /api/v1/staff/payments/{payment_id}/refund" }).getByText("refund_payment").first());
    });
    await t.step("A domain by name", async () => {
      await openPalette(t);
      await search(t).fill("invoic");
      await t.tap(palette(t).getByRole("option", { name: /^Invoices/ }).first());
      await t.see(t.page.getByRole("heading", { name: "Invoices", exact: true }));
    });
    await t.step("A table by name", async () => {
      await openPalette(t);
      await search(t).fill("payment_methods");
      await t.tap(palette(t).getByRole("option", { name: /payment_methods/ }).first());
      await t.see(t.page.getByRole("heading", { name: "Payment methods", exact: true }));
    });
  },
};
