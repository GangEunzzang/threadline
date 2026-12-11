import { spawn } from "node:child_process";
import { createServer } from "node:net";

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

async function approved(t) {
  const f = await t.feature(SPEC, { build: false });
  await t.goFeature(f.id);
  await t.see("Show the cart count in the header");
  return f;
}

async function pickCodex(t, open = true) {
  const picker = t.page.getByRole("button", { name: /^Agent, model and permissions/ });
  if (open) await t.tap(picker);
  await t.tap(t.page.getByRole("dialog", { name: "Agent, model and permissions" }).getByRole("radio", { name: "Codex" }));
  await t.page.keyboard.press("Escape");
  await t.see(t.page.getByRole("button", { name: /^Agent, model and permissions: Codex/ }));
}

async function freePort() {
  return await new Promise((resolve) => {
    const s = createServer().listen(0, () => {
      const { port } = s.address();
      s.close(() => resolve(port));
    });
  });
}

export const macOnly = ["A preview port that's taken"];

export default {
  "Build a feature in the chat": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await approved(t);
    });
    t.scenario([{ mode: "edit", match: "header", plan: ["Read the header", "Add the count"], edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Added the count to the header.", sleep_ms: 800 }]);
    await t.step("Ask the agent to build it", async () => {
      await t.say("Build the header count");
      await t.see("Added the count to the header.", 20_000);
    });
    await t.step("The change is listed", async () => {
      const after = await t.idle(f.id);
      if (!after.files.some((c) => c.path === "src/header.js")) throw new Error(`files: ${after.files.map((c) => c.path).join(", ")}`);
      await t.see("src/header.js");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see("Added the count to the header.");
    });
  },

  "Answer the agent's question": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await approved(t);
    });
    t.scenario([
      { mode: "edit", once: true, ask: "Should the count include saved-for-later items?", result: "Should the count include saved-for-later items?" },
      { mode: "edit", match: "only the cart", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Counting only the cart." },
    ]);
    await t.step("The agent asks a question", async () => {
      await t.say("Build the header count");
      await t.see("The agent asked: Should the count include saved-for-later items?", 20_000);
    });
    await t.step("Answer it in the chat", async () => {
      await t.idle(f.id);
      await t.say("No, only the cart");
      await t.see("Counting only the cart.", 20_000);
      const after = await t.idle(f.id);
      if (after.asked) throw new Error(`still asking: ${after.asked.text}`);
    });
  },

  "Allow a refused command": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec", async () => {
      f = await approved(t);
    });
    t.scenario([
      { mode: "edit", once: true, refuse: [{ tool: "Bash", command: "npm install date-fns" }], text: "I need to install date-fns first." },
      { mode: "edit", text: "Installed it and finished." },
    ]);
    await t.step("The agent is refused a command", async () => {
      await t.say("Build the header count");
      await t.see("Not allowed yet", 20_000);
      await t.see("npm install date-fns");
    });
    await t.step("Allow it once", async () => {
      await t.idle(f.id);
      await t.tap(t.page.getByRole("button", { name: "Allow once" }).first());
      await t.see("Installed it and finished.", 20_000);
      const calls = t.calls("claude").filter((c) => c.mode === "edit");
      if (calls.length < 2) throw new Error(`the agent ran ${calls.length} time(s)`);
      if (!calls.at(-1).args.some((a) => a.startsWith("Bash(npm"))) throw new Error(`the retry was not allowed the command: ${calls.at(-1).args.join(" ")}`);
    });
  },

  "Queue a message and stop the run": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec and pick Codex", async () => {
      f = await approved(t);
      await pickCodex(t);
    });
    t.scenario([{ agent: "codex", mode: "edit", sleep_ms: 15_000, text: "Slow work done." }]);
    await t.step("Start a slow run", async () => {
      await t.say("Build the header count");
      await t.see(t.page.getByRole("button", { name: "Stop" }).first(), 15_000);
      await t.until(async () => (await t.composer().inputValue()) === "", { what: "the first message to be taken" });
      await t.page.waitForTimeout(1500);
    });
    await t.step("Queue a second message", async () => {
      await t.say("Also show it on the cart page");
      await t.see("1 queued");
    });
    await t.step("Remove the queued message", async () => {
      await t.tap(t.page.getByLabel("Queued messages").getByRole("button", { name: "Remove" }).first());
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).queued.length === 0, { what: "the queue to empty" });
    });
    await t.step("Stop the run", async () => {
      await t.tap(t.page.getByRole("button", { name: "Stop" }).first());
      const after = await t.idle(f.id, 10_000);
      if (after.last_run.ok !== false) throw new Error(`run ended with ok=${after.last_run.ok}`);
      await t.see("The run stopped before finishing.");
    });
  },

  "Pick the agent and model": async (t) => {
    await t.open(t.fixture());
    await t.step("Approve a spec", async () => {
      await approved(t);
    });
    await t.step("Open the agent picker", async () => {
      await t.tap(t.page.getByRole("button", { name: /^Agent, model and permissions/ }));
      await t.see(t.page.getByRole("dialog", { name: "Agent, model and permissions" }));
    });
    await t.step("Switch to Codex", async () => {
      await pickCodex(t, false);
    });
    t.scenario([{ agent: "codex", mode: "edit", text: "Codex built it." }]);
    await t.step("The next message goes to Codex", async () => {
      await t.say("Build the header count");
      await t.see("Codex built it.", 20_000);
      if (!t.calls("codex").length) throw new Error("codex was never called");
    });
  },

  "Use the repository's default agent": async (t) => {
    await t.open(t.fixture("shop", { files: { "threadline/config.json": { agent: "codex", checks: "npm test" } } }));
    await t.step("Approve a spec in a repository whose default agent is Codex", async () => {
      await approved(t);
    });
    await t.step("The composer starts on Codex", async () => {
      await t.see(t.page.getByRole("button", { name: /^Agent, model and permissions: Codex/ }), 5_000);
    });
    t.scenario([{ agent: "codex", mode: "edit", text: "Codex built it." }, { agent: "claude", mode: "edit", text: "Claude built it." }]);
    await t.step("The first message goes to Codex", async () => {
      await t.say("Build the header count");
      await t.see(t.page.getByText(/(Codex|Claude) built it\./).first(), 20_000);
      if (!t.calls("codex").length) throw new Error(`went to ${t.calls().map((c) => c.agent).join(", ")}, not the repository's default`);
    });
  },

  "Type the next message right away": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Approve a spec and pick Codex", async () => {
      f = await approved(t);
      await pickCodex(t);
    });
    t.scenario([{ agent: "codex", mode: "edit", sleep_ms: 8_000, text: "Slow work done." }]);
    await t.step("Send, then type the next message at once", async () => {
      await t.say("Build the header count");
      await t.say("Also show it on the cart page");
      await t.page.waitForTimeout(3000);
    });
    await t.step("The second message is kept", async () => {
      const g = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      const thread = await t.rpc("feature.thread", { repo: t.repo, id: f.id });
      const sent = thread.some((e) => JSON.stringify(e.kind).includes("Also show it on the cart page"));
      const draft = await t.composer().inputValue();
      if (!sent && !g.queued.length && !draft.includes("Also show it")) throw new Error("the second message vanished: not sent, not queued, and gone from the composer");
    });
    await t.step("Stop", async () => {
      await t.tap(t.page.getByRole("button", { name: "Stop" }).first());
      await t.idle(f.id, 10_000);
    });
  },

  "A preview port that's taken": async (t) => {
    const port = await freePort();
    const holder = spawn(process.execPath, ["-e", `require("net").createServer().listen(${port}); setTimeout(() => {}, 120000)`], { stdio: "ignore" });
    try {
      const config = { agent: "claude_code", checks: "npm test", preview: { command: `PORT=${port} node server.mjs`, url: `http://localhost:${port}` } };
      await t.open(t.fixture("shop", { files: { "threadline/config.json": config } }));
      await t.until(async () => {
        const c = await new Promise((r) => {
          const s = createServer().once("error", () => r(true)).listen(port, () => s.close(() => r(false)));
        });
        return c;
      }, { what: "the other program to hold the port" });
      await t.step("Start the preview while another program holds its port", async () => {
        await approved(t);
        await t.tap(t.page.getByRole("button", { name: "Preview", exact: true }));
        await t.tap(t.page.getByRole("button", { name: "Start preview" }));
        await t.see(t.page.getByText(`Port ${port} is taken by node`), 20_000);
        await t.see(t.page.getByText(`kill ${holder.pid}`, { exact: true }));
      });
      await t.step("Stop it and the preview starts again", async () => {
        await t.tap(t.page.getByRole("button", { name: "Stop node" }));
        await t.until(() => holder.exitCode !== null || holder.signalCode !== null, { what: "the other program to stop" });
        await t.until(async () => (await t.rpc("preview.get", { repo: t.repo, id: (await t.rpc("features.list", { repo: t.repo }))[0].id })).ready, { timeout: 20_000, what: "the preview to answer" });
        await t.see(t.page.getByText(/^Running/).first(), 10_000);
      });
      await t.step("Dark", async () => {
        await t.theme("dark");
        await t.tap(t.page.getByRole("button", { name: "Preview", exact: true })).catch(() => undefined);
      });
    } finally {
      holder.kill();
    }
  },

  "Start building from the next step": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("An approved spec with design skipped", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.rpc("design.skip", { repo: t.repo, id: f.id });
      await t.goFeature(f.id);
      await t.see("Tell the agent what to build");
    });
    t.scenario([{ mode: "edit", edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Built the count." }]);
    await t.step("Start building in one click", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start building" }));
      await t.see("Built the count.", 20_000);
      const call = t.calls("claude").filter((c) => c.mode === "edit").at(-1);
      if (!call?.prompt.includes("Build it as the spec says.")) throw new Error(`the agent got: ${call?.prompt.slice(0, 200)}`);
    });
    await t.step("⌘⇧Enter runs the checks next", async () => {
      await t.idle(f.id);
      await t.see("Run checks on the changes");
      await t.page.evaluate(() => (document.activeElement instanceof HTMLElement ? document.activeElement.blur() : undefined));
      await t.page.keyboard.press("ControlOrMeta+Shift+Enter");
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).checks?.command === "npm test", { what: "the checks to run with the suggested command" });
    });
    await t.step("In Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(t.page.getByRole("tab", { name: /점검/ }));
    });
  },

  "A finished run's plan stops counting": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("An approved spec", async () => {
      f = await approved(t);
    });
    t.scenario([{ mode: "edit", plan: ["Read the header", "Add the count"], edits: { "src/header.js": "export const header = (n) => `Cart (${n})`;\n" }, text: "Built the count." }]);
    await t.step("The agent plans two steps and never ticks them off", async () => {
      await t.say("Build it");
      await t.see("Built the count.", 20_000);
      await t.idle(f.id);
    });
    await t.step("The plan reads Plan, not 0 of 2 done", async () => {
      const plan = t.page.getByLabel("The agent's plan");
      await t.see(plan.getByText("Plan", { exact: true }));
      if (await t.page.getByText(/0 of 2 done/).count()) throw new Error("the finished run still counts 0 of 2");
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByLabel("에이전트의 계획").getByText("계획", { exact: true }));
    });
  },
};
