import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { mcp, tl } from "../lib/cli.mjs";
import { git } from "../lib/repo.mjs";

const SHOTS = process.env.LINK_SHOTS;

/** Keeps a picture of the screen in both themes when LINK_SHOTS names a folder. */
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

const links = (t, repo) => t.rpc("api_links.get", { repo });

/** The ledger API and its web app, connected as one project and both read. */
async function connected(t, view = { name: "map" }, first = "ledger") {
  const [api, web] = [t.fixture("ledger"), t.fixture("ledger-web")];
  const infos = await t.openAll(first === "ledger" ? [api, web] : [web, api], view);
  const [a, w] = first === "ledger" ? infos : [infos[1], infos[0]];
  await t.rpc("projects.create", { name: "Ledger", repos: [a.path, w.path] });
  await t.until(async () => {
    const v = await links(t, a.path);
    return !v.own.scanning && v.repos.length === 1 && !v.repos[0].scanning && v.repos[0].matched === 11;
  }, { timeout: 40_000, what: "both repositories to be read" });
  return { api: a.path, web: w.path, name: w.name, apiName: a.name };
}

const STAFF = "api/invoices/staff.py";

/** The invoices router without `send`, with `void` moved to its own path and `create` returning something else. */
function changed(repo) {
  const text = readFileSync(join(repo, STAFF), "utf8");
  const send = text.indexOf('@router.post("/{invoice_id}/send"');
  const after = text.indexOf("@router.delete", send);
  return (text.slice(0, send) + text.slice(after)).replace('@router.delete("/{invoice_id}", status_code=204)', '@router.post("/{invoice_id}/void", status_code=204)').replace('@router.post("", response_model=InvoiceResponse, status_code=201)', '@router.post("", response_model=InvoiceListResponse, status_code=201)');
}

export default {
  "Connect a client app to its backend": async (t) => {
    let web;
    await t.step("Open the API and its web app, then Repository setup on the API", async () => {
      const infos = await t.openAll([t.fixture("ledger"), t.fixture("ledger-web")], { name: "features" });
      web = infos[1];
      await t.nav("Repository setup");
      await t.see(t.page.getByRole("group", { name: "Connected repositories" }).getByText("No repository is connected to this one."), 20_000);
    });
    await t.step("The web app is suggested, with why", async () => {
      const card = t.page.getByRole("group", { name: `Seems to belong with this one: ${web.name}` });
      await t.see(card, 40_000);
      await t.see(card.getByText(`11 of ${web.name}’s 12 API calls reach this repository’s endpoints`));
    });
    await shots(t, "setup-suggestion");
    await t.step("Connect it", async () => {
      await t.tap(t.page.getByRole("button", { name: `Connect ${web.name}` }));
      const group = t.page.getByRole("group", { name: "Connected repositories" });
      await t.see(group.getByText("Part of ledger", { exact: false }), 20_000);
      await t.see(group.getByText("Client app · 12 API calls · 11 matched · 1 with no endpoint"), 30_000);
      const projects = await t.rpc("projects.list");
      if (projects.length !== 1 || projects[0].repos.length !== 2) throw new Error(JSON.stringify(projects));
    });
    await shots(t, "setup-connected");
    await t.step("Disconnect takes it out again", async () => {
      await t.tap(t.page.getByRole("button", { name: `Disconnect ${web.name}` }));
      await t.see(t.page.getByRole("group", { name: "Connected repositories" }).getByText("No repository is connected to this one."), 20_000);
    });
  },

  "An endpoint lists the screens that call it": async (t) => {
    let c;
    await t.step("Connected API → Map → Invoices → POST …/send", async () => {
      c = await connected(t);
      await t.tap(t.page.getByRole("button", { name: "Open Invoices", exact: true }));
      await t.tap(t.page.getByRole("region", { name: "Endpoints", exact: true }).getByRole("button", { name: /\/api\/v1\/staff\/invoices\/\{invoice_id\}\/send/ }));
    });
    await t.step("Called by: the Invoice screen of the web app, with file and line", async () => {
      const called = t.page.getByRole("complementary", { name: "POST /api/v1/staff/invoices/{invoice_id}/send" }).getByRole("region", { name: "Called by" });
      await t.see(called.getByText("Invoice", { exact: true }), 20_000);
      await t.see(called.getByText("Screen", { exact: true }));
      await t.see(called.getByText(`${c.name} · src/api/invoices.ts:21`));
      await called.scrollIntoViewIfNeeded();
    });
    await shots(t, "endpoint-called-by");
    await t.step("A call no screen reaches is listed as a module", async () => {
      await t.tap(t.page.getByRole("region", { name: "Endpoints", exact: true }).getByRole("button", { name: /^POST \/api\/v1\/staff\/invoices(?!\/)/ }).first());
      const called = t.page.getByRole("complementary", { name: "POST /api/v1/staff/invoices" }).getByRole("region", { name: "Called by" });
      await t.see(called.getByText("invoices", { exact: true }), 20_000);
      await t.see(called.getByText("Module", { exact: true }));
    });
    await t.step("An agent reads the same from the command line", async () => {
      const r = await tl(t, "", ["endpoint", "POST", "/api/v1/staff/invoices/{invoice_id}/send"]);
      if (!r.out.includes(`Called by: ${c.name} · screen Invoice  src/api/invoices.ts:21`)) throw new Error(r.out);
    });
  },

  "A screen lists the endpoints it uses": async (t) => {
    let c;
    await t.step("Connected web app → Map → Invoice", async () => {
      c = await connected(t, { name: "map" }, "ledger-web");
      await t.tap(t.page.getByRole("button", { name: /^Invoice\b(?!s)/ }).first());
    });
    await t.step("Uses: each call on its endpoint and domain, and one no handler answers", async () => {
      const uses = t.page.getByRole("region", { name: "Uses", exact: true });
      await t.see(uses, 20_000);
      await t.see(uses.getByText("/api/v1/staff/invoices/{invoice_id}/send"));
      await t.see(uses.getByText("Invoices", { exact: true }).first());
      await t.see(uses.getByText("/staff/invoices/{id}/archive"));
      await t.see(uses.getByText(`No handler in ${c.apiName} answers this`));
      const rows = await uses.getByRole("listitem").count();
      if (rows !== 4) throw new Error(`${rows} requests on the Invoice screen`);
      await uses.scrollIntoViewIfNeeded();
    });
    await shots(t, "screen-uses");
    await t.step("Unconnected, the calls stay and a card offers to connect the backend", async () => {
      const projects = await t.rpc("projects.list");
      await t.rpc("projects.delete", { project: projects[0].id });
      await t.page.reload();
      await t.tap(t.page.getByRole("button", { name: /^Invoice\b(?!s)/ }).first());
      const uses = t.page.getByRole("region", { name: "Uses", exact: true });
      await t.see(uses.getByText("/staff/invoices/{id}/send"), 20_000);
      await t.see(uses.getByText("Connect the backend these calls go to", { exact: false }));
      await uses.scrollIntoViewIfNeeded();
    });
    await shots(t, "screen-uses-unconnected");
    await t.step("The card opens Repository setup", async () => {
      await t.tap(t.page.getByRole("region", { name: "Uses", exact: true }).getByRole("button", { name: "Open Repository setup" }));
      await t.see(t.page.getByRole("group", { name: "Connected repositories" }), 20_000);
    });
  },

  "A change shows the screens it reaches": async (t) => {
    let c;
    await t.step("An agent removes, moves and changes endpoints of the connected API", async () => {
      c = await connected(t, { name: "features" });
      t.scenario([{ mode: "edit", edits: { [STAFF]: changed(c.api) }, text: "Reworked the invoice routes." }]);
      const f = await t.feature("Rework the invoice routes\nSending moves to the outbox.");
      await t.goFeature(f.id);
      await t.see("Reworked the invoice routes.", 30_000);
      await t.tap(t.page.getByRole("tab", { name: /Ship/ }));
    });
    await t.step("Ship lists each touched endpoint with the screens that call it", async () => {
      const card = t.page.getByRole("region", { name: "Reaches other repositories" });
      await t.see(card, 40_000);
      await t.see(card.getByText(`3 endpoints · 1 screen in ${c.name}`));
      await t.see(card.getByText("Removed", { exact: true }));
      await t.see(card.getByText("now POST /api/v1/staff/invoices/{invoice_id}/void"));
      await t.see(card.getByText("response InvoiceResponse → InvoiceListResponse"));
      await t.see(card.getByText(`${c.name} · src/api/invoices.ts:21`));
      await t.see(card.getByText("Calls that reach no endpoint"));
      await t.see(card.getByText("/staff/invoices/{id}/archive"));
      await card.scrollIntoViewIfNeeded();
    });
    await shots(t, "feature-impact");
    await t.step("threadline impact says the same and exits 1", async () => {
      writeFileSync(join(c.api, STAFF), changed(c.api));
      const r = await tl(t, "", ["impact"], { fails: true });
      if (r.code !== 1) throw new Error(`exit ${r.code}: ${r.out}`);
      for (const part of ["removed POST /api/v1/staff/invoices/{invoice_id}/send", `${c.name} · screen Invoice  src/api/invoices.ts:21`, "moved DELETE /api/v1/staff/invoices/{invoice_id} → POST /api/v1/staff/invoices/{invoice_id}/void", `Checked ${c.name}: 1 screen affected.`]) if (!r.out.includes(part)) throw new Error(`no "${part}" in:\n${r.out}`);
    });
    await t.step("A commit is looked at by its ref, and agents ask over MCP", async () => {
      git(c.api, "commit", "-qam", "Rework the invoice routes");
      const r = await tl(t, "", ["impact", "HEAD", "--json"], { fails: true });
      const v = JSON.parse(r.out).result;
      if (v?.changes.length !== 3 || v.screens !== 1) throw new Error(r.out);
      const client = await mcp(t);
      try {
        const reply = await client.tool("endpoint_impact", { repo: c.api, ref: "HEAD" });
        const text = reply.content?.[0]?.text ?? "";
        if (!text.includes("removed POST /api/v1/staff/invoices/{invoice_id}/send")) throw new Error(text);
      } finally {
        client.close();
      }
    });
  },

  "A sparse app with no API calls connects quietly": async (t) => {
    let pocket;
    await t.step("Connect the ledger API to an Expo app that calls nothing", async () => {
      const infos = await t.openAll([t.fixture("pocket"), t.fixture("ledger")], { name: "features" });
      pocket = infos[0];
      await t.nav("Repository setup");
      const group = t.page.getByRole("group", { name: "Connected repositories" });
      await t.see(group.getByText("No repository is connected to this one."), 20_000);
      await group.getByRole("combobox", { name: "Connect another repository" }).selectOption({ label: infos[1].name });
      await t.tap(group.getByRole("button", { name: "Connect", exact: true }));
      await t.see(group.getByText(/^Backend · 24 endpoints$/), 40_000);
    });
    await shots(t, "pocket-connected");
    await t.step("Its screens show no Uses section and a change reaches nothing", async () => {
      const uses = await t.rpc("api_links.screen", { repo: pocket.path, screen: "onboarding" });
      if (uses.uses.length !== 0 || uses.backends !== 1) throw new Error(JSON.stringify(uses));
      const impact = await t.rpc("api_links.impact", { repo: pocket.path });
      if (impact.applies || impact.changes.length !== 0 || impact.broken.length !== 0) throw new Error(JSON.stringify(impact));
      const r = await tl(t, "", ["impact"]);
      if (!r.out.includes("reaches no other repository")) throw new Error(r.out);
    });
  },
};
