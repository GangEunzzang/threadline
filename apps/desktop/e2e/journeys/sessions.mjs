import { existsSync, mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

/** A Claude Code session started in a terminal in the repository, the way Claude Code keeps it on disk. */
function seedClaudeSession(t, repo) {
  const cwd = realpathSync(repo);
  const dir = join(t.work, "home", ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (s) => new Date(Date.now() - 3_600_000 + s * 1000).toISOString();
  const lines = [
    { type: "user", cwd, entrypoint: "cli", gitBranch: "main", sessionId: "outside-1", timestamp: at(0), message: { role: "user", content: "Why does the cart total ignore quantity?" } },
    { type: "assistant", cwd, sessionId: "outside-1", timestamp: at(5), message: { model: "claude-fake", content: [{ type: "text", text: "It multiplies price by qty in src/cart.js; the total is right." }] } },
    { type: "ai-title", aiTitle: "Cart total and quantity", sessionId: "outside-1" },
  ];
  writeFileSync(join(dir, "outside-1.jsonl"), lines.map((l) => JSON.stringify(l)).join("\n") + "\n");
}

async function twoTurns(t) {
  const f = await t.feature(SPEC, { build: false });
  t.scenario([
    { mode: "edit", match: "first", edits: { "src/header.js": "export const header = 1;\n" }, text: "First pass done." },
    { mode: "edit", match: "second", edits: { "src/footer.js": "export const footer = 1;\n" }, text: "Second pass done." },
  ]);
  for (const text of ["Do the first pass", "Do the second pass"]) {
    await t.rpc("message.send", { repo: t.repo, id: f.id, text, agent: null, allow_commands: null, attachments: [] });
    await t.idle(f.id);
  }
  await t.goFeature(f.id);
  await t.see("Second pass done.");
  return f;
}

export default {
  "Find a session started outside": async (t) => {
    const repo = t.fixture();
    await t.step("Open Sessions", async () => {
      await t.open(repo);
      seedClaudeSession(t, t.repo);
      await t.nav("Sessions");
      await t.see("Session history");
      await t.see("Cart total and quantity");
    });
    await t.step("Search every message", async () => {
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("quantity");
      await t.see(t.page.getByRole("button", { name: "Cart total and quantity" }));
    });
    await t.step("Read it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Cart total and quantity" }));
      await t.see("It multiplies price by qty in src/cart.js; the total is right.");
    });
    await t.step("Continue in a new feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "Continue in a new feature" }));
      const list = await t.until(async () => {
        const l = await t.rpc("features.list", { repo: t.repo });
        return l.length === 1 ? l : null;
      }, { what: "a feature made from the session" });
      await t.see(t.page.getByText(list[0].id).first());
    });
    await t.step("Dark mode", async () => {
      await t.nav("Sessions");
      await t.theme("dark");
      await t.see("Cart total and quantity");
    });
  },
  "Rewind chat and files then undo": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with two agent turns", async () => {
      f = await twoTurns(t);
    });
    await t.step("Rewind to before the second message", async () => {
      const msg = t.page.getByText("Do the second pass", { exact: true }).first();
      await msg.hover();
      await t.tap(t.page.getByRole("button", { name: "Rewind to before this message" }).last());
      await t.tap(t.page.getByRole("menuitem", { name: /Chat and files/ }));
      await t.see("Rewind chat and files?");
      await t.see("src/footer.js");
    });
    await t.step("Confirm", async () => {
      await t.tap(t.page.getByRole("button", { name: "Rewind", exact: true }));
      await t.see(t.page.getByText(/Rewound chat and files to before/));
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (existsSync(join(after.last_run.worktree, "src/footer.js"))) throw new Error("src/footer.js is still in the feature folder");
      if (!existsSync(join(after.last_run.worktree, "src/header.js"))) throw new Error("src/header.js from the first turn is gone");
      await t.see(t.composer());
      await t.until(async () => (await t.composer().inputValue()) === "Do the second pass", { timeout: 5_000, what: "the message to come back to the box" });
    });
    await t.step("Undo the rewind", async () => {
      await t.tap(t.page.getByRole("button", { name: "Undo", exact: true }).first());
      await t.see("Second pass done.");
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!existsSync(join(after.last_run.worktree, "src/footer.js"))) throw new Error("src/footer.js didn't come back");
    });
  },
  "Fork from a reply": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with two agent turns", async () => {
      f = await twoTurns(t);
    });
    await t.step("Fork from the first reply", async () => {
      await t.tap(t.page.getByRole("button", { name: "Fork from here" }).first());
      const fork = await t.until(async () => (await t.rpc("features.list", { repo: t.repo })).find((x) => x.id !== f.id), { what: "a forked feature" });
      await t.see(t.page.getByText(`${fork.id} · `).first());
    });
    await t.step("The fork goes on with the first turn's files only", async () => {
      const list = await t.rpc("features.list", { repo: t.repo });
      const fork = list.find((x) => x.id !== f.id);
      t.scenario([{ mode: "edit", match: "fork", edits: { "src/badge.js": "export const badge = 1;\n" }, text: "Fork pass done." }]);
      await t.say("Go on in the fork");
      await t.see("Fork pass done.", 20_000);
      const view = await t.idle(fork.id);
      const dir = view.last_run.worktree;
      if (!existsSync(join(dir, "src/header.js"))) throw new Error("the first turn's src/header.js is missing in the fork");
      if (existsSync(join(dir, "src/footer.js"))) throw new Error("the second turn's src/footer.js leaked into the fork");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "여기서 분기" }).or(t.page.getByText("기능")).first());
    });
  },
};
