import { bigRepo } from "../lib/bigrepo.mjs";
import { crawl } from "../lib/crawl.mjs";
import { richShop } from "../lib/rich.mjs";

/** A repository like most real ones: an Expo app with a big map, five README-style docs filed under no screen, no designs. CRAWL_REPO crawls a copy of a real one instead. */
async function pocket(t) {
  if (process.env.CRAWL_REPO) {
    await t.open(process.env.CRAWL_REPO);
    const setup = await t.rpc("repo.setup", { repo: t.repo });
    if (!setup.configured) {
      await t.rpc("config.save", { repo: t.repo, config: setup.config });
      await t.page.reload();
    }
    const [first] = await t.rpc("features.list", { repo: t.repo });
    return { goal: first?.id, screen: (await t.rpc("map.get", { repo: t.repo })).map.areas[0]?.screens[0]?.id };
  }
  await t.open(t.fixture("pocket"));
  await t.rpc("feature.create", { repo: t.repo, description: "Split a bill with friends\nSend each friend their share." });
  const goal = await t.rpc("feature.create", { repo: t.repo, description: "Savings goal on Home\nShow how close this month is to the goal." });
  await t.rpc("spec.approve", { repo: t.repo, id: goal.id });
  await t.page.reload();
  return { goal: goal.id, screen: "budget" };
}

export default {
  "Crawl the sample shop": async (t) => {
    await t.step("Open the sample shop", () => t.open(t.fixture()));
    await crawl(t, "shop", [
      ["Every sidebar page", (c) => c.run()],
      ["Every sidebar page, dark", async (c) => {
        await t.theme("dark");
        await c.run({ label: "dark · " });
      }],
    ]);
  },

  "Crawl Northwind": async (t) => {
    let ids;
    await t.step("Northwind with features at every stage", async () => {
      ({ ids } = await richShop(t));
    });
    await crawl(t, "northwind", [
      ["Every sidebar page", (c) => c.run()],
      ["A feature at each stage", async (c) => {
        for (const [stage, id] of Object.entries(ids)) await c.visit(`${stage} ${id}`, { name: "feature", id });
      }],
      ["A screen page", (c) => c.visit("Screen page", { name: "screen", screen: "checkout" })],
      ["Workers of each feature", async (c) => {
        for (const [stage, id] of Object.entries(ids)) await c.visit(`Workers ${stage} ${id}`, { name: "workers", id });
      }],
    ]);
  },

  "Crawl two repositories": async (t) => {
    await t.step("Shop and pocket in the sidebar with a feature each", async () => {
      const [, pocket] = await t.openAll([t.fixture(), t.fixture("pocket")], { name: "work" });
      await t.rpc("feature.create", { repo: t.repo, description: "Show the cart count in the header\nCustomers see how many items are in the cart." });
      const goal = await t.rpc("feature.create", { repo: pocket.path, description: "Savings goal on Home\nShow how close this month is to the goal." });
      await t.rpc("spec.approve", { repo: pocket.path, id: goal.id });
      await t.page.reload();
    });
    await crawl(t, "two-repos", [
      ["Every sidebar page", (c) => c.run()],
      ["All work and Done in Korean, dark", async (c) => {
        await t.theme("dark");
        await t.lang("ko");
        await c.run({ only: [0, 1], label: "ko · " });
      }],
    ]);
  },

  "Crawl a sparse Expo app": async (t) => {
    let ids;
    await t.step("An Expo app with 15 screens, 5 unfiled docs and no designs", async () => {
      ids = await pocket(t);
    });
    await crawl(t, "pocket", [
      ["Every sidebar page", (c) => c.run()],
      ["A feature with an approved spec", (c) => (ids.goal ? c.visit("Feature", { name: "feature", id: ids.goal }) : undefined)],
      ["Its Workers with none yet", (c) => (ids.goal ? c.visit("Workers", { name: "workers", id: ids.goal }) : undefined)],
      ["A screen page", (c) => (ids.screen ? c.visit("Screen page", { name: "screen", screen: ids.screen }) : undefined)],
      ["Docs, Designs and Map in Korean, dark", async (c) => {
        await t.theme("dark");
        await t.lang("ko");
        await c.run({ only: [3, 4, 5], label: "ko · " });
      }],
    ]);
  },

  "Crawl a big backend in Korean": async (t) => {
    let ids;
    await t.step("A backend with 42 domains, 1,051 endpoints, 67 docs and a 104-message chat", async () => {
      ({ ids } = await bigRepo(t));
      await t.lang("ko");
    });
    await crawl(t, "bigco", [
      ["Every sidebar page", (c) => c.run({ label: "ko · " })],
      ["The feature with the long chat", (c) => c.visit("ko · long chat", { name: "feature", id: ids.long })],
      ["The failed feature and the draft", async (c) => {
        await c.visit("ko · failed", { name: "feature", id: ids.failed });
        await c.visit("ko · draft", { name: "feature", id: ids.draft });
      }],
    ]);
  },
};
