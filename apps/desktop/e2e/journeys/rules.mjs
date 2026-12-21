import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fakeHome, homeOf, rulesRepo } from "../lib/rules.mjs";

export { env } from "../lib/rules.mjs";

const docsBlock = (changes) => "Drafted from the code.\n\n```docs\n" + JSON.stringify(changes) + "\n```";
const group = (t, name) => t.page.getByRole("region", { name, exact: true });
const row = (t, name, title) => group(t, name).getByRole("button", { name: title });

export default {
  "Rules by layer with consent": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t), { name: "features" });
    await t.step("Sidebar → Rules lists every layer", async () => {
      await t.tap(t.page.getByRole("complementary", { name: "Main" }).getByRole("button", { name: /^Rules/ }));
      await t.see(row(t, "Global", "Global bootstrap"));
      await t.see(row(t, "Team", "Parcel API guide"));
      await t.see(row(t, "Team", "Agent rules"));
      await t.see(row(t, "Personal", "My local setup"));
      await t.see(row(t, "Skills", "send-message"));
      await t.see(row(t, "Skills", /ship.*Global/));
      await t.see(row(t, "Subagents", "reviewer"));
      await t.see(row(t, "Commands", "ship"));
    });
    await t.step("Key rules and where they apply show per file", async () => {
      await t.see(row(t, "Team", "Parcel API guide").getByText(/Layers/));
      await t.see(row(t, "Skills", "send-message").getByText("Notification", { exact: true }));
      await t.see(row(t, "Personal", "My local setup").getByText("Everywhere"));
    });
    await t.step("The vault outside the repository waits for an answer", async () => {
      const card = t.page.getByRole("region", { name: "Read ~/vault?" });
      await t.see(card.getByText("~/vault/harness/_bootstrap.md"));
      await t.see(card.getByText(/never read/));
      const view = await t.rpc("rules.get", { repo: t.repo });
      if (view.files.some((f) => f.path.includes("vault"))) throw new Error("a vault file was read before consent");
      const outside = t.page.getByRole("region", { name: "Outside the repository" });
      await t.see(outside.getByText("~/vault/harness/_secrets"));
      await t.see(outside.getByText("Never read", { exact: true }));
    });
    await t.step("Allow reading", async () => {
      await t.tap(t.page.getByRole("button", { name: "Allow reading" }));
      await t.tap(group(t, "Global").getByRole("button", { name: "3 documents these point to" }));
      await t.see(row(t, "Global", /^Bootstrap/));
      await t.see(row(t, "Global", "Notification decisions"));
      const view = await t.rpc("rules.get", { repo: t.repo });
      const read = view.files.map((f) => f.path);
      if (read.some((p) => p.includes("_secrets"))) throw new Error(`a secrets file was read: ${read.join(", ")}`);
      if (!view.secrets.some((s) => s.text === "~/vault/harness/_secrets/connections.md")) throw new Error("the secrets file a vault doc links to isn't listed as never read");
      await t.see(t.page.getByRole("region", { name: "Outside the repository" }).getByRole("button", { name: "Stop reading" }));
    });
    await t.step("Open a rule and follow what it points to", async () => {
      await t.tap(row(t, "Team", "Parcel API guide"));
      await t.see(t.page.getByRole("heading", { name: "Parcel API guide" }));
      const about = t.page.getByRole("complementary", { name: "About this rule" });
      await t.see(about.getByText("Team", { exact: true }));
      await t.see(about.getByText("Claude Code"));
      await t.tap(about.getByRole("button", { name: "docs/conventions.md" }));
      await t.see(t.page.getByRole("heading", { name: "Conventions" }));
      await t.see(t.page.getByRole("complementary", { name: "About this rule" }).getByText("Linked document"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("heading", { name: "Conventions" }));
      await t.tap(t.page.getByRole("navigation", { name: "Breadcrumb" }).getByRole("button", { name: "Rules" }));
      await t.see(row(t, "Team", "Parcel API guide"));
    });
  },

  "Settle what the rule files disagree on": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t), { name: "rules" });
    await t.rpc("rules.consent", { repo: t.repo, folder: "~/vault", allow: true });
    await t.page.reload();
    const conflict = () => t.page.getByRole("region", { name: /CLAUDE\.md and AGENTS\.md tell agents opposite things/ });
    const broken = () => t.page.getByRole("region", { name: "AGENTS.md points to a file that isn't there" });
    const repeat = () => t.page.getByRole("region", { name: /repeat each other/ });
    await t.step("A conflict between global and team shows both lines", async () => {
      await t.see(conflict().getByText("Always write commit messages in Korean"));
      await t.see(conflict().getByText("Never write commit messages in Korean"));
      await t.see(t.page.getByLabel("3 to settle in rules"));
    });
    await t.step("A broken pointer is fixed where it is written", async () => {
      await t.see(broken().getByText("docs/style.md"));
      await t.tap(broken().getByRole("button", { name: "Point to docs/guides/style.md" }));
      await broken().waitFor({ state: "detached" });
      const text = readFileSync(join(t.repo, "AGENTS.md"), "utf8");
      if (!text.includes("[here](docs/guides/style.md)")) throw new Error(`the pointer wasn't rewritten: ${text}`);
    });
    await t.step("A repeat can be dismissed", async () => {
      await t.see(repeat().getByText(/pytest/).first());
      await t.tap(repeat().getByRole("button", { name: "Dismiss" }));
      await repeat().waitFor({ state: "detached" });
    });
    await t.step("Settle the conflict in a feature", async () => {
      await t.tap(conflict().getByRole("button", { name: "Settle in a feature" }));
      await t.see(/FEAT-1 will settle this/);
      const f = await t.rpc("feature.get", { repo: t.repo, id: "FEAT-1" });
      if (!f.spec.includes("Never write commit messages in Korean") || !f.spec.includes("Only change `AGENTS.md`")) throw new Error(`the feature doesn't quote the lines: ${f.spec}`);
    });
  },

  "Rules reach the map and docs": async (t) => {
    fakeHome(homeOf(t.work, t.name));
    await t.open(rulesRepo(t), { name: "map" });
    await t.step("A map area shows the rules that apply to it", async () => {
      const area = t.page.getByRole("region", { name: "Notification", exact: true });
      await t.tap(area.getByRole("button", { name: /Rules that apply here/ }));
      const here = area.getByRole("region", { name: "Rules that apply here" });
      await t.see(here.getByRole("button", { name: /send-message/ }));
      await t.see(here.getByText("Names files here").first());
      await t.see(here.getByRole("button", { name: /more apply everywhere/ }));
    });
    await t.step("A doc shows them beside it", async () => {
      await t.nav("Docs");
      await t.tap(t.page.getByRole("button", { name: "Sending messages", exact: true }));
      const here = t.page.getByRole("complementary", { name: "About this doc" }).getByRole("region", { name: "Rules that apply here" });
      await t.see(here.getByRole("button", { name: /send-message/ }));
    });
    await t.step("Agent instructions in Docs lead to Rules", async () => {
      const agents = t.page.getByRole("region", { name: "Agent instructions" });
      await t.see(agents.getByRole("button", { name: "Parcel API guide", exact: true }));
      await t.see(agents.getByRole("button", { name: "Send a message", exact: true }));
      if (await agents.getByRole("button", { name: "My local setup" }).count()) throw new Error("the personal file is in the shared docs index");
      await t.tap(agents.getByRole("button", { name: "Layers, links and where they apply" }));
      await t.see(row(t, "Team", "Parcel API guide"));
    });
    await t.step("From a rule's page, the one it applies to opens", async () => {
      await t.tap(row(t, "Skills", "send-message"));
      await t.see(t.page.getByRole("complementary", { name: "About this rule" }).getByText("app/notification/outbox.py", { exact: true }));
    });
  },

  "Draft a first AGENTS.md": async (t) => {
    const reply = docsBlock([{ path: "AGENTS.md", reason: "The repository had no instructions for agents", content: "# Pocket\n\nA budgeting app built with Expo.\n\n## Commands\n\n- `npm test` runs the tests.\n\n## Conventions\n\n- Screens live under `mobile/src/app`.\n" }]);
    t.scenario([{ mode: "plan", match: "write an AGENTS.md at the repository root", text: reply, result: reply }]);
    await t.open(t.fixture("pocket", { drop: ["mobile/AGENTS.md", "mobile/CLAUDE.md"] }), { name: "rules" });
    await t.step("A repository with no rules says so and offers a draft", async () => {
      await t.see(t.page.getByRole("heading", { name: "No rules for agents yet" }));
      await t.see(/drafts? an AGENTS\.md from the conventions/);
    });
    await t.step("Draft AGENTS.md", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft AGENTS.md" }));
      await t.see(t.page.getByRole("heading", { name: "The AGENTS.md draft is ready" }), 30_000);
      const call = t.calls("claude").find((c) => c.prompt?.includes("write an AGENTS.md"));
      if (!call) throw new Error("the agent wasn't asked for a draft");
    });
    await t.step("Review the draft on Docs", async () => {
      await t.tap(t.page.getByRole("button", { name: "Review the draft" }));
      await t.see(t.page.getByText("A budgeting app built with Expo."), 20_000);
      await t.see(t.page.getByRole("button", { name: /Accept/ }).first());
    });
  },

  "Rules on a sparse repository": async (t) => {
    await t.open(t.fixture("pocket"), { name: "rules" });
    await t.step("Nested instruction files apply to their folder", async () => {
      await t.see(group(t, "Team").getByText("mobile/AGENTS.md"));
      await t.see(group(t, "Team").getByText("mobile/CLAUDE.md"));
      await t.see(group(t, "Team").getByText("mobile/", { exact: true }).first());
    });
    await t.step("Context for agents is off until asked", async () => {
      const sw = t.page.getByRole("switch", { name: "Give agents this context when a session starts" });
      if ((await sw.getAttribute("aria-checked")) !== "false") throw new Error("the session-start pointer is on by default");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(group(t, "Team").getByText("mobile/AGENTS.md"));
    });
  },
};
