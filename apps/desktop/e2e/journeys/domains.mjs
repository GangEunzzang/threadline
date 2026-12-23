import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { BIG, bigRepoFiles } from "../lib/bigrepo.mjs";
import { git } from "../lib/repo.mjs";

const SHOTS = process.env.DOMAIN_SHOTS;
const THEMES = (process.env.DOMAIN_SHOT_THEMES ?? "light,dark").split(",");

/** Keeps a picture of the screen in both themes (or the ones DOMAIN_SHOT_THEMES names) when DOMAIN_SHOTS names a folder. */
async function shots(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of THEMES) {
    await t.page.evaluate((th) => document.documentElement.setAttribute("data-theme", th), theme);
    await t.page.waitForTimeout(300);
    await t.page.screenshot({ path: join(SHOTS, `${name}-${theme}.png`) });
  }
  await t.page.evaluate(() => document.documentElement.setAttribute("data-theme", "light"));
}

const card = (t, name) => t.page.getByRole("button", { name: `Open ${name}`, exact: true });
const section = (t, name) => t.page.getByRole("region", { name, exact: true });

async function openLedger(t, options) {
  const repo = t.fixture("ledger", options);
  await t.open(repo, { name: "map" });
  await t.see(t.page.getByRole("heading", { name: "8 domains" }), 30_000);
  return repo;
}

export default {
  "A backend gets a domain map": async (t) => {
    await t.step("Open a FastAPI repository → Map", async () => {
      await openLedger(t);
      await t.see("24 endpoints · 6 tables · read from Celery, FastAPI, SQLAlchemy");
      if ((await t.page.getByRole("heading", { name: "Map your app’s screens" }).count()) > 0) throw new Error("the empty screen map shows on a backend");
    });
    await t.step("Areas hold domain cards with endpoints, files and docs", async () => {
      const invoices = card(t, "Invoices");
      await t.see(invoices);
      const text = await invoices.innerText();
      for (const part of ["9 endpoints", "2 tables", "2 docs", "covers "]) if (!text.includes(part)) throw new Error(`no "${part}" on the Invoices card: ${text}`);
      await t.see(t.page.getByRole("region", { name: "Billing and sales", exact: true }).getByRole("button", { name: "Open Payment methods" }));
      const customers = await card(t, "Customers").innerText();
      if (!customers.includes("No docs")) throw new Error(`Customers should have no docs: ${customers}`);
    });
    await shots(t, "domain-map");
    await t.step("Filter: no docs", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^No docs/ }));
      await t.see(card(t, "Customers"));
      if ((await card(t, "Invoices").count()) > 0) throw new Error("Invoices has docs and still shows under No docs");
    });
    await t.step("Filter: by area", async () => {
      await t.tap(t.page.getByRole("tab", { name: /^All/ }));
      await t.tap(t.page.getByRole("button", { name: "Area: All areas" }));
      await t.tap(t.page.getByRole("menu", { name: "Area" }).getByRole("menuitemradio", { name: /^Billing and sales/ }));
      await t.see(card(t, "Payments"));
      await t.see(t.page.getByRole("button", { name: "Area: Billing and sales" }));
      if ((await card(t, "Reports").count()) > 0) throw new Error("another area's domain still shows");
    });
    await t.step("Find a domain by name, then fold its area", async () => {
      await t.tap(t.page.getByRole("button", { name: "Area: Billing and sales" }));
      await t.tap(t.page.getByRole("menuitemradio", { name: /^All areas/ }));
      await t.page.getByRole("searchbox", { name: "Find a domain" }).fill("invo");
      await t.see(card(t, "Invoices"));
      if ((await card(t, "Payments").count()) > 0) throw new Error("the search kept a domain it doesn't name");
      await t.page.getByRole("searchbox", { name: "Find a domain" }).fill("");
      const billing = t.page.getByRole("region", { name: "Billing and sales", exact: true });
      await t.tap(billing.getByRole("button", { name: /^Billing and sales/, expanded: true }));
      await t.until(async () => (await card(t, "Payments").count()) === 0, { what: "the Billing and sales area to fold" });
      await t.see(card(t, "Reports"));
      await t.tap(billing.getByRole("button", { name: /^Billing and sales/, expanded: false }));
      await t.see(card(t, "Payments"));
    });
    await t.step("The map is saved for the team without the endpoints", async () => {
      const saved = await t.until(async () => {
        const log = git(t.repo, "log", "--format=%s", "-n", "3");
        return log.includes("Draft the domain map") ? git(t.repo, "show", "HEAD:threadline/domains.json") : null;
      }, { what: "the domain map to be committed" });
      const map = JSON.parse(saved);
      const invoices = map.areas.flatMap((a) => a.domains).find((d) => d.id === "invoices");
      if (invoices.dirs.join() !== "api/invoices,app/invoices" || "endpoints" in invoices) throw new Error(JSON.stringify(invoices));
      if (saved.length > 4000) throw new Error(`threadline/domains.json is ${saved.length} bytes`);
    });
  },

  "Open a domain then an endpoint": async (t) => {
    await openLedger(t);
    await t.step("Open Invoices", async () => {
      await t.tap(card(t, "Invoices"));
      await t.see(t.page.getByRole("heading", { name: "Invoices", exact: true }));
      await t.see(section(t, "Endpoints").getByText("/api/v1/staff/invoices/{invoice_id}/lines/{line_id}"));
      await t.see(section(t, "Data").getByText("invoice_lines").first());
      await t.see(section(t, "Data").getByRole("img", { name: "Relations" }));
      await t.see(section(t, "Docs").getByText("docs/invoices/usage.md"));
      await t.see(section(t, "Tests").getByText("tests/api/invoices/test_staff.py"));
      await t.see(section(t, "Jobs").getByText("worker.tasks.invoices_overdue.mark_overdue"));
      await t.see(section(t, "Rules").getByText("AGENTS.md", { exact: true }));
    });
    await shots(t, "domain-page");
    if (SHOTS) {
      await section(t, "Tests").scrollIntoViewIfNeeded();
      await shots(t, "domain-page-lower");
      await section(t, "Endpoints").scrollIntoViewIfNeeded();
    }
    await t.step("Search the endpoints and pick a method", async () => {
      await section(t, "Endpoints").getByRole("textbox", { name: "Filter by path or handler" }).fill("lines");
      await t.until(async () => (await section(t, "Endpoints").getByRole("listitem").count()) === 2, { what: "two endpoints left" });
      await t.tap(section(t, "Endpoints").getByRole("tab", { name: /^DELETE/ }));
      await t.until(async () => (await section(t, "Endpoints").getByRole("listitem").count()) === 1, { what: "one endpoint left" });
      await section(t, "Endpoints").getByRole("textbox", { name: "Filter by path or handler" }).fill("");
      await t.tap(section(t, "Endpoints").getByRole("tab", { name: /^All/ }));
    });
    await t.step("Open an endpoint: handler source, guard and models", async () => {
      await t.tap(section(t, "Endpoints").getByRole("button", { name: /\/api\/v1\/staff\/invoices\/\{invoice_id\}\/send/ }));
      const panel = t.page.getByRole("complementary", { name: "Endpoint" });
      await t.see(panel.getByRole("group", { name: "POST /api/v1/staff/invoices/{invoice_id}/send" }));
      await t.see(panel.getByText("Emails the invoice to its customer and marks it sent.", { exact: true }));
      await t.see(panel.getByText("api/invoices/staff.py:35").first());
      await t.see(panel.getByText("CurrentStaff", { exact: true }));
      await t.see(panel.getByRole("region", { name: "Source: api/invoices/staff.py" }).getByText("send_invoice"));
      await t.see(panel.getByText("app/invoices/scheme/invoice.py:14"));
      await t.see(panel.getByText(/No connected repository calls it/));
    });
    await shots(t, "endpoint");
    await t.step("A model opens where it is defined", async () => {
      const panel = t.page.getByRole("complementary", { name: "Endpoint" });
      await t.tap(panel.getByRole("button", { name: /InvoiceResponse/ }));
      await t.see(panel.getByRole("region", { name: "Source: app/invoices/scheme/invoice.py" }).getByText("total_cents"));
    });
  },

  "A large backend's map folds and finds and caps": async (t) => {
    const many = Array.from({ length: 40 }, (_, i) => `@router.get("/reports/weekly-summary-${i + 1}")\ndef read_weekly_summary_${i + 1}_sales_orders() -> dict:\n    return {}\n`).join("\n\n");
    const base = bigRepoFiles();
    const files = {
      ...base,
      "app/sales_orders/router.py": `${base["app/sales_orders/router.py"]}\n\n${many}`,
      "threadline/config.json": { agent: "claude_code", docs_drafts: false },
    };
    for (let i = 1; i <= 14; i++) files[`tests/sales_orders/test_sales_orders_weekly_summary_${i}.py`] = "def test_ok():\n    assert True\n";
    const slugs = Object.keys(bigRepoFiles()).filter((p) => p.endsWith("/router.py")).slice(0, 30).map((p) => p.split("/")[1]);
    const reply = "Thirty.\n```tidy\n" + JSON.stringify(slugs.map((slug) => ({ op: "rename_domain", domain: slug.replaceAll("_", "-"), name: `${slug.split("_")[0]} desk`, reason: "The folder name is longer than what the team calls it" }))) + "\n```";
    t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply }]);
    let view;
    await t.step("Open a 43-domain backend in Korean, with 130 commits on one domain", async () => {
      const repo = t.fixture("bigco", { files });
      const note = join(repo, "app/sales_orders/notes.md");
      const commit = (text, subject) => {
        writeFileSync(note, text);
        git(repo, "add", "-A");
        git(repo, "commit", "-q", "-m", subject);
      };
      for (let i = 1; i <= 110; i++) {
        commit(`# Weekly summary ${i}\n`, `Tune weekly summary ${i}`);
        if (i <= 20) commit(`# Weekly summary ${i}, merged\n`, `Tune weekly summary ${i} (#${i})`);
      }
      await t.open(repo, { name: "map" });
      await t.lang("ko");
      await t.see(t.page.getByRole("heading", { name: /^도메인 4\d개$/ }), 60_000);
      view = await t.rpc("domains.get", { repo: t.repo });
    });
    await t.step("Few domains are left in the catch-all, and Threadline's own group names are Korean", async () => {
      const all = view.areas.reduce((n, a) => n + a.domains.length, 0);
      const other = view.areas.find((a) => a.name === "Other")?.domains.length ?? 0;
      if (other * 5 > all) throw new Error(`${other} of ${all} domains are in Other`);
      if (view.areas.length < 6) throw new Error(`only ${view.areas.length} areas`);
      await t.see(t.page.getByRole("region", { name: "결제와 판매", exact: true }));
      for (const english of ["Other", "Billing and sales", "Platform"]) if ((await t.page.getByRole("region", { name: english, exact: true }).count()) > 0) throw new Error(`the area "${english}" is not in Korean`);
      const head = await t.page.getByRole("region", { name: "결제와 판매", exact: true }).getByRole("button", { expanded: true }).first().innerText();
      const billing = view.areas.find((a) => a.name === "Billing and sales").domains.length;
      if (!head.includes(String(billing))) throw new Error(`the area head "${head}" has no count ${billing}`);
    });
    await t.step("Short areas share a row, areas come in one order, and every count is the number of cards under it", async () => {
      const read = () =>
        t.page.evaluate(() => {
          const areas = [...document.querySelectorAll("section[data-span]")].map((el) => {
            const r = el.getBoundingClientRect();
            const count = el.querySelector("[data-count-of]");
            const list = el.querySelector(`[data-count-list="${count?.getAttribute("data-count-of")}"]`);
            return { name: el.getAttribute("aria-label"), code: el.querySelector("[data-area-name]")?.getAttribute("data-area-name"), top: Math.round(r.top), right: Math.round(r.right), said: Number(count?.textContent), cards: list?.children.length ?? -1 };
          });
          return { areas, edge: Math.round(document.querySelector("section[data-span]").parentElement.getBoundingClientRect().right) };
        });
      const { areas, edge } = await read();
      const wrong = areas.filter((a) => a.said !== a.cards);
      if (wrong.length) throw new Error(`area counts differ from their cards: ${JSON.stringify(wrong)}`);
      if (!areas.some((a, i) => i > 0 && a.top === areas[i - 1].top)) throw new Error(`no two areas share a row: ${JSON.stringify(areas)}`);
      if (areas.some((a) => a.right > edge + 1)) throw new Error("an area runs past the page");
      const kinds = areas.map((a) => (a.name === "기타" ? 2 : a.code === "code" ? 1 : 0));
      if (kinds.some((k, i) => i > 0 && k < kinds[i - 1])) throw new Error(`areas alternate between Threadline's names and names from the code: ${areas.map((a) => a.name).join(", ")}`);
      await t.page.setViewportSize({ width: 1024, height: 800 });
      const narrow = await read();
      if (narrow.areas.some((a) => a.right > narrow.edge + 1)) throw new Error("an area runs past the page at 1024");
      const size = (process.env.E2E_VIEWPORT ?? "1440x900").split("x").map(Number);
      await t.page.setViewportSize({ width: size[0], height: size[1] });
    });
    await shots(t, "big-map");
    if (SHOTS) {
      await t.page.getByRole("region", { name: "메시지와 알림", exact: true }).scrollIntoViewIfNeeded();
      await shots(t, "big-map-short-areas");
      await t.page.getByRole("heading", { name: /^도메인 4\d개$/ }).scrollIntoViewIfNeeded();
    }
    await t.step("Fold every area, open one, unfold them all", async () => {
      await t.tap(t.page.getByRole("button", { name: "모두 접기" }));
      await t.until(async () => (await t.page.getByRole("button", { name: /열기$/ }).count()) === 0, { what: "every card to fold away" });
      await t.tap(t.page.getByRole("region", { name: "결제와 판매", exact: true }).getByRole("button", { expanded: false }));
      await t.see(t.page.getByRole("button", { name: "Sales orders 열기" }));
      await shots(t, "big-map-folded");
      await t.tap(t.page.getByRole("button", { name: "모두 접기" }));
      await t.tap(t.page.getByRole("button", { name: "모두 펼치기" }));
      await t.see(t.page.getByRole("button", { name: "Audit logs 열기" }));
    });
    await t.step("The area menu lists every area with its count", async () => {
      await t.tap(t.page.getByRole("button", { name: "영역: 모든 영역" }));
      const menu = t.page.getByRole("menu", { name: "영역" });
      if ((await menu.getByRole("menuitemradio").count()) !== view.areas.length + 1) throw new Error("the menu doesn't list every area");
      await shots(t, "big-map-area-menu");
      await t.tap(menu.getByRole("menuitemradio", { name: /^재고와 배송/ }));
      await t.see(t.page.getByRole("button", { name: "Inventory items 열기" }));
      if ((await t.page.getByRole("button", { name: "Sales orders 열기" }).count()) > 0) throw new Error("another area's domain still shows");
      await t.tap(t.page.getByRole("button", { name: "영역: 재고와 배송" }));
      await t.tap(t.page.getByRole("menuitemradio", { name: /^모든 영역/ }));
    });
    await t.step("A domain with 65 endpoints lists 25, then more on request", async () => {
      await t.page.getByRole("searchbox", { name: "도메인 찾기" }).fill("sales");
      await t.tap(t.page.getByRole("button", { name: "Sales orders 열기" }));
      const api = section(t, "API");
      await t.see(api.getByText("65개 중 25개"));
      if ((await api.getByRole("listitem").count()) !== 25) throw new Error("more than 25 endpoints are drawn at first");
      await shots(t, "big-domain");
      await t.tap(api.getByRole("button", { name: "40개 더 보기" }));
      await t.until(async () => (await api.getByRole("listitem").count()) === 65, { what: "all 65 endpoints" });
    });
    await t.step("Recent work says how many rows it holds: 111, a pull request and its commit being one row", async () => {
      const work = section(t, "최근 작업");
      const head = await work.locator("[data-count-of]").innerText();
      const total = await work.locator("[data-count-list]").getAttribute("data-count-total");
      if (head !== "111" || total !== "111") throw new Error(`the head says ${head} over ${total} rows`);
      await t.see(t.page.getByText(/커밋 111개/));
      if ((await work.getByRole("listitem").count()) !== 9) throw new Error("recent work isn't cut at eight rows");
      for (const more of ["40개 더 보기", "40개 더 보기", "23개 더 보기"]) await t.tap(work.getByRole("button", { name: more }));
      await t.until(async () => (await work.getByRole("listitem").count()) === 112, { what: "all 111 rows and the fold button" });
      await t.see(work.getByText("#20", { exact: true }));
      await t.see(section(t, "규칙").getByText(/어디에나 적용되는 규칙 \d+개는 규칙에서 볼 수 있어요/));
      await shots(t, "big-domain-work");
    });
    await t.step("Tests past the cut open on request", async () => {
      const tests = section(t, "테스트");
      await t.tap(tests.getByRole("button", { name: "7개 더 보기" }));
      await t.see(tests.getByText("tests/sales_orders/test_sales_orders_weekly_summary_14.py"));
      await shots(t, "big-domain-lower");
    });
    await t.step("Thirty clean-ups show eight at a time, and accepting them all is not the primary", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "경로" }).getByRole("button", { name: "지도", exact: true }));
      await t.tap(t.page.getByRole("button", { name: /^정리/ }));
      const dialog = t.page.getByRole("dialog", { name: "정리 제안" });
      await t.tap(dialog.getByRole("button", { name: "정리할 곳 찾기" }));
      await t.see(dialog.getByRole("button", { name: "20개 더 보기" }), 30_000);
      if ((await dialog.getByRole("button", { name: /^수락:/ }).count()) !== 8) throw new Error("more than eight proposals are drawn at first");
      const bulk = dialog.getByRole("button", { name: "30개 모두 수락" });
      await t.see(bulk);
      if (/primary/i.test((await bulk.getAttribute("class")) ?? "")) throw new Error("the bulk action is the dialog's primary button");
      await shots(t, "big-tidy");
    });
  },

  "The domain map follows commits": async (t) => {
    const repo = await openLedger(t);
    await t.step("A commit adds an endpoint and a table", async () => {
      const add = (path, text) => {
        mkdirSync(dirname(join(repo, path)), { recursive: true });
        writeFileSync(join(repo, path), text);
      };
      add("api/payments/payout.py", 'from fastapi import APIRouter\n\nfrom app.auth.dependencies import CurrentStaff\n\nrouter = APIRouter(prefix="/api/v1/staff/payouts", tags=["staff-payouts"])\n\n\n@router.post("")\nasync def start_payout(staff: CurrentStaff) -> dict[str, bool]:\n    return {"ok": True}\n');
      add("app/payments/entity/payout.py", 'from sqlalchemy.orm import Mapped, mapped_column\n\nfrom core.database import Base\n\n\nclass PayoutEntity(Base):\n    __tablename__ = "payouts"\n\n    id: Mapped[int] = mapped_column(primary_key=True)\n');
      const routers = readFileSync(join(repo, "api/router.py"), "utf8");
      add("api/router.py", `${routers.replace("from api.payments.staff", "from api.payments.payout import router as payout_router\nfrom api.payments.staff")}    app.include_router(payout_router)\n`);
      git(repo, "add", "-A");
      git(repo, "commit", "-q", "-m", "Add payouts");
      await t.rpc("map.follow", { repo: t.repo });
      await t.see(t.page.getByRole("region", { name: "The domain map took in 2 changes" }), 30_000);
    });
    await t.step("Review what it took in", async () => {
      const note = t.page.getByRole("region", { name: "The domain map took in 2 changes" });
      await t.see(note.getByText("Add payouts"));
      await t.tap(note.getByRole("button", { name: "Review" }));
      await t.see(note.getByText("POST /api/v1/staff/payouts"));
      await t.see(note.getByText("payouts", { exact: true }));
      const payments = await card(t, "Payments").innerText();
      if (!payments.includes("4 endpoints") || !payments.includes("2 new")) throw new Error(payments);
    });
    await shots(t, "domain-update");
    await t.step("The changelog has the entry, and closing the note clears the marks", async () => {
      const log = git(repo, "show", "HEAD:threadline/map-changelog.md");
      if (!log.includes("Domain map updated") || !log.includes("New endpoint: `POST /api/v1/staff/payouts` (Payments)")) throw new Error(log);
      await t.tap(t.page.getByRole("region", { name: "The domain map took in 2 changes" }).getByRole("button", { name: "Dismiss" }));
      await t.until(async () => !(await card(t, "Payments").innerText()).includes("2 new"), { what: "the new mark to go" });
    });
  },

  "Rename a domain and it stays after reading again": async (t) => {
    await openLedger(t);
    await t.step("Rename Customers and move it", async () => {
      await t.tap(card(t, "Customers"));
      await t.tap(t.page.getByRole("button", { name: "Rename", exact: true }));
      await t.page.getByRole("textbox", { name: "Domain name" }).fill("Clients");
      await t.page.getByRole("combobox", { name: "Move to area" }).selectOption("Other");
      await t.tap(t.page.getByRole("button", { name: "Save", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Clients", exact: true }));
    });
    await t.step("Read the code again: the name and area are kept", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("button", { name: "Map", exact: true }));
      await t.tap(t.page.getByRole("button", { name: "Read the code again" }));
      await t.see(t.page.getByRole("region", { name: "Other", exact: true }).getByRole("button", { name: "Open Clients" }), 20_000);
      const saved = JSON.parse(git(t.repo, "show", "HEAD:threadline/domains.json"));
      const clients = saved.areas.find((a) => a.name === "Other").domains.find((d) => d.id === "customers");
      if (!clients.locked || clients.name !== "Clients") throw new Error(JSON.stringify(clients));
    });
  },

  "Accept a tidy proposal for domains": async (t) => {
    const items = [
      { op: "move_domain", domain: "customers", area: "Accounts", reason: "Customers sign in like staff do" },
      { op: "merge_domains", from: "payment-methods", into: "payments", reason: "Cards on file are part of paying" },
      { op: "rename_domain", domain: "ghost", name: "Nothing", reason: "Not a domain here" },
    ];
    const reply = "Two.\n```tidy\n" + JSON.stringify(items) + "\n```";
    t.scenario([{ mode: "plan", match: "Tidy this project", text: reply, result: reply }]);
    await openLedger(t, { files: { "threadline/config.json": { agent: "claude_code", docs_drafts: false } } });
    const dialog = () => t.page.getByRole("dialog");
    await t.step("Tidy lists clean-ups of the domain map", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Tidy/ }));
      await t.tap(dialog().getByRole("button", { name: "Find clean-ups" }));
      await t.see(dialog().getByText("Merge domains"), 30_000);
      await t.see(dialog().getByText("Cards on file are part of paying"));
      if ((await dialog().getByText("Not a domain here").count()) > 0) throw new Error("a proposal for a domain that isn't there is listed");
    });
    await shots(t, "domain-tidy");
    await t.step("Accept all: the domains merge and move", async () => {
      await t.tap(dialog().getByRole("button", { name: "Accept all 2" }));
      await t.until(async () => {
        const v = await t.rpc("domains.get", { repo: t.repo });
        const all = v.areas.flatMap((a) => a.domains);
        const payments = all.find((d) => d.id === "payments");
        return !all.some((d) => d.id === "payment-methods") && payments?.endpoints === 5 && all.find((d) => d.id === "customers")?.area === "Accounts";
      }, { what: "payment methods to merge into payments and customers to move" });
    });
  },

  "UI repositories keep their screen map": async (t) => {
    await t.step("shop: screens, no domain switch", async () => {
      await t.open(t.fixture("shop"), { name: "map" });
      await t.see(t.page.getByRole("heading", { name: /^\d+ screens?$/ }), 20_000);
      const v = await t.until(async () => {
        const got = await t.rpc("domains.get", { repo: t.repo });
        return got.scanning ? null : got;
      }, { what: "the code to be read" });
      if (v.exists || v.kind !== "ui") throw new Error(JSON.stringify({ exists: v.exists, kind: v.kind }));
      if ((await t.page.getByRole("tablist", { name: "Which map" }).count()) > 0) throw new Error("a UI repository got the domain switch");
    });
    await t.step("pocket: the same", async () => {
      await t.open(t.fixture("pocket"), { name: "map" });
      await t.see(t.page.getByRole("heading", { name: /^\d+ screens?$/ }), 20_000);
      const v = await t.until(async () => {
        const got = await t.rpc("domains.get", { repo: t.repo });
        return got.scanning ? null : got;
      }, { what: "the code to be read" });
      if (v.exists) throw new Error("pocket has no backend");
      if ((await t.page.getByRole("tablist", { name: "Which map" }).count()) > 0) throw new Error("a UI repository got the domain switch");
    });
  },

  "A repository with screens and a backend gets both": async (t) => {
    await t.step("shop with an Express server: Screens and Domains", async () => {
      const files = {
        "package.json": { name: "shop", private: true, type: "module", scripts: { start: "node server.mjs" }, dependencies: { express: "4" } },
        "api/orders.js": "import { Router } from 'express';\nexport const orders = Router();\norders.get('/', listOrders);\norders.post('/', requireAuth, createOrder);\n",
        "api/index.js": "import express from 'express';\nimport { orders } from './orders.js';\nconst app = express();\napp.use('/api/orders', orders);\n",
      };
      await t.open(t.fixture("shop", { files }), { name: "map" });
      const tabs = t.page.getByRole("tablist", { name: "Which map" });
      await t.see(tabs, 30_000);
      await t.see(t.page.getByRole("heading", { name: /^\d+ screens?$/ }));
      await t.tap(tabs.getByRole("tab", { name: "Domains" }));
      await t.see(t.page.getByRole("heading", { name: "1 domain" }));
      await t.tap(card(t, "Orders"));
      await t.see(section(t, "Endpoints").getByText("/api/orders/").first());
    });
    await shots(t, "map-both");
  },

  "The big Korean map adds up and every hit opens": async (t) => {
    let view;
    await t.step("Open a 43-domain backend in Korean", async () => {
      await t.open(t.fixture("bigco", { files: { ...bigRepoFiles(), "threadline/config.json": { agent: "claude_code", docs_drafts: false } } }), { name: "map" });
      await t.lang("ko");
      await t.see(t.page.getByRole("heading", { name: `도메인 ${BIG.domains + 1}개`, exact: true }), 60_000);
      view = await t.rpc("domains.get", { repo: t.repo });
    });
    const all = view.areas.flatMap((a) => a.domains);
    for (const [width, height] of [[1440, 900], [1728, 1084]]) {
      await t.step(`${width}×${height}: the headline and every area count are their lists`, async () => {
        await t.page.setViewportSize({ width, height });
        await t.see(t.page.getByText(`API ${BIG.endpoints.toLocaleString("en-US")}개`, { exact: false }).first());
        const areas = await t.page.locator("ul[data-count-list^='area ']").evaluateAll((lists) => lists.map((l) => ({ name: l.dataset.countList.slice(5), says: Number(document.querySelector(`[data-count-of="${CSS.escape(l.dataset.countList)}"]`)?.textContent), cards: [...l.children].map((c) => c.querySelector("button")?.getAttribute("aria-label")) })));
        for (const a of areas) if (a.says !== a.cards.length) throw new Error(`${a.name} says ${a.says} over ${a.cards.length} cards`);
        const cards = areas.flatMap((a) => a.cards);
        const want = all.map((d) => `${d.name} 열기`);
        if (new Set(cards).size !== cards.length || cards.length !== want.length || want.some((w) => !cards.includes(w))) throw new Error(`${cards.length} cards for ${want.length} domains: ${want.filter((w) => !cards.includes(w))}`);
        for (const a of view.areas) {
          const shown = areas.find((x) => x.name === a.name);
          if (shown?.cards.length !== a.domains.length) throw new Error(`${a.name} shows ${shown?.cards.length} of ${a.domains.length}`);
        }
      });
      await t.step(`${width}×${height}: each filter shows as many cards as it says`, async () => {
        const tabs = t.page.getByRole("tablist").filter({ has: t.page.getByRole("tab", { name: /^문서 없음/ }) }).getByRole("tab");
        if ((await tabs.count()) !== 3) throw new Error(`${await tabs.count()} filters`);
        for (let i = 2; i >= 0; i--) {
          const says = Number(/(\d+)\s*$/.exec(await tabs.nth(i).innerText())?.[1]);
          await t.tap(tabs.nth(i));
          await t.until(async () => (await t.page.getByRole("button", { name: /열기$/ }).count()) === says, { what: `${says} cards under ${await tabs.nth(i).innerText()}` });
        }
      });
    }
    await t.step("One domain of each area opens with the figures of its card", async () => {
      for (const a of view.areas) {
        const d = a.domains[0];
        await t.tap(t.page.getByRole("button", { name: `${d.name} 열기`, exact: true }));
        await t.see(t.page.getByRole("heading", { name: d.name, exact: true }));
        await t.see(section(t, "API"));
        const page = await t.rpc("domains.domain", { repo: t.repo, id: d.id });
        if (page.endpoints.total !== d.endpoints || page.tables.length !== d.tables) throw new Error(`${d.name}: ${page.endpoints.total}/${page.tables.length} on its page and ${d.endpoints}/${d.tables} on its card`);
        const rows = await section(t, "API").getByRole("listitem").count();
        if (rows !== Math.min(25, d.endpoints)) throw new Error(`${d.name} draws ${rows} of ${d.endpoints} endpoints`);
        await t.tap(t.page.getByRole("navigation", { name: "경로" }).getByRole("button", { name: "지도", exact: true }));
        await t.see(t.page.getByRole("button", { name: `${d.name} 열기`, exact: true }));
      }
    });
    await t.step("⌘K finds a domain, an endpoint and a table, and each opens what it names", async () => {
      const palette = t.page.getByRole("dialog", { name: "명령 팔레트" });
      const pick = async (words, hit) => {
        await t.page.keyboard.press("ControlOrMeta+k");
        await palette.getByRole("combobox").fill(words);
        await t.tap(palette.getByRole("option", { name: hit }).first());
      };
      await pick("/refund-requests/{item_id}/approve", /^POST \/refund-requests\/\{item_id\}\/approve/);
      await t.see(t.page.getByRole("heading", { name: "Refund requests", exact: true }));
      await t.see(t.page.getByRole("group", { name: "POST /refund-requests/{item_id}/approve" }).getByText("approve_refund_requests").first());
      await pick("payroll_runs_history", /^payroll_runs_history/);
      await t.see(t.page.getByRole("heading", { name: "Payroll runs", exact: true }));
      await pick("Audit logs", /^Audit logs/);
      await t.see(t.page.getByRole("heading", { name: "Audit logs", exact: true }));
    });
  },
};
