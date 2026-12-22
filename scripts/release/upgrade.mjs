// What a previous release is made to write, how it is read back, and what "nothing was lost" means.
import { idle } from "./lib.mjs";

export const SPEC = "# Wishlist button\n\nShoppers save a product for later from its card.\n\n## Done when\n- A card shows Save for later\n- The saved count shows in the header\n";

/** Writes a representative record through the release's own socket API. Only methods v0.1.1 already had. */
export async function seed(client, { shop, pocket }) {
  const call = (m, p) => client.call(m, p);
  await call("repo.open", { path: shop });
  await call("repo.open", { path: pocket });

  const built = await call("feature.create", { repo: shop, description: "Add a wishlist button" });
  await call("spec.edit", { repo: shop, id: built.id, body: SPEC });
  await call("spec.approve", { repo: shop, id: built.id });
  await call("message.send", { repo: shop, id: built.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
  await idle(client, shop, built.id);

  const drafted = await call("feature.create", { repo: shop, description: "Show delivery estimates in the cart" });
  await call("spec.edit", { repo: shop, id: drafted.id, body: "# Delivery estimates\n\n## Done when\n- The cart shows a delivery date per item\n" });

  const waiting = await call("feature.create", { repo: shop, description: "Export orders as CSV" });
  const sparse = await call("feature.create", { repo: pocket, description: "Savings goal on Home" });

  await call("pins.set", { repo: shop, ids: [drafted.id, built.id] });
  await call("prompts.save", { repo: shop, text: "Run the checks and fix what fails.", name: "Fix checks" });
  await call("prompts.save", { repo: shop, text: "Summarize what changed for the changelog." });
  await call("env.set", { repo: shop, name: "SHOP_REGION", source: "plain", value: "eu-west" });
  await call("keys.set", { bindings: { "palette.open": "mod+shift+p" } });
  const machine = await call("machine.get");
  await call("machine.set", { prefs: { ...machine.prefs, parallel_agents: 2, sleep_after_min: 45 } });
  await call("projects.create", { name: "Storefront", repos: [shop, pocket] });
  await call("automation.save", { repo: shop, automation: { id: "", name: "Nightly tidy", prompt: "Tidy the cart code and keep the tests green", when: "schedule", schedule: "0 3 * * *" } });
  await call("term.save", { repo: shop, id: built.id, layout: { tabs: [] } });
  return { built: built.id, drafted: drafted.id, waiting: waiting.id, sparse: sparse.id };
}

/** Everything the record holds, read the way the app reads it. */
export async function snapshot(client, { shop, pocket }) {
  const call = (m, p) => client.call(m, p);
  const out = { recent: await call("repo.recent"), projects: await call("projects.list"), keys: await call("keys.get"), machine: (await call("machine.get")).prefs, repos: {} };
  for (const [name, repo] of Object.entries({ shop, pocket })) {
    const features = await call("features.list", { repo });
    const threads = {};
    for (const f of features) threads[f.id] = await call("feature.thread", { repo, id: f.id });
    out.repos[name] = {
      features,
      threads,
      pins: await call("pins.list", { repo }),
      prompts: await call("prompts.list", { repo }),
      env: (await call("env.get", { repo })).rows,
      automations: (await call("automations.list", { repo })).automations,
      map: (await call("map.get", { repo })).map,
      docs: (await call("docs.get", { repo })).docs.map((d) => ({ path: d.path, title: d.title })),
    };
  }
  return out;
}

/**
 * Values a newer build may state differently without anything being lost. Each is a path pattern with its reason;
 * `*` stands for one key or index.
 */
export const DERIVED = [["repos.*.automations.*.next_ms", "worked out from the schedule in the machine's time zone, not stored"]];

const matches = (pattern, path) => {
  const p = pattern.split(".");
  if (p.length > path.length) return false;
  return p.every((part, i) => part === "*" || part === String(path[i]));
};

/** Every value `before` held must still be in `after`: objects may gain keys and lists may gain entries, never lose or change them. */
export function lost(before, after, { ignore = DERIVED, map = (v) => v } = {}) {
  const problems = [];
  const walk = (a, b, path) => {
    if (ignore.some(([pattern]) => matches(pattern, path) && pattern.split(".").length === path.length)) return;
    const where = path.join(".") || "(root)";
    if (a === null || a === undefined) return;
    if (Array.isArray(a)) {
      if (!Array.isArray(b)) return void problems.push(`${where}: was a list of ${a.length}, now ${JSON.stringify(b)?.slice(0, 80)}`);
      if (b.length < a.length) problems.push(`${where}: had ${a.length} entries, now ${b.length}`);
      const keyed = a.every((x) => x && typeof x === "object" && ("id" in x || "seq" in x || "path" in x));
      a.forEach((x, i) => {
        const key = keyed ? ("seq" in x ? "seq" : "id" in x ? "id" : "path") : null;
        const other = key ? b.find((y) => y && map(y[key]) === map(x[key])) : b[i];
        if (other === undefined) problems.push(`${where}.${i}: ${key ? `${key} ${JSON.stringify(x[key])}` : "entry"} is gone`);
        else walk(x, other, [...path, i]);
      });
      return;
    }
    if (typeof a === "object") {
      if (!b || typeof b !== "object" || Array.isArray(b)) return void problems.push(`${where}: was an object, now ${JSON.stringify(b)?.slice(0, 80)}`);
      for (const k of Object.keys(a)) walk(a[k], b[k], [...path, k]);
      return;
    }
    if (map(a) !== map(b)) problems.push(`${where}: was ${JSON.stringify(a)?.slice(0, 120)}, now ${JSON.stringify(b)?.slice(0, 120)}`);
  };
  walk(before, after, []);
  return problems;
}
