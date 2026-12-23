// The layout guard: the crawler on a large window in Korean, measuring every state it reaches (lib/crawl.mjs → layout).
// Violations already there are listed in e2e/layout-baseline.json, which may only shrink; a new one fails.
//   LAYOUT_BASELINE=write node apps/desktop/e2e/run.mjs layout   rewrites the lists after fixing some
import { bigRepo } from "../lib/bigrepo.mjs";
import { crawl } from "../lib/crawl.mjs";

const WINDOW = { width: 1728, height: 1084 };

export default {
  "Layout on a big backend in Korean": async (t) => {
    let ids;
    await t.step("A backend with 42 domains, 1,051 endpoints, 67 docs and a 104-message chat, at 1728×1084", async () => {
      await t.page.setViewportSize(WINDOW);
      ({ ids } = await bigRepo(t));
      await t.lang("ko");
    });
    await crawl(
      t,
      "bigco",
      [
        ["Every sidebar page", (c) => c.run({ label: "ko · " })],
        ["The feature with the long chat", (c) => c.visit("ko · long chat", { name: "feature", id: ids.long })],
        ["The failed feature and the draft", async (c) => {
          await c.visit("ko · failed", { name: "feature", id: ids.failed });
          await c.visit("ko · draft", { name: "feature", id: ids.draft });
        }],
        ["Finished work, Review, Resources, Ports and New feature", async (c) => {
          for (const name of ["done", "review", "resources", "ports", "new", "report"]) await c.visit(`ko · ${name}`, { name });
        }],
      ],
      { layout: true },
    );
  },

  "Layout on a sparse Expo app in Korean": async (t) => {
    // CRAWL_REPO=<a copy of a repository> measures that repository instead and only reports: its violations are not held against the baseline.
    const real = process.env.CRAWL_REPO;
    let goal;
    await t.step("An Expo app with 15 screens, 5 unfiled docs and no designs, at 1728×1084", async () => {
      await t.page.setViewportSize(WINDOW);
      if (real) {
        await t.open(real);
        const setup = await t.rpc("repo.setup", { repo: t.repo });
        if (!setup.configured) await t.rpc("config.save", { repo: t.repo, config: setup.config });
        goal = (await t.rpc("features.list", { repo: t.repo }))[0];
      } else {
        await t.open(t.fixture("pocket"));
        await t.rpc("feature.create", { repo: t.repo, description: "Split a bill with friends\nSend each friend their share." });
        goal = await t.rpc("feature.create", { repo: t.repo, description: "Savings goal on Home\nShow how close this month is to the goal." });
        await t.rpc("spec.approve", { repo: t.repo, id: goal.id });
      }
      await t.lang("ko");
    });
    await crawl(
      t,
      real ? "real" : "pocket",
      [
        ["Every sidebar page", (c) => c.run({ label: "ko · " })],
        ["A feature", (c) => (goal ? c.visit("ko · feature", { name: "feature", id: goal.id }) : undefined)],
        ["A screen page", (c) => (real ? undefined : c.visit("ko · screen", { name: "screen", screen: "budget" }))],
      ],
      { layout: true, report: !!real },
    );
  },
};
