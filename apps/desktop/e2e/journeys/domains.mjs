import { mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { git } from "../lib/repo.mjs";

const SHOTS = process.env.DOMAIN_SHOTS;

/** Keeps a picture of the screen in both themes when DOMAIN_SHOTS names a folder. */
async function shots(t, name) {
  if (!SHOTS) return;
  mkdirSync(SHOTS, { recursive: true });
  for (const theme of ["light", "dark"]) {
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
      for (const part of ["9 endpoints", "2 tables", "2 docs", "of 11 mentioned"]) if (!text.includes(part)) throw new Error(`no "${part}" on the Invoices card: ${text}`);
      await t.see(t.page.getByRole("region", { name: "Payment", exact: true }).getByRole("button", { name: "Open Payment methods" }));
      const customers = await card(t, "Customers").innerText();
      if (!customers.includes("No docs")) throw new Error(`Customers should have no docs: ${customers}`);
    });
    await shots(t, "domain-map");
    await t.step("Filter: no docs", async () => {
      await t.tap(t.page.getByRole("radio", { name: /^No docs/ }));
      await t.see(card(t, "Customers"));
      if ((await card(t, "Invoices").count()) > 0) throw new Error("Invoices has docs and still shows under No docs");
    });
    await t.step("Filter: by area", async () => {
      await t.tap(t.page.getByRole("radio", { name: /^All/ }));
      await t.page.getByRole("combobox", { name: "Area" }).selectOption("Payment");
      await t.see(card(t, "Payments"));
      if ((await card(t, "Invoices").count()) > 0) throw new Error("another area's domain still shows");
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
      await t.tap(section(t, "Endpoints").getByRole("radio", { name: /^DELETE/ }));
      await t.until(async () => (await section(t, "Endpoints").getByRole("listitem").count()) === 1, { what: "one endpoint left" });
      await section(t, "Endpoints").getByRole("textbox", { name: "Filter by path or handler" }).fill("");
      await t.tap(section(t, "Endpoints").getByRole("radio", { name: "All", exact: true }));
    });
    await t.step("Open an endpoint: handler source, guard and models", async () => {
      await t.tap(section(t, "Endpoints").getByRole("button", { name: /\/api\/v1\/staff\/invoices\/\{invoice_id\}\/send/ }));
      const panel = t.page.getByRole("complementary", { name: "POST /api/v1/staff/invoices/{invoice_id}/send" });
      await t.see(panel.getByText("Emails the invoice to its customer and marks it sent.", { exact: true }));
      await t.see(panel.getByText("api/invoices/staff.py:35").first());
      await t.see(panel.getByText("CurrentStaff", { exact: true }));
      await t.see(panel.getByRole("region", { name: "Source: api/invoices/staff.py" }).getByText("send_invoice"));
      await t.see(panel.getByText("app/invoices/scheme/invoice.py:14"));
      await t.see(panel.getByText(/Nothing outside this repository is known to call it/));
    });
    await shots(t, "endpoint");
    await t.step("A model opens where it is defined", async () => {
      const panel = t.page.getByRole("complementary", { name: "POST /api/v1/staff/invoices/{invoice_id}/send" });
      await t.tap(panel.getByRole("button", { name: /InvoiceResponse/ }));
      await t.see(panel.getByRole("region", { name: "Source: app/invoices/scheme/invoice.py" }).getByText("total_cents"));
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
      await t.page.getByRole("combobox", { name: "Move to area" }).selectOption("Payment");
      await t.tap(t.page.getByRole("button", { name: "Save", exact: true }));
      await t.see(t.page.getByRole("heading", { name: "Clients", exact: true }));
    });
    await t.step("Read the code again: the name and area are kept", async () => {
      await t.tap(t.page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("button", { name: "Map", exact: true }));
      await t.tap(t.page.getByRole("button", { name: "Read the code again" }));
      await t.see(t.page.getByRole("region", { name: "Payment", exact: true }).getByRole("button", { name: "Open Clients" }), 20_000);
      const saved = JSON.parse(git(t.repo, "show", "HEAD:threadline/domains.json"));
      const clients = saved.areas.find((a) => a.name === "Payment").domains.find((d) => d.id === "customers");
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
      await t.tap(dialog().getByRole("button", { name: "Accept all" }));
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
};
