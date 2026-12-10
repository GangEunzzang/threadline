import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

const config = (repo) => JSON.parse(readFileSync(join(repo, "threadline", "config.json"), "utf8"));

export default {
  "Set up a new repository": async (t) => {
    const repo = t.fixture("shop", { drop: ["threadline/config.json"] });
    await t.step("Open a repository with no setup", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
    });
    await t.step("It found the agents, checks and preview", async () => {
      await t.see(t.page.getByText(/Claude Code [\d.]+ and Codex [\d.]+ are installed/).first());
      const checks = await t.page.getByLabel("Checks command").inputValue();
      if (!checks.includes("npm test")) throw new Error(`checks command is "${checks}"`);
      const preview = await t.page.getByLabel("Command that starts the app").inputValue();
      if (!preview.includes("npm")) throw new Error(`preview command is "${preview}"`);
    });
    await t.step("Start my own feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start my own feature" }));
      await t.see("What do you want to build?", 15_000);
      await t.until(() => existsSync(join(repo, "threadline", "config.json")), { what: "threadline/config.json" });
      const saved = config(repo);
      if (!saved.checks?.includes("npm test")) throw new Error(`saved: ${JSON.stringify(saved)}`);
    });
  },
  "Preview address from the server file": async (t) => {
    const repo = t.fixture("shop", { drop: ["threadline/config.json"] });
    await t.step("Open a repository with no setup", async () => {
      await t.open(repo);
      await t.see("Almost ready. Here’s what Threadline found.", 20_000);
    });
    await t.step("The preview address is the port server.mjs listens on", async () => {
      const report = await t.rpc("repo.setup", { repo: t.repo });
      const url = report.detected?.preview?.url ?? report.config?.preview?.url ?? "";
      if (url !== "http://localhost:4173") throw new Error(`setup suggests ${JSON.stringify(report.detected?.preview ?? report.config?.preview)}`);
      const values = await t.page.locator("input").evaluateAll((els) => els.map((e) => e.value));
      if (!values.includes("http://localhost:4173")) throw new Error(`the setup screen shows ${values.join(", ")}`);
    });
  },
  "Change the checks command later": async (t) => {
    const repo = t.fixture();
    await t.open(repo);
    await t.step("Open Repository setup from the sidebar", async () => {
      await t.nav("Repository setup");
      await t.see(t.page.getByLabel("Checks command"));
    });
    await t.step("Change the checks command", async () => {
      await t.page.getByLabel("Checks command").fill("npm test -- --quiet");
      await t.tap(t.page.getByRole("button", { name: "Save and close" }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
      await t.until(() => config(repo).checks === "npm test -- --quiet", { what: "the saved checks command" });
    });
    await t.step("Setup in dark", async () => {
      await t.theme("dark");
      await t.nav("Repository setup");
      await t.see(t.page.getByLabel("Checks command"));
    });
    await t.step("Setup in Korean", async () => {
      await t.lang("ko");
      await t.nav("저장소 설정");
      await t.see(t.page.getByLabel("점검 명령"));
      await t.see("저장하고 닫기");
    });
  },
};
