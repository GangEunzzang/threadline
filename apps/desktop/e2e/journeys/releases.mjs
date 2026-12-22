import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";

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
  const box = t.page.getByLabel("Release note").last();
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
      await t.see("Release with your own deploy commands");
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
};
