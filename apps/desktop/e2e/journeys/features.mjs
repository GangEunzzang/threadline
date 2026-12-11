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

  "Filter and pin features": async (t) => {
    await t.open(t.fixture());
    await t.step("Two features in progress", async () => {
      await t.feature("Show the cart count in the header", { approve: false });
      await t.feature("Let customers remove an item", { approve: false });
      await t.page.reload();
      await t.see("Let customers remove an item");
      await t.see("Show the cart count in the header");
    });
    await t.step("Shipped tab is empty", async () => {
      await t.tap(t.page.getByRole("tab", { name: "Shipped" }));
      await t.see("Nothing here yet.");
    });
    await t.step("All tab lists both", async () => {
      await t.tap(t.page.getByRole("tab", { name: "All" }));
      await t.see("Let customers remove an item");
    });
    await t.step("Pin FEAT-1 to the sidebar", async () => {
      await t.tap(t.page.getByRole("button", { name: "Pin FEAT-1 to the sidebar" }).first());
      await t.see(t.page.getByRole("button", { name: "Unpin FEAT-1 from the sidebar" }).first());
      const sidebar = t.page.locator("aside, nav").filter({ hasText: "Repositories" }).first();
      await t.see(sidebar.getByText("Show the cart count in the header").first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see("Let customers remove an item");
    });
  },

  "Empty list in Korean": async (t) => {
    await t.open(t.fixture());
    await t.step("Empty list in English", async () => {
      await t.see("Start your first feature");
    });
    await t.step("Empty list in Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "새 기능" }).first());
      const body = await t.page.locator("main").innerText();
      const english = ["Start your first feature", "New feature", "Nothing here yet"].filter((w) => body.includes(w));
      if (english.length) throw new Error(`English left in Korean: ${english.join(", ")}`);
    });
  },

  "Agent status while it loads": async (t) => {
    await t.open(t.fixture());
    await t.step("The sidebar never says no agent while it is still checking", async () => {
      await t.page.reload();
      const seen = new Set();
      const end = Date.now() + 4000;
      while (Date.now() < end) {
        const text = await t.page.locator("aside").last().innerText().catch(() => "");
        for (const s of ["No agent found", "Claude Code · Codex ready", "Starting background service…"]) if (text.includes(s)) seen.add(s);
        if (seen.has("Claude Code · Codex ready")) break;
        await new Promise((r) => setTimeout(r, 15));
      }
      if (seen.has("No agent found")) throw new Error(`showed "No agent found" before the agents were detected (saw: ${[...seen].join(" → ")})`);
      if (!seen.has("Claude Code · Codex ready")) throw new Error(`never showed the stand-in agents as ready (saw: ${[...seen].join(" → ")})`);
    });
  },

  "From an issue without a tracker": async (t) => {
    await t.open(t.fixture());
    await t.step("Open New feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "New feature" }).first());
      await t.see("What do you want to build?");
    });
    await t.step("Pick From an issue", async () => {
      await t.tap(t.page.getByText("From an issue", { exact: true }).first());
      await t.see("Connect GitHub, Linear or Jira to start features from issues.");
    });
  },

  "Move through the list with the keyboard": async (t) => {
    await t.open(t.fixture());
    await t.step("Three features", async () => {
      for (const title of ["Show the cart count in the header", "Let customers remove an item", "Save the cart between visits"]) await t.feature(title, { approve: false });
      await t.page.reload();
      await t.see("Save the cart between visits");
    });
    await t.step("↓ and J move down the rows", async () => {
      await t.page.locator("body").click({ position: { x: 900, y: 700 } });
      await t.page.keyboard.press("ArrowDown");
      await t.page.keyboard.press("j");
      const focused = await t.page.evaluate(() => document.activeElement?.textContent ?? "");
      if (!focused.includes("Let customers remove an item")) throw new Error(`focus is on "${focused}"`);
    });
    await t.step("Enter opens it", async () => {
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByText("FEAT-2 · Let customers remove an item").first());
    });
  },

  "An empty list starts from an issue": async (t) => {
    await t.open(t.fixture());
    await t.step("A repository with no features", async () => {
      await t.see("Start your first feature");
      if (await t.page.getByText(/sample project/).count()) throw new Error("it offers a sample project inside a real repository");
    });
    await t.step("Start from an issue", async () => {
      await t.tap(t.page.getByRole("button", { name: "start from an issue" }));
      await t.see(t.page.getByRole("tab", { name: "From an issue", selected: true }));
    });
    await t.step("You decide reads quiet, not orange", async () => {
      const color = (sel) => t.page.getByText(sel, { exact: true }).first().evaluate((el) => getComputedStyle(el).color);
      const muted = await t.page.evaluate(() => {
        const probe = document.createElement("span");
        probe.style.color = "var(--tl-muted)";
        document.body.append(probe);
        const c = getComputedStyle(probe).color;
        probe.remove();
        return c;
      });
      if ((await color("You decide")) !== muted) throw new Error("You decide isn't muted");
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.nav("기능");
      await t.see(t.page.getByRole("button", { name: "이슈에서 시작" }));
    });
  },
};
