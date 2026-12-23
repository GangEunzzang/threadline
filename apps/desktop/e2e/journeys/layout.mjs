// The layout guard: the crawler in Korean, measuring every state it reaches (lib/crawl.mjs → layout) in two windows:
// 1728×1084 light, pressing every tab and filter, then 1440×900 Solarized dark, opening every page once.
// Violations already there are listed in e2e/layout-baseline.json by the screen that owns them; a new one fails.
//   LAYOUT_BASELINE=write node apps/desktop/e2e/run.mjs layout   rewrites the lists after fixing some
import { bigRepo } from "../lib/bigrepo.mjs";
import { crawl, layout } from "../lib/crawl.mjs";

const WIDE = { width: 1728, height: 1084, theme: "light" };
const LAPTOP = { width: 1440, height: 900, theme: "solarized-dark" };
const SMALL = { width: 1280, height: 800, theme: "dark" };
const NARROW = { width: 1024, height: 768, theme: "light" };
const OTHER_PAGES = ["done", "review", "resources", "ports", "new", "report", "agents", "agent-tools", "shortcuts"];

/** The pages Threadline writes from the code: the references with a page per group, and the wiki. */
async function generatedPages(t) {
  const view = await t.until(
    async () => {
      const v = await t.rpc("docs.get", { repo: t.repo });
      return v.docs.some((d) => d.path.startsWith("threadline/reference/api/")) ? v : null;
    },
    { timeout: 90_000, what: "the reference pages" }, // why: the daemon reads 1,051 routes and writes a page per group before the list settles
  );
  return view.docs.map((d) => d.path).filter((p) => p.startsWith("threadline/reference/") || p.startsWith("threadline/wiki/")).sort();
}

export default {
  "Layout on a big backend in Korean": async (t) => {
    let ids;
    let pages = [];
    let domain;
    await t.step("A backend with 42 domains, 1,051 endpoints, 67 docs and a 104-message chat, at 1728×1084", async () => {
      await t.page.setViewportSize(WIDE);
      ({ ids } = await bigRepo(t));
      await t.lang("ko");
      pages = await generatedPages(t);
      domain = (await t.rpc("domains.get", { repo: t.repo })).areas.flatMap((a) => a.domains)[0]?.id;
    });
    const features = async (c, visit, label = "ko · ") => {
      await c[visit](`${label}long chat`, { name: "feature", id: ids.long });
      await c[visit](`${label}failed`, { name: "feature", id: ids.failed });
      await c[visit](`${label}draft`, { name: "feature", id: ids.draft });
    };
    const generated = async (c, label) => {
      for (const path of pages) await c.look(`${label}${path.replace(/^threadline\//, "")}`, { name: "docs", path });
    };
    await crawl(
      t,
      "bigco",
      [
        ["Every sidebar page", (c) => c.run({ label: "ko · " })],
        ["The feature with the long chat, the failed one and the draft", (c) => features(c, "visit")],
        ["Finished work, Review, Resources, Ports, New feature, Report, Agents, Tools for agents and Shortcuts", async (c) => {
          for (const name of OTHER_PAGES) await c.visit(`ko · ${name}`, { name });
        }],
        ["A domain's page", (c) => (domain ? c.visit("ko · domain", { name: "domain", domain }) : undefined)],
        ["Every page of Settings", (c) => c.settings({ label: "ko · " })],
        [`Every generated reference and wiki page`, (c) => generated(c, "ko · ")],
        ["The same pages at 1440×900 in Solarized dark", async (c) => {
          await c.at(LAPTOP);
          await c.run({ label: "ko · laptop · ", explore: false });
          await features(c, "look", "ko · laptop · ");
          for (const name of OTHER_PAGES) await c.look(`ko · laptop · ${name}`, { name });
          if (domain) await c.look("ko · laptop · domain", { name: "domain", domain });
          await c.settings({ label: "ko · laptop · ", explore: false });
          await generated(c, "ko · laptop · ");
        }],
        ["Every screen again at 1280×800 in dark and at 1024×768 in light", async (c) => {
          for (const [label, window] of [["ko · 1280 · ", SMALL], ["ko · 1024 · ", NARROW]]) {
            await c.at(window);
            await c.run({ label, explore: false });
            await features(c, "look", label);
            for (const name of OTHER_PAGES) await c.look(`${label}${name}`, { name });
            if (domain) await c.look(`${label}domain`, { name: "domain", domain });
            await c.settings({ label, explore: false });
            // One page of each generated kind: they share a layout, and the two wide windows open them all.
            for (const path of [pages.find((p) => p.startsWith("threadline/reference/api/")), pages.find((p) => p.startsWith("threadline/wiki/")), pages.find((p) => /reference\/[^/]+\.md$/.test(p))]) if (path) await c.look(`${label}${path.replace(/^threadline\//, "")}`, { name: "docs", path });
          }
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
      await t.page.setViewportSize(WIDE);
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
    const generated = async (c, label) => {
      if (!real) return;
      const docs = (await t.rpc("docs.get", { repo: t.repo })).docs.map((d) => d.path).filter((p) => p.startsWith("threadline/reference/") || p.startsWith("threadline/wiki/"));
      for (const path of docs.sort()) await c.look(`${label}${path.replace(/^threadline\//, "")}`, { name: "docs", path });
    };
    await crawl(
      t,
      real ? "real" : "pocket",
      [
        ["Every sidebar page", (c) => c.run({ label: "ko · " })],
        ["A feature", (c) => (goal ? c.visit("ko · feature", { name: "feature", id: goal.id }) : undefined)],
        ["A screen page", (c) => (real ? undefined : c.visit("ko · screen", { name: "screen", screen: "budget" }))],
        ["Every page of Settings", (c) => c.settings({ label: "ko · " })],
        ["Every generated reference and wiki page", (c) => generated(c, "ko · ")],
        ["The same pages at 1440×900 in Solarized dark", async (c) => {
          await c.at(LAPTOP);
          await c.run({ label: "ko · laptop · ", explore: false });
          if (goal) await c.look("ko · laptop · feature", { name: "feature", id: goal.id });
          await c.settings({ label: "ko · laptop · ", explore: false });
          await generated(c, "ko · laptop · ");
        }],
      ],
      // The sample app's own names and docs are English, so an English sentence here says nothing about the interface; the big backend is the Korean one.
      { layout: true, report: !!real, english: !!real },
    );
  },

  "The guard catches what the audits found": async (t) => {
    const rules = async (html, lang = "ko") => {
      await t.page.setContent(`<!doctype html><html lang="${lang}"><body style="margin:0;font:13px/20px sans-serif">${html}</body></html>`);
      return (await t.page.evaluate(layout)).map((v) => v.rule);
    };
    const expectRule = async (what, html, rule, lang) => {
      const found = await rules(html, lang);
      if (!found.includes(rule)) throw new Error(`${what}: expected "${rule}", got ${JSON.stringify(found)}`);
    };
    const expectClean = async (what, html, lang) => {
      const found = await rules(html, lang);
      if (found.length) throw new Error(`${what}: expected nothing, got ${JSON.stringify(found)}`);
    };
    const row = (n) => Array.from({ length: n }, (_, i) => `<li class="_row_a1">항목 ${i + 1}</li>`).join("");
    const summary = "분기 마감 전에 반드시 확인해야 하는 항목과 예외 처리를 지점별로 정리한 요약입니다";
    await t.step("A squashed column: a summary wrapped to many lines in a sliver beside wide one-line columns", async () => {
      const table = (w) => `<div style="width:900px;overflow:auto"><table class="_table_a1" style="border-collapse:collapse"><tr><td style="white-space:nowrap">GET</td><td style="white-space:nowrap;width:700px">/inventory-items/{item_id}/attachments/{attachment_id}</td><td style="width:${w}px;min-width:${w}px">${summary}</td></tr></table></div>`;
      await expectRule("a 60px summary column", table(60), "squashed");
      await expectClean("a 420px summary column", table(420));
    });
    await t.step("More than 30 of the same row with nothing that cuts the list", async () => {
      await expectRule("88 rows", `<ul class="_list_a1">${row(88)}</ul>`, "uncapped");
      await expectClean("30 rows", `<ul class="_list_a1">${row(30)}</ul>`);
      await expectClean("88 rows behind a cap", `<ul class="_list_a1">${row(40)}<li data-count-more="48"><button>48개 더 보기</button></li></ul>`);
    });
    await t.step("A Korean particle template left unresolved", async () => {
      for (const text of ["AGENTS.md이(가) 저장소 밖 폴더를 가리켜요", "폴더을(를) 찾지 못했어요", "설정와(과) 규칙이 달라요", "이 파일은(는) 비어 있어요"]) await expectRule(text, `<p class="_line_a1">${text}</p>`, "particle");
      await expectClean("a resolved particle", `<p class="_line_a1">AGENTS.md가 저장소 밖 폴더를 가리켜요</p>`);
    });
    await t.step("A filled primary button that disconnects, deletes or clears", async () => {
      for (const label of ["연결 끊기", "삭제", "모두 지우기", "Disconnect"]) await expectRule(label, `<button class="_button_a1 _primary_a1">${label}</button>`, "destructive-primary");
      await expectClean("a secondary disconnect", `<button class="_button_a1">연결 끊기</button><button class="_button_a1 _primary_a1">연결</button>`);
      const half = "display:inline-block;height:28px;margin:0;border:0;padding:0 10px;vertical-align:top";
      await expectClean("a split button", `<span style="display:inline-flex"><button class="_primary_a1" style="${half}">전체 실행</button><button class="_primary_a1" style="${half}" aria-label="실행 옵션">▾</button></span>`);
      await expectRule("two primaries apart", `<button class="_primary_a1" style="${half}">전체 실행</button><span style="display:inline-block;width:40px"></span><button class="_primary_a1" style="${half}">새 기능</button>`, "primaries");
    });
    await t.step("A count that differs from the rows under it", async () => {
      const card = (said, shown, more) => `<section><h3>최근 작업 <span data-count-of="work">${said}</span></h3><ul data-count-list="work" data-count-total="${shown + more}">${row(shown)}${more ? `<li data-count-more="${more}"><button>${more}개 더 보기</button></li>` : ""}</ul></section>`;
      await expectRule("56 over 8 + 22", card(56, 8, 22), "count-mismatch");
      await expectClean("30 over 8 + 22", card(30, 8, 22));
      await expectClean("1,204 over 8 + 1,196", card("1,204", 8, 1196));
    });
    await t.step("An English sentence in the Korean interface, but not in code, a quote or the English interface", async () => {
      const line = "The agent could not finish the run before the limit.";
      await expectRule("a bare sentence", `<p class="_line_a1">${line}</p>`, "english");
      await expectClean("quoted material", `<blockquote><p>${line}</p></blockquote><div data-quoted><p>${line}</p></div><pre>${line}</pre>`);
      await expectClean("a product name in a Korean sentence", `<p class="_line_a1"><b>Claude Code</b>가 준비됐어요</p><p class="_line_a1">Claude Code</p>`);
      await expectClean("a method and a path", `<p class="_line_a1">POST /access-policies/bulk/archive</p><p class="_line_a1">GET /inventory-items/{item_id}/history read_history_inventory_items app/inventory_items/router.py</p>`);
      await expectClean("the English interface", `<p class="_line_a1">${line}</p>`, "en");
    });
  },
};
