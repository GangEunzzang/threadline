import { renameSync } from "node:fs";
import { REVIEW_PACKS } from "../lib/reviewPacks.mjs";
import { costlyFeature } from "../lib/costs.mjs";

/** Two repositories with work in each: the shop has a spec waiting on you, the pocket app has a feature the agent built. */
async function twoRepos(t) {
  const shop = t.fixture("shop");
  const pocket = t.fixture("pocket");
  const [, pocketInfo] = await t.openAll([shop, pocket]);
  const waiting = await t.rpc("feature.create", { repo: t.repo, description: "Show the cart count in the header\nCustomers see how many items are in the cart." });
  const built = await t.rpc("feature.create", { repo: pocketInfo.path, description: "Savings goal on Home\nShow how close this month is to the goal." });
  await t.rpc("spec.approve", { repo: pocketInfo.path, id: built.id });
  await t.rpc("message.send", { repo: pocketInfo.path, id: built.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
  await t.until(async () => {
    const f = await t.rpc("feature.get", { repo: pocketInfo.path, id: built.id });
    return f.last_run && !f.last_run.running ? f : null;
  }, { timeout: 30_000, what: "the pocket build to finish" });
  return { pocket: pocketInfo, waiting, built };
}

const main = (t) => t.page.locator("main");

export default {
  "Show what each feature cost": async (t) => {
    let shop;
    await t.step("Two repositories: the pocket app has three runs, the shop has a feature with none", async () => {
      const [, pocket] = await t.openAll([t.fixture("shop"), t.fixture("pocket")]);
      shop = t.repo;
      await t.rpc("feature.create", { repo: shop, description: "Show the cart count in the header" });
      await costlyFeature(t, pocket.path);
    });
    await t.step("All work → Cost", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see(main(t).getByText("Savings goal on Home"));
      if ((await main(t).getByText("$0.84").count()) > 0) throw new Error("the cost column shows before it is turned on");
      await t.tap(main(t).getByRole("button", { name: "Cost" }));
      const row = main(t).getByRole("button", { name: /Savings goal on Home/ });
      await t.see(row.getByText("$0.84"));
      const title = await row.getByText("$0.84").getAttribute("title");
      if (!title?.includes("3 runs")) throw new Error(`the cost says ${title}`);
      await t.see(main(t).getByRole("button", { name: /Show the cart count/ }).getByText("—"));
    });
    await t.step("It stays on after a reload, in dark", async () => {
      await t.theme("dark");
      await t.see(main(t).getByRole("button", { name: /Savings goal on Home/ }).getByText("$0.84"));
    });
  },
  "See all work across repositories": async (t) => {
    let ctx;
    await t.step("Two repositories with work in each", async () => {
      ctx = await twoRepos(t);
    });
    await t.step("All work from the top of the sidebar", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see(main(t).getByRole("heading", { name: /shop-/ }));
      await t.see(main(t).getByRole("heading", { name: /pocket-/ }));
      await t.see(main(t).getByText("Show the cart count in the header"));
      await t.see(main(t).getByText("Savings goal on Home"));
      await t.see(main(t).getByText("Waiting on you").first());
    });
    await t.step("The sidebar counts what needs you in every repository", async () => {
      await t.see(t.page.locator("aside").getByLabel("2 waiting on you, every repository"));
    });
    await t.step("Needs me lists both; Running has nothing", async () => {
      await t.tap(t.page.getByRole("tab", { name: /Needs me/ }));
      await t.see(main(t).getByText("Show the cart count in the header"));
      await t.see(main(t).getByText("Savings goal on Home"));
      await t.tap(t.page.getByRole("tab", { name: /Running/ }));
      await t.see("No agent is running.");
      await t.until(async () => (await main(t).getByText("Savings goal on Home").count()) === 0, { what: "the list to filter" });
    });
    await t.step("Keyboard: move down and open the pocket feature in its repository", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^All/ }));
      await main(t).locator("[data-nav]").first().focus();
      await t.page.keyboard.press("ArrowDown");
      const focused = await t.page.evaluate(() => document.activeElement?.getAttribute("aria-label") ?? "");
      if (!focused.includes(ctx.built.id) && !focused.includes(ctx.waiting.id)) throw new Error(`focus is on ${focused}`);
      await main(t).getByRole("button", { name: new RegExp(`Open ${ctx.built.id} in pocket-`) }).focus();
      await t.page.keyboard.press("Enter");
      await t.see(t.page.locator("header").getByText("Savings goal on Home"));
      const current = await t.page.evaluate(() => JSON.parse(localStorage.getItem("threadline.repo") ?? "{}").path);
      if (current !== ctx.pocket.path) throw new Error(`current repository is ${current}`);
    });
    await t.step("⌘K reaches All work", async () => {
      await t.page.keyboard.press("ControlOrMeta+k");
      await t.page.keyboard.type("All work");
      await t.page.keyboard.press("Enter");
      await t.see(main(t).getByRole("heading", { name: /pocket-/ }));
    });
    await t.step("Korean, dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.see(t.page.getByRole("tab", { name: /내 차례/ }));
      await t.see(main(t).getByText("Savings goal on Home"));
    });
    await t.step("A 1280×800 window with the guide open keeps titles readable", async () => {
      await t.page.setViewportSize({ width: 1280, height: 800 });
      await t.page.evaluate(() => localStorage.setItem("threadline.guide", "open"));
      await t.page.reload();
      await t.see(main(t).getByText("Savings goal on Home"));
      const row = await main(t).getByText("Savings goal on Home").first().boundingBox();
      if (!row || row.width < 100) throw new Error(`the row title is ${row?.width ?? 0}px wide`);
      await t.tap(main(t).getByText("Savings goal on Home").first());
      const crumb = t.page.locator("header nav").getByText("Savings goal on Home");
      await t.see(crumb);
      const box = await crumb.boundingBox();
      if (!box || box.width < 100) throw new Error(`the feature title in the header is ${box?.width ?? 0}px wide`);
      const clipped = await t.page.locator("[role=tablist] [role=tab]").evaluateAll((tabs) => tabs.filter((b) => b.scrollWidth > b.clientWidth + 1).map((b) => b.textContent));
      if (clipped.length) throw new Error(`stage tabs spill over: ${clipped.join(", ")}`);
    });
  },

  "Review finished work in the Done inbox": async (t) => {
    let ctx;
    await t.step("Two repositories; the pocket app's build finished", async () => {
      ctx = await twoRepos(t);
    });
    await t.step("Done lists the build as new", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Done/ }));
      await t.see(main(t).getByText("Build done").first());
      await t.see(main(t).getByRole("img", { name: "New" }).first());
      await t.see(t.page.locator("aside").getByLabel(/finished, not reviewed/));
    });
    await t.step("Select it and mark it reviewed", async () => {
      await t.tap(main(t).getByRole("checkbox", { name: new RegExp(`${ctx.built.id}`) }).first());
      await t.see(main(t).getByText("1 selected"));
      await t.tap(main(t).getByRole("toolbar").getByRole("button", { name: "Mark reviewed" }));
      await t.see("All caught up");
    });
    await t.step("All shows it again, read; archive and undo", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^All/ }));
      await t.see(main(t).getByText("Build done").first());
      await t.tap(main(t).getByRole("checkbox", { name: "Select all" }));
      await t.tap(main(t).getByRole("toolbar").getByRole("button", { name: "Archive" }));
      await t.see(t.page.getByRole("status").filter({ hasText: /Archived/ }));
      await t.until(async () => (await main(t).getByText("Build done").count()) === 0, { what: "archived items to hide" });
      await t.tap(t.page.getByRole("status").getByRole("button", { name: "Undo" }));
      await t.see(main(t).getByText("Build done").first());
    });
    await t.step("Mark unread, then Mark all reviewed", async () => {
      await main(t).getByText("Build done").first().hover();
      await t.tap(main(t).getByRole("button", { name: "Mark unread" }).first());
      await t.see("finished since you last looked");
      await t.tap(t.page.getByRole("button", { name: "Mark all reviewed" }));
      await t.see("All caught up");
    });
    await t.step("Open goes to the feature in its repository", async () => {
      await t.tap(main(t).getByRole("button", { name: new RegExp(`Build done: ${ctx.built.id}`) }).first());
      await t.see(t.page.locator("header").getByText("Savings goal on Home"));
    });
    await t.step("Korean, dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^완료/ }));
      await t.see("모두 확인함");
      await t.tap(t.page.getByRole("tab", { name: /^전체/ }));
      await t.see(main(t).getByText("빌드 완료").first());
    });
  },

  "Empty and error states": async (t) => {
    const repo = t.fixture();
    await t.step("A repository with nothing started, and one that is gone", async () => {
      await t.openAll([repo], { name: "work" }, [{ path: "/nowhere/ghost", name: "ghost", branch: "main" }]);
    });
    await t.step("All work says the gone one's folder is missing and offers to find it", async () => {
      await t.see(main(t).getByRole("heading", { name: "ghost", exact: true }));
      await t.see(main(t).getByRole("heading", { name: "The folder for ghost is gone" }));
      await t.see(main(t).getByRole("button", { name: "Locate folder…" }));
      if (await main(t).getByText(/Couldn’t load ghost/).count()) throw new Error("the raw load error still shows");
    });
    await t.step("Without the missing repository it is the empty state", async () => {
      await t.page.evaluate(() => {
        const repos = JSON.parse(localStorage.getItem("threadline.repos") ?? "[]").filter((r) => r.name !== "ghost");
        localStorage.setItem("threadline.repos", JSON.stringify(repos));
      });
      await t.page.reload();
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^All work/ }));
      await t.see("Nothing in progress");
      await t.see(main(t).getByRole("button", { name: "New feature" }));
    });
    await t.step("Done is empty too", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Done/ }));
      await t.see("Nothing finished yet");
    });
    await t.step("Empty, Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^전체 작업/ }));
      await t.see("진행 중인 작업 없음");
    });
  },

  "A repository whose folder was deleted": async (t) => {
    const shop = t.fixture("shop");
    const pocket = t.fixture("pocket");
    const moved = `${pocket}-moved`;
    let name;
    await t.step("Two repositories, then the pocket app's folder is moved away", async () => {
      const [, info] = await t.openAll([shop, pocket], { name: "work" }, [{ path: "/nowhere/ghost", name: "ghost", branch: "HEAD" }]);
      name = info.name;
      await t.rpc("feature.create", { repo: info.path, description: "Savings goal on Home\nShow how close this month is to the goal." });
      renameSync(pocket, moved);
      await t.page.reload();
    });
    const gone = () => main(t).getByRole("heading", { name: `The folder for ${name} is gone` });
    await t.step("The sidebar marks it, and All work shows one calm card for it", async () => {
      await t.see(t.page.locator("aside").getByText("Folder not found").first(), 15_000);
      await t.see(gone());
      if ((await gone().count()) !== 1) throw new Error(`the card shows ${await gone().count()} times`);
      if (await main(t).getByText(/Couldn’t load|isn’t inside a git repository/).count()) throw new Error("a raw error still shows");
    });
    await t.step("Every screen of it ends in the same card: no banners, no endless skeletons", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: new RegExp(`^${name}`) }));
      for (const page of ["Features", "Designs", "Map", "Docs", "Releases"]) {
        await t.nav(page);
        await t.see(gone(), 10_000);
        await t.page.waitForTimeout(1500);
        const alerts = await main(t).getByRole("alert").count();
        const skeletons = await main(t).locator('[class*="skeleton" i]').count();
        if (alerts !== 1 || skeletons) throw new Error(`${page}: ${alerts} alerts and ${skeletons} skeletons`);
      }
    });
    await t.step("In Korean and dark", async () => {
      await t.theme("dark");
      await t.lang("ko");
      await t.see(main(t).getByRole("heading", { name: `${name} 폴더를 찾을 수 없어요` }));
      await t.see(main(t).getByRole("button", { name: "폴더 찾기…" }));
      await t.lang("en");
    });
    await t.step("Locate folder… points it at where it is now", async () => {
      await t.page.evaluate((path) => window.__tl.dialogs.push(path), moved);
      await t.tap(main(t).getByRole("button", { name: "Locate folder…" }));
      await t.see(t.page.locator("aside").getByRole("button", { name: new RegExp(`^${name}-moved`) }), 15_000);
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^Features/ }));
      await t.see(main(t).getByText("Savings goal on Home"), 15_000);
      const repos = await t.page.evaluate(() => JSON.parse(localStorage.getItem("threadline.repos") ?? "[]").map((r) => r.path));
      if (repos.includes(pocket)) throw new Error(`the old path is still in the sidebar: ${repos.join(", ")}`);
    });
    await t.step("Remove from sidebar lets the other gone one go", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /^ghost/ }));
      await t.tap(main(t).getByRole("button", { name: "Remove from sidebar" }));
      await t.until(async () => (await t.page.locator("aside").getByRole("button", { name: /^ghost/ }).count()) === 0, { what: "ghost to leave the sidebar" });
    });
  },
  ...REVIEW_PACKS,
};
