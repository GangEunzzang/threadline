import { execFile, execFileSync } from "node:child_process";
import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { BIN, mcp } from "../lib/cli.mjs";

const run = (cwd, ...args) => execFileSync("git", args, { cwd });

const DEPLOY = {
  build: "echo built",
  environments: [
    { name: "staging", kind: "staging", deploy: "echo deployed to staging", url: "http://localhost:4801" },
    { name: "production", kind: "production", deploy: "echo deployed to production", url: "http://localhost:4802" },
  ],
};

async function withEnvironments(t) {
  const report = await t.rpc("repo.setup", { repo: t.repo });
  await t.rpc("config.save", { repo: t.repo, config: { ...report.config, deploy: DEPLOY } });
}

async function release(t, n, note) {
  await t.tap(t.page.getByRole("button", { name: "New release" }).first());
  const box = t.page.getByLabel("Release note", { exact: true }).last();
  await box.waitFor();
  await box.fill(note);
  await t.tap(t.page.getByRole("button", { name: "Start release" }));
  await t.until(async () => (await t.rpc("releases.get", { repo: t.repo })).releases.find((r) => r.id === n)?.state === "waiting_for_user", { timeout: 30_000, what: `release ${n} to wait for approval` });
  await t.see(t.page.getByText("Waiting for approval").first());
}

async function promote(t, n) {
  await t.tap(t.page.getByRole("button", { name: "Promote to production" }).first());
  await t.tap(t.page.getByRole("dialog").getByRole("button", { name: "Deploy to production" }));
  await t.until(async () => (await t.rpc("releases.get", { repo: t.repo })).releases.find((r) => r.id === n)?.state === "done", { timeout: 30_000, what: `release ${n} to finish` });
}

export default {
  "Set up environments": async (t) => {
    await t.open(t.fixture(), { name: "releases" });
    await t.step("No environments yet", async () => {
      await t.see(t.page.getByRole("heading", { name: "Releases", level: 1 }));
      await t.see(t.page.getByRole("heading", { name: "No environments yet" }));
    });
    await t.step("Go to Repository setup", async () => {
      await t.tap(t.page.getByRole("button", { name: "Set up environments" }));
      await t.see(t.page.getByRole("button", { name: "Add environment" }));
    });
    await t.step("Add staging and production", async () => {
      await t.tap(t.page.getByRole("button", { name: "Add environment" }));
      let env = t.page.getByRole("group", { name: "Environment 1" });
      await env.getByLabel("Name").fill("staging");
      await env.getByLabel("Deploy command").fill("echo deployed to staging");
      await t.tap(t.page.getByRole("button", { name: "Add environment" }));
      env = t.page.getByRole("group", { name: "Environment 2" });
      await env.getByLabel("Name").fill("production");
      await env.getByLabel("Kind").selectOption("production");
      await env.getByLabel("Deploy command").fill("echo deployed to production");
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.until(async () => (await t.rpc("repo.setup", { repo: t.repo })).config.deploy?.environments.length === 2, { what: "the environments to be saved" });
    });
    await t.step("Both are listed on Releases", async () => {
      await t.nav("Releases");
      await t.see(t.page.getByText("Nothing deployed yet").first());
      await t.see(t.page.getByText("production").first());
    });
  },

  "Release then promote and roll back": async (t) => {
    await t.open(t.fixture());
    await t.step("Environments are set", async () => {
      await withEnvironments(t);
      await t.nav("Releases");
      await t.see(t.page.getByRole("button", { name: "New release" }).first());
    });
    await t.step("Start release 1", async () => {
      await release(t, 1, "First release");
    });
    await t.step("Promote it to production", async () => {
      await promote(t, 1);
      await t.see(t.page.locator("main").getByText("Done").first());
    });
    await t.step("Ship release 2 with a new commit", async () => {
      writeFileSync(join(t.repo, "CHANGES.md"), "- Cart count in the header\n");
      run(t.repo, "add", "-A");
      run(t.repo, "commit", "-q", "-m", "Note the change");
      await release(t, 2, "Second release");
      await promote(t, 2);
    });
    await t.step("Roll back to release 1", async () => {
      await t.see(t.page.getByText("Release 2").first());
      const header = t.page.getByRole("button", { name: /^Release 1\b/ }).first();
      if ((await header.getAttribute("aria-expanded")) !== "true") await t.tap(header);
      await t.tap(t.page.getByRole("button", { name: "Roll back to this" }).first());
      await t.tap(t.page.getByRole("dialog").getByRole("button", { name: /Roll back production/ }));
      await t.until(async () => {
        const v = await t.rpc("releases.get", { repo: t.repo });
        return v.environments.find((e) => e.environment.name === "production")?.live === 3 && v.releases.find((r) => r.id === 3)?.rollback_to === 1;
      }, { timeout: 30_000, what: "the rollback to go live" });
      await t.see(t.page.getByText("Roll back to release 1").first());
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Roll back to release 1").first());
    });
  },

  "Release notes from shipped work": async (t) => {
    const notes = () => t.page.getByRole("region", { name: "Release notes" });
    const changelog = () => readFileSync(join(t.repo, "CHANGELOG.md"), "utf8");
    const cli = (args) =>
      new Promise((resolve) => {
        execFile(BIN, [...args, "--repo", t.repo], { cwd: t.repo, env: { ...process.env, THREADLINE_SOCKET: t.client.sock }, timeout: 120_000 }, (err, stdout, stderr) => resolve({ out: stdout + stderr, code: err?.code ?? 0 }));
      });
    await t.step("A tag, then a shipped feature and a fix", async () => {
      await t.open(t.fixture());
      run(t.repo, "tag", "v1.0.0");
      t.scenario([{ mode: "edit", once: true, edits: { "src/wrap.js": "export const wrap = (order) => ({ ...order, wrapped: true });\n" }, text: "Added gift wrapping." }]);
      const f = await t.feature("Add gift wrapping at checkout\nPeople can ask for a wrapped order.");
      await t.rpc("ship.run", { repo: t.repo, id: f.id, method: "merge" });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).shipped, { what: "the merge" });
      writeFileSync(join(t.repo, "src/cart.js"), readFileSync(join(t.repo, "src/cart.js"), "utf8") + "\n// rounds to cents\n");
      run(t.repo, "commit", "-qam", "fix: the cart total rounds to cents");
      writeFileSync(join(t.repo, "package.json"), readFileSync(join(t.repo, "package.json"), "utf8"));
      run(t.repo, "commit", "-q", "--allow-empty", "-m", "chore: bump the lockfile");
    });
    await t.step("Releases → Draft notes", async () => {
      await t.nav("Releases");
      await t.tap(notes().getByRole("button", { name: "Draft notes" }));
      await t.see(notes().getByText("Since v1.0.0"), 20_000);
      await t.see(notes().getByText("Add gift wrapping at checkout").first());
      await t.see(notes().getByText("The cart total rounds to cents").first());
      await t.see(notes().getByText("Keep a Changelog"));
      if (await notes().getByText(/bump the lockfile/i).count()) throw new Error("housekeeping is in the notes");
      const d = await t.rpc("release.notes", { repo: t.repo });
      const wrap = d.items.filter((i) => /gift wrapping/i.test(i.text));
      if (wrap.length !== 1 || wrap[0].kind !== "added" || !/^FEAT-/.test(wrap[0].from)) throw new Error(`the shipped feature is listed ${wrap.length} times: ${JSON.stringify(d.items)}`);
      if (!d.items.some((i) => i.kind === "fixed" && i.text === "The cart total rounds to cents")) throw new Error("the fix is missing");
      if (existsSync(join(t.repo, "CHANGELOG.md"))) throw new Error("the changelog was written before review");
    });
    await t.step("Edit, then write the changelog", async () => {
      const box = notes().getByLabel("Notes to add");
      await box.fill((await box.inputValue()).replace("Add gift wrapping at checkout", "Gift wrapping at checkout"));
      await t.tap(notes().getByRole("button", { name: "Create CHANGELOG.md" }));
      await t.see(notes().getByText("Added under Unreleased in CHANGELOG.md. Review and commit it."));
      const text = changelog();
      if (!text.startsWith("# Changelog\n") || !/## \[Unreleased\]\n\n### Added\n\n- Gift wrapping at checkout\n[\s\S]*### Fixed\n\n- The cart total rounds to cents\n/.test(text)) throw new Error(`the changelog is off:\n${text}`);
    });
    await t.step("A changelog in its own style keeps it", async () => {
      writeFileSync(join(t.repo, "CHANGELOG.md"), "# Changelog\n\n## 1.0.0\n- First release\n- Fix: the bag count lagged\n");
      const draft = await cli(["release-notes", "--since", "v1.0.0"]);
      if (draft.code !== 0 || !draft.out.includes("Since v1.0.0 · CHANGELOG.md") || !draft.out.includes("- Fix: the cart total rounds to cents") || draft.out.includes("###")) throw new Error(`release-notes: ${draft.code} ${draft.out}`);
      if (changelog().includes("Unreleased")) throw new Error("release-notes wrote without --write");
      const wrote = await cli(["release-notes", "--write"]);
      if (wrote.code !== 0 || !/^# Changelog\n\n## Unreleased\n\n- [\s\S]*- Fix: the cart total rounds to cents\n\n## 1\.0\.0\n- First release\n/.test(changelog())) throw new Error(`release-notes --write: ${wrote.out}\n${changelog()}`);
      const m = await mcp(t);
      const reply = JSON.stringify(await m.tool("release_notes", { since: "v1.0.0" }));
      m.close();
      if (!reply.includes("the cart total rounds to cents")) throw new Error(`release_notes: ${reply.slice(0, 400)}`);
      const none = await cli(["release-notes", "--since", "no-such-tag"]);
      if (none.code === 0) throw new Error("a tag that isn't there was accepted");
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.tap(notes().getByRole("button", { name: "Draft notes" }));
      await t.see(notes().getByText("Since v1.0.0"), 20_000);
    });
  },
};
