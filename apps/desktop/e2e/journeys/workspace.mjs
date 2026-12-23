import { spawn } from "node:child_process";
import { createServer } from "node:net";
import { buildRule, NESTED_SPEC, shot } from "../lib/doneWhen.mjs";
import { busyFeature, tour } from "../lib/busy.mjs";
import { richShop } from "../lib/rich.mjs";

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

// why: who holds a taken port is read with lsof and ps, as the Mac has them.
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
      await t.see("You stopped the run.");
    });
  },

  "A run you stop is not a failure": async (t) => {
    await t.open(t.fixture());
    const main = t.page.locator("main");
    const chat = t.page.getByRole("region", { name: /Chat with the agent|에이전트와 채팅/ });
    const side = (name) => t.tap(t.page.locator("aside").getByRole("button", { name }).first());
    const reads = async (where, id, wanted, never) => {
      const row = main.locator("*").filter({ hasText: id }).filter({ hasText: wanted }).last();
      await t.see(row, 15_000);
      const said = (await row.innerText()).replace(/\s+/g, " ");
      if (never.test(said)) throw new Error(`${where} says "${said}" about ${id}`);
    };
    let stopped;
    let crashed;
    await t.step("Stop a slow run with the Stop button", async () => {
      stopped = await approved(t);
      t.scenario([{ mode: "edit", match: "slowly", sleep_ms: 20_000, text: "Slow work done." }, { mode: "edit", match: "crash", error: true, edits: null, text: "Reading the cart.", result: "panic: index out of range" }]);
      await t.say("Build the header count slowly");
      await t.see(t.page.getByRole("button", { name: "Stop" }).first(), 15_000);
      await t.until(async () => (await t.composer().inputValue()) === "", { what: "the message to be taken" });
      await t.tap(t.page.getByRole("button", { name: "Stop" }).first());
      const after = await t.idle(stopped.id, 15_000);
      if (after.last_run.ok !== false || after.last_run.end !== "stopped") throw new Error(`the run ended as ${JSON.stringify({ ok: after.last_run.ok, end: after.last_run.end })}`);
    });
    await t.step("The feature says you stopped it: chat, tab, Build head and next step", async () => {
      await t.see(chat.getByText("You stopped the run."));
      const build = t.page.getByRole("tab", { name: /Build/ });
      await t.see(build.getByText("You stopped the last run"));
      await t.tap(build);
      await t.see(/Claude Code · stopped after/);
      await t.see(main.getByRole("status").getByText("Tell the agent how to go on"));
      const said = await main.innerText();
      if (/fail/i.test(said)) throw new Error(`the feature screen says failed after a Stop: ${said.split("\n").filter((l) => /fail/i.test(l)).join(" | ")}`);
      if (await main.locator("[class*='mark_failed'], [class*='runBad'], [class*='systemBad']").count()) throw new Error("a red failed mark shows after a Stop");
    });
    await t.step("A second feature whose agent crashes", async () => {
      crashed = await t.rpc("feature.create", { repo: t.repo, description: "Empty cart message\n\n## Done when\n- An empty cart says so\n" });
      await t.rpc("spec.approve", { repo: t.repo, id: crashed.id });
      await t.rpc("message.send", { repo: t.repo, id: crashed.id, text: "crash it", agent: null, allow_commands: null, attachments: [] });
      const after = await t.idle(crashed.id, 15_000);
      if (after.last_run.end !== "failed") throw new Error(`the crashed run ended as ${after.last_run.end}`);
      await t.goFeature(crashed.id);
      await t.see(chat.getByText("The run failed."));
      await t.see(chat.getByRole("button", { name: /Claude Code said/ }).getByText("panic: index out of range"));
      await t.see(t.page.getByRole("tab", { name: /Build/ }).getByText("Last run failed"));
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      await t.see(/Claude Code · failed after/);
    });
    await t.step("Features, All work and the Brief word each the same way", async () => {
      for (const [where, open] of [["Features", () => t.nav("Features")], ["All work", () => side(/^All work/)], ["Brief", () => side(/^Brief/)]]) {
        await open();
        await reads(where, stopped.id, "You stopped the last run", /fail/i);
        await reads(where, crashed.id, "Last run failed", /stopped the last run/);
      }
    });
    await t.step("So does ⌘K", async () => {
      await t.page.keyboard.press("ControlOrMeta+k");
      const palette = t.page.getByRole("dialog", { name: "Command palette" });
      await t.see(palette.getByRole("option", { name: new RegExp(stopped.id) }).getByText("You stopped the last run"));
      await t.see(palette.getByRole("option", { name: new RegExp(crashed.id) }).getByText("Last run failed"));
      await t.page.keyboard.press("Escape");
    });
    await t.step("Done lists the crash as a failed build and leaves out the run you stopped", async () => {
      const done = await t.rpc("work.finished", { repo: t.repo });
      const builds = done.filter((d) => d.kind === "build").map((d) => `${d.feature}:${d.end}`);
      if (builds.join() !== `${crashed.id}:failed`) throw new Error(`Done holds ${builds.join(", ") || "no builds"}`);
      await t.goFeature(crashed.id);
      await t.more("Runs");
      await t.see(t.page.getByRole("region", { name: "Runs" }).getByText("Failed", { exact: true }));
      await t.goFeature(stopped.id);
      await t.more("Runs");
      await t.see(t.page.getByRole("region", { name: "Runs" }).getByText("Stopped", { exact: true }));
    });
    await t.step("In Korean, Solarized dark", async () => {
      await t.lang("ko");
      await t.theme("solarized-dark");
      await t.see(chat.getByText("실행을 멈췄어요."));
      await t.see(t.page.getByRole("tab", { name: /빌드/ }).getByText("마지막 실행을 멈췄어요"));
      if (/실패/.test(await main.innerText())) throw new Error("the Korean feature screen says 실패 after a Stop");
      await t.more("실행 기록");
      await t.see(t.page.getByRole("region", { name: "실행 기록" }).getByText("멈춤", { exact: true }));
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
  "The prompt cache counts down after a Claude run": async (t) => {
    await t.open(t.fixture("pocket"));
    const timer = () => t.page.getByRole("timer", { name: /Prompt cache/ });
    let f;
    await t.step("Claude builds and writes to its five-minute cache", async () => {
      t.scenario([{ mode: "edit", match: "Build it", text: "Built it.", usage: { cache_ttl: "5m" } }]);
      f = await t.feature(SPEC);
      await t.goFeature(f.id);
      await t.see(timer());
      const label = await timer().getAttribute("aria-label");
      if (!/^Prompt cache: [45]:\d\d left$/.test(label)) throw new Error(`the timer says "${label}"`);
      const title = await timer().getAttribute("title");
      if (!title.includes("Send now")) throw new Error(`no hint to send now: ${title}`);
    });
    await t.step("It counts down every second", async () => {
      const before = await timer().innerText();
      await t.until(async () => (await timer().innerText()) !== before, { what: "the timer to tick", timeout: 4000 });
    });
    await t.step("A session on the hour-long cache shows an hour", async () => {
      t.scenario([{ mode: "edit", match: "longer", text: "Done.", usage: { cache_ttl: "1h" } }]);
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Make the label longer", agent: null, allow_commands: null, attachments: [] });
      await t.idle(f.id);
      await t.until(async () => /^Cache (59|60) min$/.test(await timer().innerText()), { what: "the hour-long cache" });
      if (!(await timer().getAttribute("title")).includes("for an hour")) throw new Error("the hour isn't explained");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(timer());
    });
    await t.step("Codex has no timer", async () => {
      await t.theme("light");
      await pickCodex(t);
      if (await timer().count()) throw new Error("a timer shows for Codex");
    });
  },
  "A reply reads cleanly in the chat": async (t) => {
    await t.open(t.fixture("api"));
    const chat = t.page.getByRole("region", { name: "Chat with the agent" });
    await t.step("The agent answers with a table, line notes and a done-when report", async () => {
      t.scenario([buildRule("done")]);
      const f = await t.feature(NESTED_SPEC);
      await t.goFeature(f.id);
      await t.see(chat.getByText("3 of 3 done-when items met"));
    });
    await t.step("The table is a table", async () => {
      await shot(t, "chat-light");
      await t.see(chat.getByRole("columnheader", { name: "Scope" }));
      await t.see(chat.getByRole("cell", { name: "12 passed" }));
      if (await chat.getByText("|---|").count()) throw new Error("the table shows as raw Markdown");
    });
    await t.step("Blocks written for Threadline stay out of the reply", async () => {
      const said = await chat.innerText();
      for (const raw of ['"path"', '"criterion"', "```"]) if (said.includes(raw)) throw new Error(`the chat shows ${raw}`);
      await t.see(chat.getByText("1 note on changed lines. See it in Changes."));
    });
    await t.step("Every changed file shows its folder", async () => {
      for (const [path, label] of [["app/orders/router.py", "orders/router.py"], ["app/customers/router.py", "customers/router.py"], ["app/orders/export.py", "orders/export.py"]]) {
        const chip = (await chat.locator(`[title="${path}"]`).first().innerText()).trim();
        if (!chip.startsWith(`${label}\n`) && !chip.startsWith(`${label} `) && !chip.startsWith(`${label}+`)) throw new Error(`${path} shows as "${chip}"`);
      }
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(chat.getByRole("columnheader", { name: "Scope" }));
      await shot(t, "chat-dark");
    });
  },

  "The composer fits a narrow chat": async (t) => {
    await t.open(t.fixture("pocket"));
    const divider = t.page.getByRole("separator", { name: /Resize the chat/ });
    const chat = t.page.getByRole("region", { name: "Chat with the agent" });
    const fits = async () => {
      const box = await chat.locator("#composer").evaluate((el) => {
        const frame = el.closest("div[class*='composer']");
        const send = [...frame.querySelectorAll("button")].at(-1);
        const pick = frame.querySelector("button[aria-label^='Agent, model and permissions'] span");
        const bar = send.parentElement;
        const f = frame.getBoundingClientRect();
        const s = send.getBoundingClientRect();
        return { frame: f.right, send: s.right, sendW: s.width, spill: bar.scrollWidth - bar.clientWidth, pick: pick.clientWidth, cut: pick.scrollWidth - pick.clientWidth, label: pick.textContent };
      });
      if (box.send > box.frame - 4 || box.sendW < 28) throw new Error(`Send ends at ${Math.round(box.send)}px in a composer that ends at ${Math.round(box.frame)}px`);
      if (box.spill > 1) throw new Error(`the composer's row spills ${box.spill}px`);
      const limit = (await chat.locator("button[data-agent]").innerText()).replace(/\s+/g, " ").trim();
      if (!/^Weekly (limit )?58%$/.test(limit)) throw new Error(`the plan limit beside Send reads "${limit}"`);
      if (box.cut > 1 && box.pick < 44) throw new Error(`the model picker has ${box.pick}px for "${box.label}"`);
    };
    await t.step("A Claude run that leaves a weekly limit, context use and an hour-long cache", async () => {
      t.scenario([{ mode: "edit", match: "Build it", text: "Built it.", limits: { five_hour: 0.42, seven_day: 0.58 }, usage: { input: 14000, output: 300, cache_ttl: "1h" } }]);
      const f = await t.feature(SPEC);
      await t.goFeature(f.id);
      await t.see(t.page.getByRole("timer", { name: /Prompt cache/ }));
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
    });
    for (const width of [1440, 1180]) {
      await t.step(`${width}px wide with the chat at its narrowest`, async () => {
        await t.page.setViewportSize({ width, height: 900 });
        await t.see(divider);
        await divider.focus();
        for (let i = 0; i < 40; i++) await t.page.keyboard.press("ArrowLeft");
        await t.page.waitForTimeout(300);
        if ((await chat.boundingBox()).width > 420) throw new Error(`the chat is still ${(await chat.boundingBox()).width}px wide`);
        await shot(t, `composer-${width}-light`);
        await fits();
      });
    }
    await t.step("The limit says which windows and when they reset on hover", async () => {
      await chat.locator("button[data-agent]").hover();
      const tip = chat.getByRole("tooltip");
      await t.see(tip.getByText("Claude Code plan limits"));
      await t.see(tip.getByText("5-hour"));
      await t.see(tip.getByText(/resets/).first());
      await t.page.mouse.move(0, 0);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(divider);
      await fits();
      await shot(t, "composer-dark");
    });
  },

  "An answer in two languages shows one": async (t) => {
    await t.open(t.fixture("pocket"));
    const chat = t.page.getByRole("region", { name: /Chat with the agent|에이전트와 채팅/ });
    const EN = "No, I haven't started yet. Nothing in this folder has changed so far.";
    const KO = "아니요, 아직 시작하지 않았어요. 지금까지 이 작업 폴더에서 바뀐 건 없어요.";
    let f;
    await t.step("An agent answers in English, then the same in Korean", async () => {
      t.scenario([
        { match: "started", mode: "edit", edits: null, text: `${EN}\n\n---\n\n한국어 해석:\n\n${KO}` },
        { match: "break", mode: "edit", error: true, edits: null, text: "Looking at the screen first.", result: "connection reset by peer (os error 54)" },
      ]);
      f = await t.feature("Budget alerts\nWarn when a category goes over its budget.", { build: false });
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Have you started?", agent: null, allow_commands: null, attachments: [] });
      await t.idle(f.id);
      await t.goFeature(f.id);
      await t.see(chat.getByText(EN));
    });
    await t.step("In English the Korean half is behind Show original", async () => {
      if (await chat.getByText(KO).isVisible()) throw new Error("both halves are shown");
      if (await chat.getByText("한국어 해석:").isVisible()) throw new Error("the translation's label is shown as an answer");
      await t.tap(chat.getByText("Show original"));
      await t.see(chat.getByText(KO));
      for (const said of [EN, KO]) if (!(await chat.getByText(said).evaluate((el) => !!el.closest("[data-quoted]")))) throw new Error(`"${said.slice(0, 20)}…" isn't marked as the agent's words`);
    });
    await t.step("In Korean it is the other way round", async () => {
      await t.lang("ko");
      await t.see(chat.getByText(KO));
      if (await chat.getByText(EN).isVisible()) throw new Error("the English half is shown in a Korean window");
      await t.see(chat.getByText("원문 보기"));
    });
    await t.step("A run that fails says so in a muted line with a cross and quotes the agent", async () => {
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "break it", agent: null, allow_commands: null, attachments: [] });
      await t.idle(f.id);
      const line = chat.getByText("실행이 실패했어요.");
      await t.see(line);
      const colours = await line.evaluate((el) => [getComputedStyle(el).color, getComputedStyle(document.documentElement).getPropertyValue("--tl-bad")]);
      const probe = await t.page.evaluate((c) => { const d = document.createElement("i"); d.style.color = c; document.body.append(d); const v = getComputedStyle(d).color; d.remove(); return v; }, colours[1]);
      if (colours[0] === probe) throw new Error("the failed line is a red sentence");
      await t.see(chat.getByRole("button", { name: /Claude Code의 말/ }).getByText("connection reset by peer (os error 54)"));
    });
    await t.step("Solarized dark", async () => {
      await t.theme("solarized-dark");
      await t.see(chat.getByText("실행이 실패했어요."));
    });
  },

  "Resize the chat beside the stage": async (t) => {
    await t.open(t.fixture("pocket"));
    const divider = t.page.getByRole("separator", { name: /Resize the chat/ });
    const chat = t.page.getByRole("region", { name: "Chat with the agent" });
    const stage = t.page.getByRole("region", { name: "Feature details" });
    const now = async () => Number(await divider.getAttribute("aria-valuenow"));
    const chatW = async () => Math.round((await chat.boundingBox()).width);
    let start;
    await t.step("Open an approved feature", async () => {
      const f = await t.feature("Show the step count on the home screen", { build: false });
      await t.goFeature(f.id);
      await t.see(divider);
      await t.tap(t.page.getByRole("tab", { name: /Build/ }));
      start = await t.until(now, { what: "the divider to measure the body" });
      if (start !== 400) throw new Error(`the chat starts at ${start}px, not 400px`);
      if (Math.abs((await chatW()) - start) > 1) throw new Error("aria-valuenow doesn't match the chat's width");
      if ((await stage.boundingBox()).width <= start) throw new Error("the stage is not the wide side");
    });
    await t.step("Every step keeps the same split", async () => {
      for (const name of [/Spec/, /Design/, /Build/]) {
        await t.tap(t.page.getByRole("tab", { name }));
        await t.see(t.page.getByRole("tab", { name, selected: true }));
        if ((await now()) !== start) throw new Error(`the chat is ${await now()}px on ${name}`);
      }
    });
    await t.step("Drag the divider 160px right", async () => {
      const box = await divider.boundingBox();
      const x = box.x + box.width / 2;
      const y = box.y + 200;
      await t.page.mouse.move(x, y);
      await t.page.mouse.down();
      for (let i = 1; i <= 8; i++) await t.page.mouse.move(x + i * 20, y);
      await t.page.mouse.up();
      await t.until(async () => Math.abs((await now()) - (start + 160)) <= 1, { what: "the chat to be 160px wider" });
      if (Math.abs((await chatW()) - (start + 160)) > 1) throw new Error("the chat didn't follow the divider");
    });
    await t.step("Reload; the width stays", async () => {
      await t.page.reload();
      await t.see(divider);
      await t.until(async () => Math.abs((await now()) - (start + 160)) <= 1, { what: "the dragged width after a reload" });
    });
    await t.step("Arrow keys step it; double-click resets", async () => {
      await divider.focus();
      await t.page.keyboard.press("ArrowLeft");
      await t.until(async () => Math.abs((await now()) - (start + 136)) <= 1, { what: "ArrowLeft to take 24px off" });
      await divider.dblclick({ position: { x: 4, y: 200 } });
      await t.until(async () => Math.abs((await now()) - start) <= 1, { what: "double-click to go back to the default" });
    });
    await t.step("⌘\\ focuses the chat", async () => {
      await t.composer().click();
      await t.page.keyboard.press("ControlOrMeta+Backslash");
      await t.until(async () => !(await stage.isVisible()), { what: "the stage to hide" });
      const body = t.page.viewportSize().width;
      if ((await chatW()) < body * 0.6) throw new Error("the chat didn't fill the body");
      await t.see(t.page.getByRole("button", { name: "Show the stage", pressed: true }));
    });
    await t.step("⌘\\ again brings the stage back", async () => {
      await t.page.keyboard.press("ControlOrMeta+Backslash");
      await t.see(stage);
    });
    await t.step("The button on the divider does the same", async () => {
      await divider.hover({ position: { x: 4, y: 200 } });
      await t.tap(t.page.getByRole("button", { name: "Focus the chat" }));
      await t.until(async () => !(await stage.isVisible()), { what: "the stage to hide" });
      await t.tap(t.page.getByRole("button", { name: "Show the stage" }));
      await t.see(stage);
    });
    await t.step("⌘K lists Focus the chat", async () => {
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+k");
      const palette = t.page.getByRole("dialog", { name: "Command palette" });
      await palette.getByRole("combobox").fill("focus the chat");
      await t.see(palette.getByRole("option", { name: /Focus the chat/ }).first());
      await t.page.keyboard.press("Escape");
    });
    await t.step("The chat stops at its maximum and the step tabs keep their labels", async () => {
      await divider.focus();
      await t.page.keyboard.press("End");
      await t.until(async () => (await now()) === Number(await divider.getAttribute("aria-valuemax")), { what: "the chat to reach its maximum" });
      if ((await chatW()) > 640) throw new Error(`the chat is ${await chatW()}px wide`);
      if ((await stage.boundingBox()).width < 559) throw new Error(`the stage shrank to ${Math.round((await stage.boundingBox()).width)}px`);
      const tab = t.page.getByRole("tab", { name: /Spec/ });
      const box = await tab.getByText("Spec", { exact: true }).boundingBox();
      if (!box || box.width < 10) throw new Error("the step label is gone");
      await t.tap(tab);
      await t.see(t.page.getByRole("tab", { name: /Spec/, selected: true }));
    });
    await t.step("Narrow stage in dark", async () => {
      await t.theme("dark");
      await t.see(divider);
    });
  },

  "Chat and stage at three window sizes": async (t) => {
    const { ids } = await richShop(t);
    const views = [["Spec", "spec", ids.stock], ["Design", "design", ids.slots], ["Build", "changes", ids.coupon]];
    for (const theme of ["light", "dark"]) {
      await t.theme(theme);
      for (const width of [1280, 1440, 1920]) {
        await t.page.setViewportSize({ width, height: width === 1920 ? 1080 : 900 });
        for (const [name, tab, id] of views) {
          await t.step(`${width} ${theme} ${name}`, async () => {
            await t.page.evaluate(([repo, id, tab]) => (localStorage.setItem(`threadline.tab.${repo}.${id}`, tab), localStorage.setItem(`threadline.tabNeed.${repo}.${id}`, "*")), [t.repo, id, tab]);
            await t.goFeature(id);
            await t.see(t.page.getByRole("separator", { name: /Resize the chat/ }));
            await t.page.waitForTimeout(400);
            const chat = (await t.page.getByRole("region", { name: "Chat with the agent" }).boundingBox()).width;
            const stage = (await t.page.getByRole("region", { name: "Feature details" }).boundingBox()).width;
            if (chat < 359 || stage <= chat) throw new Error(`chat ${Math.round(chat)}px, stage ${Math.round(stage)}px`);
          });
        }
      }
    }
  },

  "A long busy feature stays readable": async (t) => {
    let busy;
    const chat = t.page.locator("#feature-chat");
    const stage = t.page.getByRole("region", { name: "Feature details" });
    const width = async (loc) => Math.round((await loc.boundingBox()).width);
    const tab = (name) => t.page.getByRole("tab", { name }).first();
    await t.step("A feature with a long chat, 150 changed files and failed checks", async () => {
      busy = await busyFeature(t, { turns: Number(process.env.BUSY_TURNS ?? 6) });
      if (process.env.BUSY_LANG) await t.lang(process.env.BUSY_LANG);
      if (process.env.BUSY_THEME) await t.theme(process.env.BUSY_THEME);
      await t.page.evaluate(() => localStorage.setItem("threadline.chatWidth", "1014"));
      await t.goFeature(busy.id);
      await t.see(t.page.getByRole("separator", { name: /Resize the chat|채팅 너비/ }));
    });
    if (process.env.BUSY_SHOTS) return tour(t, busy.id, process.env.BUSY_TAG ?? "shot");
    await t.step("A chat width saved before there was a maximum is dropped", async () => {
      await t.until(async () => (await width(chat)) <= 640 && (await width(stage)) > (await width(chat)), { what: "the chat to be the narrow side" });
      for (const name of ["Spec", "Design", "Build", "Checks", "Ship"]) {
        const label = tab(new RegExp(name)).getByText(name, { exact: true });
        if ((await label.boundingBox())?.width < 10) throw new Error(`the ${name} tab shows no label`);
      }
    });
    await t.step("It opens on the step that needs you; arrow keys move between steps", async () => {
      await t.see(t.page.getByRole("tab", { name: /Checks/, selected: true }));
      await tab(/Checks/).focus();
      await t.page.keyboard.press("ArrowRight");
      await t.see(t.page.getByRole("tab", { name: /Ship/, selected: true }));
      await t.page.keyboard.press("ArrowLeft");
      await t.see(t.page.getByRole("tab", { name: /Checks/, selected: true }));
    });
    await t.step("Only the latest turns are mounted", async () => {
      const nodes = await chat.evaluate((el) => el.querySelectorAll("*").length);
      const frames = await chat.evaluate(async (el) => {
        const scroller = el.querySelector("[aria-live]");
        const times = [];
        let last = performance.now();
        for (let i = 0; i < 90; i++) {
          scroller.scrollTop = (scroller.scrollHeight * (i % 30)) / 30;
          await new Promise((r) => requestAnimationFrame(r));
          const now = performance.now();
          times.push(now - last);
          last = now;
        }
        times.sort((x, y) => x - y);
        return { median: Math.round(times[45]), worst: Math.round(times[89]) };
      });
      console.log(`       chat: ${nodes} elements, a scrolled frame takes ${frames.median} ms (worst ${frames.worst} ms)`);
      if (nodes > 1200) throw new Error(`the chat holds ${nodes} elements`);
    });
    await t.step("What Threadline sent for you is a note, not your bubble", async () => {
      const earlier = chat.getByRole("button", { name: /^Show \d+ earlier messages?$/ });
      const note = chat.getByText("Asked the agent to draft the spec");
      await t.until(async () => {
        if (await note.count()) return true;
        await earlier.click({ timeout: 1000 }).catch(() => undefined);
        return false;
      }, { what: "the first message of the chat" });
      await chat.evaluate((el) => el.querySelector("[aria-live]").scrollTo(0, 0));
      await t.see(note);
      if (await chat.getByText("Draft the spec from my request.").count()) throw new Error("the internal prompt shows in the chat");
    });
    await t.step("Jump to latest sits under the chat, not on it", async () => {
      const jump = t.page.getByRole("button", { name: "Jump to latest" });
      await t.see(jump);
      const overlap = await jump.evaluate((el) => {
        const scroller = el.closest("section").querySelector("[aria-live]").getBoundingClientRect();
        return scroller.bottom - el.getBoundingClientRect().top;
      });
      if (overlap > 0) throw new Error(`the pill covers ${Math.round(overlap)}px of the chat`);
    });
    await t.step("A turn lists six changed files and folds the rest", async () => {
      const more = chat.getByRole("button", { name: /^Show \d+ more$/ }).first();
      await t.see(more);
      const chips = await chat.locator("[class*='_file_']").count();
      if (chips > 30) throw new Error(`${chips} file chips are on the page`);
      if (!(await chat.getByText(/1\d\d files changed/).first().isVisible())) throw new Error("the turn doesn't say how many files it changed");
    });
    await t.step("Build and Checks show the same done-when count", async () => {
      await t.see(t.page.getByRole("region", { name: "Done when" }).getByText(/18 of 20 met/));
      await t.tap(tab(/Build/));
      await t.see(t.page.getByRole("region", { name: "Done when" }).getByText(/18 of 20 met/));
    });
    await t.step("Nothing sits under a button on Ship at 1024px", async () => {
      await t.page.setViewportSize({ width: 1024, height: 768 });
      await t.tap(tab(/Ship/));
      await t.see(t.page.getByRole("button", { name: /Merge into main/ }));
      const hits = await stage.evaluate((root) => {
        const out = [];
        for (const button of root.querySelectorAll("[role=tabpanel] button")) {
          const b = button.getBoundingClientRect();
          if (!b.width) continue;
          const walker = document.createTreeWalker(root.querySelector("[role=tabpanel]"), NodeFilter.SHOW_TEXT);
          for (let n = walker.nextNode(); n; n = walker.nextNode()) {
            if (!n.textContent.trim() || button.contains(n)) continue;
            const range = document.createRange();
            range.selectNodeContents(n);
            for (const r of range.getClientRects()) {
              if (r.width && r.left < b.right - 1 && r.right > b.left + 1 && r.top < b.bottom - 1 && r.bottom > b.top + 1) out.push(`"${n.textContent.trim().slice(0, 30)}" under "${button.textContent.trim().slice(0, 20)}"`);
            }
          }
        }
        return out;
      });
      if (hits.length) throw new Error(`text under a control: ${hits.slice(0, 3).join("; ")}`);
      if ((await width(stage)) <= (await width(chat))) throw new Error("the stage is not the wide side at 1024px");
    });
    await t.step("A pane replaces the step tabs", async () => {
      await t.page.setViewportSize({ width: 1440, height: 900 });
      await t.tap(t.page.locator("header").getByRole("button", { name: "Terminal" }));
      await t.until(async () => (await t.page.getByRole("tab", { name: /Checks/ }).count()) === 0, { what: "the step tabs to go" });
      await t.tap(t.page.locator("header").getByRole("button", { name: "Stage" }));
      await t.see(tab(/Checks/));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByRole("separator", { name: /Resize the chat/ }));
    });
  },
};
