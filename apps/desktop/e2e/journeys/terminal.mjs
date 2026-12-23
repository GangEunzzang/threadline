import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { join } from "node:path";
import { deflateSync, crc32 } from "node:zlib";
import { mcp, tl } from "../lib/cli.mjs";
import { agreeToHooks, hooksDialog } from "../lib/outside.mjs";
import { env as browserEnv } from "./browser.mjs";

// why: it measures how wide the machine's own Korean and CJK fonts draw; the Linux runners have none and fall back to a narrower one.
export const macOnly = ["Korean text fills its cells"];
export const env = (ctx) => (ctx.journey === "Open a path and an address from the output" ? browserEnv(ctx) : {});

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

function panes(node, out = []) {
  if (Array.isArray(node)) node.forEach((n) => panes(n, out));
  else if (node && typeof node === "object") {
    if (typeof node.id === "string" && node.kind !== undefined) out.push(node);
    Object.values(node).forEach((v) => panes(v, out));
  }
  return out;
}

async function shellPanes(t, id) {
  const layout = await t.rpc("term.layout", { repo: t.repo, id });
  return panes(layout).filter((p) => JSON.stringify(p.kind).includes("shell"));
}

async function typeInTerminal(t, text) {
  await t.page.locator(".xterm").last().click();
  await t.page.keyboard.type(text);
  await t.page.keyboard.press("Enter");
}

async function startShell(t) {
  const newShell = t.page.getByRole("button", { name: "New terminal", exact: true });
  await newShell.or(t.page.locator(".xterm")).first().waitFor();
  if (await newShell.count()) await t.tap(newShell.first());
}

/** A short prompt without the machine's name, for zsh and bash alike. */
function plainPrompt(t) {
  writeFileSync(join(t.home, ".zshrc"), "PROMPT='%1~ %# '\nunsetopt PROMPT_SP\n");
  writeFileSync(join(t.home, ".bash_profile"), "PS1='\\W \\$ '\n");
}

const read = async (t, pane, after) => (await t.rpc("term.read", { repo: t.repo, pane, after })).text;

async function prompt(t, pane) {
  await t.until(async () => /[%$#>] *$/m.test((await read(t, pane)).trimEnd() + " "), { what: "the shell prompt" });
}

/** Types a line into one pane and waits until `expect` shows in its output. */
async function run(t, pane, line, expect) {
  await t.page.locator(`[data-pane="${pane}"] .xterm`).click();
  await t.page.keyboard.type(line);
  await t.page.keyboard.press("Enter");
  if (expect) await t.until(async () => (expect instanceof RegExp ? expect.test(await read(t, pane)) : (await read(t, pane)).includes(expect)), { what: `${expect} in the pane` });
}

async function layoutOf(t, id) {
  return t.rpc("term.layout", { repo: t.repo, id });
}

async function firstShell(t, f) {
  await startShell(t);
  const [pane] = await t.until(async () => {
    const list = await shellPanes(t, f.id);
    return list.length > 0 ? list : null;
  }, { what: "a shell pane" });
  await prompt(t, pane.id);
  return pane.id;
}

/** Where the middle of `text` sits on screen in a pane drawn as DOM rows; the last row that has it. */
async function locate(t, pane, text) {
  return t.until(
    () =>
      t.page.evaluate(
        ([pane, text]) => {
          const rows = [...(document.querySelector(`[data-pane="${pane}"] .xterm-rows`)?.children ?? [])].reverse();
          for (const row of rows) {
            const all = row.textContent.replaceAll("\u00a0", " ");
            const from = all.indexOf(text);
            if (from < 0) continue;
            let at = from + Math.floor(text.length / 2);
            const walker = document.createTreeWalker(row, NodeFilter.SHOW_TEXT);
            for (let n = walker.nextNode(); n; n = walker.nextNode()) {
              if (at < n.length) {
                const r = document.createRange();
                r.setStart(n, at);
                r.setEnd(n, at + 1);
                const b = r.getBoundingClientRect();
                return { x: b.x + b.width / 2, y: b.y + b.height / 2 };
              }
              at -= n.length;
            }
          }
          return null;
        },
        [pane, text],
      ),
    { what: `"${text}" on screen` },
  );
}

async function clickText(t, pane, text) {
  const at = await locate(t, pane, text);
  await t.page.mouse.move(at.x - 2, at.y);
  await t.page.mouse.move(at.x, at.y);
  await t.page.waitForTimeout(200);
  await t.page.mouse.click(at.x, at.y);
}

function png(w, h, [r, g, b]) {
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(w, 0);
  head.writeUInt32BE(h, 4);
  head[8] = 8;
  head[9] = 2;
  const row = Buffer.concat([Buffer.from([0]), Buffer.from(Array.from({ length: w }, () => [r, g, b]).flat())]);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk("IHDR", head), chunk("IDAT", deflateSync(Buffer.concat(Array.from({ length: h }, () => row)))), chunk("IEND", Buffer.alloc(0))]);
}

/** How many pixels of the pane's picture layer are painted, and how many of those are mostly red or mostly blue. */
function picturePixels(t, pane) {
  return t.page.evaluate((pane) => {
    const canvas = document.querySelector(`[data-pane="${pane}"] canvas.xterm-image-layer`);
    if (!canvas || !canvas.width) return { painted: 0, red: 0, blue: 0 };
    const data = canvas.getContext("2d").getImageData(0, 0, canvas.width, canvas.height).data;
    const out = { painted: 0, red: 0, blue: 0 };
    for (let i = 0; i < data.length; i += 4) {
      if (data[i + 3] < 200) continue;
      out.painted++;
      if (data[i] > 180 && data[i + 2] < 90) out.red++;
      if (data[i + 2] > 180 && data[i] < 90) out.blue++;
    }
    return out;
  }, pane);
}

const finder = (t, pane) => t.page.locator(`[data-pane="${pane}"]`).getByRole("search");

async function findCount(t, pane) {
  const status = finder(t, pane).getByRole("status");
  await status.waitFor();
  return (await status.textContent()).trim();
}

async function openTerminal(t, fixture = "shop", options = {}) {
  plainPrompt(t);
  await t.open(t.fixture(fixture, options));
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
  return f;
}

async function reopenTerminal(t, f) {
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
}


const OTHER_TOOL = { model: "opus", hooks: { Stop: [{ hooks: [{ type: "command", command: "echo another-tool-hook >/dev/null" }] }] } };

/** Stands in for an agent CLI: runs the hooks in the Claude Code settings file with the payload each event sends. */
const STUB_AGENT = `import { readFileSync } from "node:fs";
import { spawnSync } from "node:child_process";
import { join } from "node:path";
const PAYLOADS = {
  UserPromptSubmit: { prompt: "Add a dark mode toggle to settings" },
  PermissionRequest: { tool_name: "Bash", tool_input: { command: "git tag v1", description: "Tag the release as v1" } },
  Notification: { message: "Claude needs your permission to use Bash", notification_type: "permission_prompt" },
  PostToolUse: { tool_name: "Bash", tool_input: { command: "ls" } },
  Stop: {},
};
const dir = process.env.CLAUDE_CONFIG_DIR ?? join(process.env.HOME, ".claude");
const settings = JSON.parse(readFileSync(join(dir, "settings.json"), "utf8"));
for (const event of process.argv.slice(2)) {
  const payload = JSON.stringify({ session_id: "stub", cwd: process.cwd(), hook_event_name: event, ...PAYLOADS[event] });
  for (const group of settings.hooks?.[event] ?? []) for (const hook of group.hooks ?? []) {
    // A hook that exits without reading its input closes the pipe early; agent CLIs go on, and so does this.
    const ran = spawnSync("/bin/sh", ["-c", hook.command], { input: payload, stdio: ["pipe", "inherit", "inherit"] });
    if (ran.error && ran.error.code !== "EPIPE") throw ran.error;
    if (ran.status !== 0) throw new Error(\`hook exited with \${ran.status}: \${hook.command}\`);
  }
}
console.log("stub-agent " + process.argv.slice(2).join(" ") + " ok");
`;

async function agentState(t, f) {
  const list = await t.rpc("term_agents.list");
  return list.find((s) => s.feature === f.id)?.state ?? null;
}

export default {
  "Run a command in the feature folder": async (t) => {
    let f;
    await t.step("Open Terminal on a built feature", async () => {
      f = await openTerminal(t);
      await t.see(t.page.getByText("Runs in this feature’s folder."));
    });
    await t.step("Start a shell", async () => {
      await startShell(t);
      await t.see(t.page.locator(".xterm").last());
      await t.until(async () => (await shellPanes(t, f.id)).length > 0, { what: "a shell pane" });
    });
    await t.step("Type echo hello", async () => {
      const [first] = await shellPanes(t, f.id);
      await t.until(async () => /[%$#>] *$/m.test((await t.rpc("term.read", { repo: t.repo, pane: first.id })).text.trimEnd() + " "), { what: "the shell prompt" });
      await typeInTerminal(t, "echo hello-from-e2e; pwd");
      const [pane] = await shellPanes(t, f.id);
      const out = await t.until(async () => {
        const r = await t.rpc("term.read", { repo: t.repo, pane: pane.id });
        return /hello-from-e2e\s*\n/.test(r.text) ? r.text : null;
      }, { what: "the echo in term.read" });
      if (!out.includes("/.threadline/worktrees/FEAT-1")) throw new Error(`pwd isn't the feature folder:\n${out.slice(-300)}`);
      await t.see(t.page.locator(".xterm-rows").getByText("hello-from-e2e").last());
    });
  },
  "Korean text fills its cells": async (t) => {
    let f;
    let a;
    await t.step("Print a Korean line", async () => {
      plainPrompt(t);
      await t.open(t.fixture("pocket"));
      f = await t.feature(SPEC);
      await reopenTerminal(t, f);
      a = await firstShell(t, f);
      await run(t, a, "echo '한글은 두 칸을 채운다 漢字かな wide-ok'", /wide-ok\s*\n/);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("wide-ok").last());
    });
    await t.step("Each wide letter takes two cells with little air between", async () => {
      const gaps = await t.until(async () => {
        const found = await t.page.evaluate((pane) => {
          const rows = document.querySelector(`[data-pane="${pane}"] .xterm-rows`);
          const cell = (rows?.querySelector("div")?.getBoundingClientRect().width ?? 0) / Math.max(1, Number(rows?.closest(".xterm")?.querySelector("textarea")?.getAttribute("aria-colcount") ?? 0));
          const of = (text) => {
            const span = [...(rows?.querySelectorAll("span") ?? [])].reverse().find((s) => s.children.length === 0 && s.textContent.includes(text));
            if (!span) return null;
            const range = document.createRange();
            range.setStart(span.firstChild, span.textContent.indexOf(text));
            range.setEnd(span.firstChild, span.textContent.indexOf(text) + text.length);
            const style = getComputedStyle(span);
            return { advance: range.getBoundingClientRect().width / text.length, spacing: parseFloat(style.letterSpacing) || 0, size: parseFloat(style.fontSize) };
          };
          return { cell, hangul: of("한글은"), cjk: of("漢字") };
        }, a);
        return found.hangul && found.cjk ? found : null;
      }, { what: "the Korean line drawn as rows" });
      for (const [name, g] of Object.entries({ Korean: gaps.hangul, CJK: gaps.cjk })) {
        const air = g.spacing / g.advance;
        if (air > 0.12) throw new Error(`${name} letters leave ${Math.round(air * 100)}% of their two cells empty (${JSON.stringify(g)})`);
        if (g.spacing < -0.5) throw new Error(`${name} letters are wider than two cells and overlap (${JSON.stringify(g)})`);
      }
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("wide-ok").last());
    });
  },
  "See what an agent in the terminal is doing": async (t) => {
    const claudeDir = join(t.home, ".claude");
    const settingsFile = join(claudeDir, "settings.json");
    const stub = join(t.work, "stub-agent.mjs");
    let f;
    await t.step("Open Terminal with Claude Code set up and another tool's hook", async () => {
      mkdirSync(claudeDir, { recursive: true });
      writeFileSync(settingsFile, JSON.stringify(OTHER_TOOL, null, 2) + "\n");
      writeFileSync(stub, STUB_AGENT);
      await t.open(t.fixture("pocket"));
      f = await t.feature(SPEC);
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.getByText(/See when Claude Code in these terminals finish or need you/));
    });
    await t.step("Turn on the hooks", async () => {
      await t.tap(t.page.getByRole("button", { name: "Turn on", exact: true }));
      await t.see(hooksDialog(t).getByText(/agent-hook claude_code/).first());
      if (readFileSync(settingsFile, "utf8").includes("THREADLINE_AGENT_HOOK")) throw new Error("the hooks were written before anyone agreed");
      await agreeToHooks(t);
      await t.until(async () => !(await t.page.getByText(/See when Claude Code/).isVisible()), { what: "the offer to go" });
      const saved = JSON.parse(readFileSync(settingsFile, "utf8"));
      if (saved.model !== "opus" || !JSON.stringify(saved.hooks.Stop).includes("another-tool-hook")) throw new Error(`another tool's settings were lost: ${JSON.stringify(saved)}`);
      if (!JSON.stringify(saved.hooks.UserPromptSubmit ?? "").includes("THREADLINE_AGENT_HOOK")) throw new Error("no Threadline hook in settings.json");
    });
    await t.step("Run an agent that asks for permission", async () => {
      await startShell(t);
      const [pane] = await t.until(async () => {
        const list = await shellPanes(t, f.id);
        return list.length > 0 ? list : null;
      }, { what: "a shell pane" });
      await t.until(async () => /[%$#>] *$/m.test((await t.rpc("term.read", { repo: t.repo, pane: pane.id })).text.trimEnd() + " "), { what: "the shell prompt" });
      await typeInTerminal(t, `node ${stub} UserPromptSubmit PostToolUse PermissionRequest`);
      await t.until(async () => (await agentState(t, f)) === "waiting", { what: "the agent to be waiting as soon as it asks", timeout: 20_000 });
      const asked = (await t.rpc("term_agents.list"))[0];
      await typeInTerminal(t, `node ${stub} Notification`);
      await t.until(async () => (await t.rpc("term.read", { repo: t.repo, pane: pane.id })).text.includes("stub-agent Notification ok"), { what: "the notification Claude Code sends seconds later" });
      const after = (await t.rpc("term_agents.list"))[0];
      if (after.at_ms !== asked.at_ms || after.detail !== "Tag the release as v1") throw new Error(`the late notification counted as a second call: ${JSON.stringify([asked, after])}`);
      await t.see(t.page.getByRole("tab").getByText("Waiting for you"));
      const list = await t.rpc("term_agents.list");
      if (list[0]?.title !== "Add a dark mode toggle to settings") throw new Error(`the last prompt wasn't kept: ${JSON.stringify(list[0])}`);
    });
    await t.step("Split the pane: the status stays with the pane the agent runs in", async () => {
      const [pane] = await shellPanes(t, f.id);
      await t.tap(t.page.getByRole("button", { name: "Split right" }).first());
      const [, other] = await t.until(async () => {
        const list = await shellPanes(t, f.id);
        return list.length === 2 ? list : null;
      }, { what: "two panes" });
      await t.see(t.page.locator(`[data-pane="${pane.id}"]`).getByText("Waiting for you"));
      await t.see(t.page.locator(`[data-pane="${other.id}"] .xterm`));
      if (await t.page.locator(`[data-pane="${other.id}"]`).getByText("Waiting for you").count()) throw new Error("the plain shell shows the agent's status too");
      await t.see(t.page.getByRole("tab").getByText("Waiting for you"));
      await t.tap(t.page.locator(`[data-pane="${other.id}"]`).getByRole("button", { name: "Close pane" }));
      await t.until(async () => (await shellPanes(t, f.id)).length === 1, { what: "one pane again" });
    });
    await t.step("All work and the sidebar show it waiting", async () => {
      await t.tap(t.page.getByRole("button", { name: /^All work/ }).first());
      await t.see(t.page.getByText("Tag the release as v1"));
      await t.see(t.page.getByRole("button", { name: /1 waiting in terminals/ }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(t.page.getByText("Tag the release as v1"));
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.getByRole("tab").getByText("Waiting for you"));
    });
    await t.step("It finishes", async () => {
      await typeInTerminal(t, `node ${stub} PostToolUse Stop`);
      await t.until(async () => (await agentState(t, f)) === "done", { what: "the agent to be done", timeout: 20_000 });
      await t.see(t.page.getByRole("tab").getByText("Done"));
      await t.theme("light");
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.getByRole("tab").getByText("Done"));
    });
    await t.step("Remove the hooks in Settings", async () => {
      await t.nav("Settings", "Agents outside Threadline");
      const section = t.page.getByRole("region", { name: "Agent hooks" });
      await section.scrollIntoViewIfNeeded();
      await t.see(section.getByText("On", { exact: true }).first());
      await t.tap(section.getByRole("button", { name: "Remove" }).first());
      await t.until(async () => !readFileSync(settingsFile, "utf8").includes("THREADLINE_AGENT_HOOK"), { what: "Threadline's hooks to go" });
      const left = JSON.parse(readFileSync(settingsFile, "utf8"));
      if (JSON.stringify(left) !== JSON.stringify(OTHER_TOOL)) throw new Error(`settings.json isn't back to how it was: ${JSON.stringify(left)}`);
      await t.see(section.getByRole("button", { name: "Turn on" }).first());
    });
  },
  "Codex runs the hooks once you trust them in one click": async (t) => {
    const codexDir = join(t.home, ".codex");
    const hooksFile = join(codexDir, "hooks.json");
    const config = join(codexDir, "config.toml");
    const waiting = () => t.page.getByText(/Codex has Threadline’s hooks but won’t run them until it trusts them/);
    const section = () => t.page.getByRole("region", { name: "Agent hooks" });
    const trusted = () => (existsSync(config) ? [...readFileSync(config, "utf8").matchAll(/^\[hooks\.state\."(.+)"\]$/gm)].map((m) => m[1].slice(hooksFile.length + 1)) : []);
    const status = async () => (await t.rpc("agent_hooks.status")).agents.find((a) => a.agent === "codex");
    let installed;
    let f;
    await t.step("Codex with another tool's hook, and Threadline's hooks as an earlier version left them", async () => {
      mkdirSync(codexDir, { recursive: true });
      const plan = await t.rpc("agent_hooks.plan", { agents: ["codex"] });
      const hooks = structuredClone(OTHER_TOOL.hooks);
      for (const h of plan.files[0].hooks) (hooks[h.event] ??= []).push({ hooks: [{ type: "command", command: h.command, timeout: 5 }] });
      installed = JSON.stringify({ ...OTHER_TOOL, hooks }, null, 2) + "\n";
      writeFileSync(hooksFile, installed);
      const now = await status();
      if (!now.installed || !now.untrusted) throw new Error(`hooks Codex won't run should be known as such: ${JSON.stringify(now)}`);
      await t.open(t.fixture("pocket"));
      f = await t.feature(SPEC);
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(waiting());
      if (await t.page.getByText(/See when Codex in these terminals/).isVisible()) throw new Error("hooks that are in were offered again instead of the trust step");
    });
    await t.step("Trust in Codex", async () => {
      await t.tap(t.page.getByRole("button", { name: "Trust in Codex" }));
      await t.until(async () => !(await waiting().isVisible()), { what: "the card to go" });
      const keys = trusted().sort();
      if (keys.join() !== "permission_request:0:0,post_tool_use:0:0,stop:1:0,user_prompt_submit:0:0") throw new Error(`Codex was told to trust ${keys.join()}`);
      if (readFileSync(hooksFile, "utf8") !== installed) throw new Error("trusting changed hooks.json");
      const asked = t.calls("codex").filter((c) => c.method === "config/batchWrite");
      if (asked.length !== 1 || asked[0].keys.some((k) => k.endsWith(":stop:0:0"))) throw new Error(`the other tool's hook was trusted on its behalf: ${JSON.stringify(asked)}`);
      if ((await status()).untrusted) throw new Error("still waiting for trust");
    });
    await t.step("Settings says the same, in dark", async () => {
      rmSync(config, { force: true });
      await t.theme("dark");
      await t.nav("Settings", "Agents outside Threadline");
      await section().scrollIntoViewIfNeeded();
      await t.see(section().getByText(/Codex won’t run these until it trusts them, so nothing reports yet.*choose “Trust all and continue”/));
      if (await section().getByText("On", { exact: true }).isVisible()) throw new Error("hooks Codex won't run are shown as on");
    });
    await t.step("When Codex doesn't take it, the card says what to do instead", async () => {
      writeFileSync(join(t.fakeDir, "codex-refuses-trust"), "");
      await t.tap(section().getByRole("button", { name: "Trust in Codex" }));
      await t.see(section().getByText(/Codex still doesn't trust 4 of Threadline's hooks\. Start codex and choose “Trust all and continue”/));
      await t.see(section().getByRole("button", { name: "Trust in Codex" }));
      rmSync(join(t.fakeDir, "codex-refuses-trust"));
    });
    await t.step("Trust from Settings", async () => {
      await t.tap(section().getByRole("button", { name: "Trust in Codex" }));
      await t.see(section().getByText("On", { exact: true }));
      if (trusted().length !== 4) throw new Error(`trusted: ${trusted().join()}`);
    });
    await t.step("Turning the hooks on says Codex is asked to trust them, and asks it", async () => {
      await t.theme("light");
      await t.nav("Settings", "Agents outside Threadline");
      await section().scrollIntoViewIfNeeded();
      await t.tap(section().getByRole("button", { name: "Remove" }).last());
      await t.until(() => !readFileSync(hooksFile, "utf8").includes("THREADLINE_AGENT_HOOK"), { what: "Threadline's hooks to go" });
      rmSync(config, { force: true });
      writeFileSync(hooksFile, JSON.stringify({ ...OTHER_TOOL, hooks: { ...OTHER_TOOL.hooks, Stop: [...OTHER_TOOL.hooks.Stop, { hooks: [{ type: "command", command: "echo a-second-tool" }] }] } }, null, 2) + "\n");
      await t.tap(section().getByRole("button", { name: "Turn on" }).last());
      await t.see(hooksDialog(t).getByText(/Codex runs a hook only once it trusts it, so Threadline also asks Codex to trust these hooks, and no others/));
      if (existsSync(config)) throw new Error("Codex was asked before anyone agreed");
      await agreeToHooks(t);
      await t.see(section().getByText("On", { exact: true }));
      const keys = trusted().sort();
      if (keys.join() !== "permission_request:0:0,post_tool_use:0:0,stop:2:0,user_prompt_submit:0:0") throw new Error(`Codex was told to trust ${keys.join()}`);
    });
    await t.step("Korean", async () => {
      rmSync(config, { force: true });
      await t.lang("ko");
      await t.nav("설정", "Threadline 밖의 에이전트");
      const ko = t.page.getByRole("region", { name: "에이전트 훅" });
      await ko.scrollIntoViewIfNeeded();
      await t.see(ko.getByRole("button", { name: "Codex에서 신뢰" }));
      await t.see(ko.getByText(/Codex가 이 훅을 신뢰하기 전에는 실행하지 않아서/));
    });
  },
  "Split and add a tab": async (t) => {
    let f;
    await t.step("Open Terminal on a built feature", async () => {
      f = await openTerminal(t);
      await startShell(t);
      await t.until(async () => (await shellPanes(t, f.id)).length === 1, { what: "one shell" });
    });
    await t.step("Split right", async () => {
      await t.tap(t.page.getByRole("button", { name: "Split right" }).first());
      await t.until(async () => (await shellPanes(t, f.id)).length === 2, { what: "two shells" });
    });
    await t.step("New terminal tab", async () => {
      await t.tap(t.page.getByRole("button", { name: "New terminal tab" }).first());
      await t.until(async () => (await shellPanes(t, f.id)).length === 3, { what: "three shells" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.see(t.page.locator(".xterm").last());
    });
  },
  "Zoom rename and move between panes": async (t) => {
    let f;
    let a;
    let b;
    await t.step("Open Terminal and split right with ⌘D", async () => {
      f = await openTerminal(t);
      a = await firstShell(t, f);
      await t.page.locator(`[data-pane="${a}"] .xterm`).click();
      await t.page.keyboard.press("Meta+d");
      [, b] = await t.until(async () => {
        const list = await shellPanes(t, f.id);
        return list.length === 2 ? list.map((p) => p.id) : null;
      }, { what: "two shells" });
      await prompt(t, b);
      if ((await layoutOf(t, f.id)).tabs[0].focus !== b) throw new Error("the new pane isn't focused");
    });
    await t.step("Focus the left pane with ⌘⌥←", async () => {
      await t.page.keyboard.press("Meta+Alt+ArrowLeft");
      await t.until(async () => (await layoutOf(t, f.id)).tabs[0].focus === a, { what: "focus on the left pane" });
      await t.until(() => t.page.evaluate((pane) => document.activeElement?.closest("[data-pane]")?.getAttribute("data-pane") === pane, a), { what: "the keyboard to be in the left pane" });
      await t.page.keyboard.type("echo left-pane-typed");
      await t.page.keyboard.press("Enter");
      await t.until(async () => /left-pane-typed\s*\n/.test(await read(t, a)), { what: "typing to land in the left pane" });
      if ((await read(t, b)).includes("left-pane-typed")) throw new Error("typing went to the right pane too");
    });
    await t.step("Name the pane", async () => {
      await t.page.locator(`[data-pane="${a}"]`).getByTitle(/Double-click to rename/).dblclick();
      const name = t.page.getByRole("textbox", { name: "Pane name" });
      await name.fill("dev server");
      await name.press("Enter");
      await t.until(async () => (await layoutOf(t, f.id)).tabs[0].root.a?.pane?.title === "dev server", { what: "the name in the saved layout" });
      await t.see(t.page.locator(`[data-pane="${a}"]`).getByText("dev server", { exact: true }));
    });
    await t.step("Drag the divider", async () => {
      const handle = t.page.getByRole("separator", { name: "Drag to resize" });
      const box = await handle.boundingBox();
      await t.page.mouse.move(box.x + box.width / 2, box.y + box.height / 2);
      await t.page.mouse.down();
      await t.page.mouse.move(box.x - 140, box.y + box.height / 2, { steps: 6 });
      await t.page.mouse.up();
      const ratio = await t.until(async () => {
        const r = (await layoutOf(t, f.id)).tabs[0].root.ratio;
        return r < 0.45 ? r : null;
      }, { what: "a smaller left pane in the saved layout" });
      if (ratio < 0.15) throw new Error(`the ratio went past its limit: ${ratio}`);
    });
    await t.step("Zoom the pane", async () => {
      await t.tap(t.page.locator(`[data-pane="${a}"]`).getByRole("button", { name: /Zoom pane/ }));
      await t.until(async () => (await layoutOf(t, f.id)).tabs[0].zoom === a, { what: "the zoom in the saved layout" });
      await t.until(async () => !(await t.page.locator(`[data-pane="${b}"]`).isVisible()), { what: "the other pane to hide" });
      const wide = await t.page.locator(`[data-pane="${a}"]`).boundingBox();
      const stage = await t.page.getByRole("tabpanel").locator("[data-zoomed]").boundingBox();
      if (wide.width < stage.width - 12) throw new Error(`the zoomed pane is ${wide.width}px of ${stage.width}px`);
    });
    await t.step("Dark mode keeps the zoom and the name", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.see(t.page.locator(`[data-pane="${a}"]`).getByText("dev server", { exact: true }));
      if (await t.page.locator(`[data-pane="${b}"]`).isVisible()) throw new Error("the zoom was lost on reload");
    });
    await t.step("Show all panes with ⇧⌘↵ then close one with ⇧⌘W", async () => {
      await t.page.locator(`[data-pane="${a}"] .xterm`).click();
      await t.page.keyboard.press("Meta+Shift+Enter");
      await t.see(t.page.locator(`[data-pane="${b}"]`));
      await t.until(async () => !(await layoutOf(t, f.id)).tabs[0].zoom, { what: "the zoom to end" });
      await t.page.locator(`[data-pane="${b}"] .xterm`).click();
      await t.page.keyboard.press("Meta+Shift+w");
      await t.until(async () => (await shellPanes(t, f.id)).length === 1, { what: "one shell left" });
    });
  },
  "Find in the output and get it back after a restart": async (t) => {
    let f;
    let a;
    await t.step("Print some lines in two panes", async () => {
      f = await openTerminal(t);
      a = await firstShell(t, f);
      await run(t, a, 'for i in 1 2 3; do echo "needle-$i"; done; echo "Needle-BIG"', /Needle-BIG\s*\n/);
      await t.tap(t.page.locator(`[data-pane="${a}"]`).getByRole("button", { name: /Split down/ }));
      await t.until(async () => (await shellPanes(t, f.id)).length === 2, { what: "two shells" });
    });
    await t.step("⌘F finds every match", async () => {
      await t.page.locator(`[data-pane="${a}"] .xterm`).click();
      await t.page.keyboard.press("Meta+f");
      await finder(t, a).getByRole("textbox", { name: "Find in output" }).fill("needle-");
      const all = await t.until(async () => {
        const c = await findCount(t, a);
        return /of 6$/.test(c) ? c : null;
      }, { what: "6 matches without case" });
      if (!/^\d of 6$/.test(all)) throw new Error(`count reads ${all}`);
    });
    await t.step("Match case then a regular expression", async () => {
      const search = finder(t, a);
      await t.tap(search.getByRole("button", { name: "Match case" }));
      await t.tap(search.getByRole("button", { name: "Next match" }));
      await t.until(async () => /of 4$/.test(await findCount(t, a)), { what: "4 matches with case" });
      await t.tap(search.getByRole("button", { name: "Regular expression" }));
      await finder(t, a).getByRole("textbox", { name: "Find in output" }).fill("needle-\\d$");
      await t.until(async () => /of 3$/.test(await findCount(t, a)), { what: "3 matches of the pattern" });
      const before = await findCount(t, a);
      await t.tap(search.getByRole("button", { name: "Previous match" }));
      await t.until(async () => (await findCount(t, a)) !== before, { what: "the previous match" });
      await finder(t, a).getByRole("textbox", { name: "Find in output" }).fill("needle-(");
      await t.until(async () => (await findCount(t, a)) === "Not a valid pattern", { what: "the pattern to be refused" });
      await finder(t, a).getByRole("textbox", { name: "Find in output" }).fill("needle-[12]$");
      await t.until(async () => /of 2$/.test(await findCount(t, a)), { what: "2 matches of the second pattern" });
    });
    await t.step("Quit and reopen the background service", async () => {
      await t.restartDaemon();
      await reopenTerminal(t, f);
      const layout = await layoutOf(t, f.id);
      if (panes(layout).length !== 2 || layout.tabs.length !== 1) throw new Error(`the layout came back as ${JSON.stringify(layout)}`);
      await t.until(async () => (await t.page.locator(".xterm").count()) === 2, { what: "both panes back" });
    });
    await t.step("The earlier output is above the new shell", async () => {
      await prompt(t, a);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("Restored from before restart"));
      await t.page.locator(`[data-pane="${a}"] .xterm`).click();
      await t.page.keyboard.press("Meta+f");
      await finder(t, a).getByRole("textbox", { name: "Find in output" }).fill("needle-3");
      await t.until(async () => /^1 of 1$/.test(await findCount(t, a)), { what: "needle-3 in the restored output" });
      if ((await read(t, a)).includes("needle-3")) throw new Error("the new shell replayed old output as its own");
      await finder(t, a).getByRole("textbox", { name: "Find in output" }).press("Escape");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("Restored from before restart"));
    });
  },
  "Run a saved command and the repository scripts": async (t) => {
    let f;
    let a;
    const menu = () => t.page.getByRole("dialog", { name: "Commands" });
    await t.step("Open Commands on a repository with scripts", async () => {
      f = await openTerminal(t, "shop", { files: { Makefile: "build: deps\n\tnode server.mjs\ndeps:\n\ttrue\n", justfile: "fmt:\n    true\n_hidden:\n    true\n" } });
      a = await firstShell(t, f);
      await t.tap(t.page.getByRole("button", { name: "Commands" }));
      await t.see(menu().getByRole("region", { name: "package.json" }).getByText("npm run test"));
      await t.see(menu().getByRole("region", { name: "Makefile" }).getByText("make build"));
      await t.see(menu().getByRole("region", { name: "justfile" }).getByText("just fmt"));
      if (await menu().getByText("_hidden").count()) throw new Error("a private recipe is offered");
    });
    await t.step("Save a command with variables", async () => {
      await menu().getByRole("textbox", { name: "Name" }).fill("Where am I");
      await menu().getByRole("textbox", { name: "Command" }).fill("echo quick-{feature}-on-{branch}");
      await t.tap(menu().getByRole("button", { name: "Save", exact: true }));
      await t.see(menu().getByRole("region", { name: "Saved for this repository" }).getByText("echo quick-FEAT-1-on-thread/feat-1-"));
    });
    await t.step("Run it in the focused pane", async () => {
      await t.tap(menu().getByRole("button", { name: /^Where am I/ }));
      await t.until(async () => /quick-FEAT-1-on-thread\/feat-1-[\w-]+\s*\n/.test(await read(t, a)), { what: "the command's output" });
    });
    await t.step("Run it in a new pane", async () => {
      await t.tap(t.page.getByRole("button", { name: "Commands" }));
      await t.tap(menu().getByRole("button", { name: "Run in a new pane: Where am I" }));
      const [, b] = await t.until(async () => {
        const list = await shellPanes(t, f.id);
        return list.length === 2 ? list.map((p) => p.id) : null;
      }, { what: "a second pane" });
      await t.until(async () => /quick-FEAT-1-on-thread\/feat-1-[\w-]+\s*\n/.test(await read(t, b)), { what: "the command's output in the new pane" });
    });
    await t.step("⌘K offers it from the chat", async () => {
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await t.composer().click();
      await t.page.keyboard.press("ControlOrMeta+k");
      await t.page.getByPlaceholder(/Search|Jump|Type/).first().fill("Run in terminal: Where");
      await t.see(t.page.getByText("Run in terminal: Where am I"));
      const before = ((await read(t, a)).match(/quick-FEAT-1-on-thread\/feat-1-[\w-]+\s*\n/g) ?? []).length;
      await t.page.keyboard.press("Enter");
      await t.see(t.page.locator(".xterm").first());
      await t.until(async () => {
        const list = await shellPanes(t, f.id);
        const texts = await Promise.all(list.map((p) => read(t, p.id)));
        return texts.join("\n").match(/quick-FEAT-1-on-thread\/feat-1-[\w-]+\s*\n/g).length > before + 1;
      }, { what: "the command to run again from ⌘K" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.tap(t.page.getByRole("button", { name: "Commands" }));
      await t.see(menu().getByText("Where am I"));
    });
    await t.step("A repository with no scripts says so", async () => {
      await t.theme("light");
      await t.open(t.fixture("pocket"));
      const p = await t.feature(SPEC);
      await reopenTerminal(t, p);
      await t.tap(t.page.getByRole("button", { name: "Commands" }));
      await t.see(menu().getByText("Nothing saved yet, and this folder declares no scripts."));
      if (await menu().getByText("Where am I").count()) throw new Error("a command saved for another repository is offered");
    });
  },
  "Open a path and an address from the output": async (t) => {
    let f;
    let a;
    let server;
    let port;
    await t.step("Print a path, a local address and an outside one", async () => {
      server = createServer((_req, res) => res.writeHead(200, { "content-type": "text/html" }).end("<!doctype html><title>Pocket dev</title><h1>Pocket dev server</h1>"));
      await new Promise((r) => server.listen(0, "127.0.0.1", r));
      port = server.address().port;
      f = await openTerminal(t, "pocket");
      a = await firstShell(t, f);
      await run(t, a, `echo "TypeError at mobile/src/app/budget.tsx:3:7"; echo "ready on http://127.0.0.1:${port}/ docs https://example.com/guide"`, /example\.com\/guide\s*\n/);
    });
    await t.step("Send a selection to the chat", async () => {
      const at = await locate(t, a, "TypeError");
      await t.page.mouse.dblclick(at.x, at.y);
      await t.tap(t.page.locator(`[data-pane="${a}"]`).getByRole("button", { name: /Send selection to chat/ }));
      await t.until(async () => (await t.composer().inputValue()).includes("TypeError"), { what: "the selection in the composer" });
      if (!(await t.composer().inputValue()).startsWith("```")) throw new Error("the selection isn't fenced");
      await t.composer().fill("");
    });
    await t.step("Click the path: Files opens it at the line", async () => {
      await clickText(t, a, "mobile/src/app/budget.tsx:3:7");
      await t.see(t.page.getByRole("button", { name: "Files", exact: true, pressed: true }));
      await t.see(t.page.getByRole("tab", { name: /budget\.tsx/ }).or(t.page.getByText("budget.tsx").first()));
      await t.see(t.page.locator(".cm-content").first());
      const files = await t.page.evaluate(() => JSON.parse(localStorage.getItem("threadline.files")).state.byFeature);
      const mine = Object.values(files).find((x) => x.active === "mobile/src/app/budget.tsx");
      if (!mine) throw new Error(`Files didn't open the path: ${JSON.stringify(files)}`);
    });
    await t.step("Click the outside address: it opens in your browser", async () => {
      await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
      await clickText(t, a, "https://example.com/guide");
      await t.until(async () => JSON.stringify(await t.page.evaluate(() => window.__tl.opened)).includes("https://example.com/guide"), { what: "the system browser to be asked" });
      await t.see(t.page.getByRole("button", { name: "Terminal", exact: true, pressed: true }));
    });
    await t.step("Click the local address: the Browser pane opens it", async () => {
      await clickText(t, a, `http://127.0.0.1:${port}/`);
      await t.see(t.page.getByRole("button", { name: "Browser", pressed: true }));
      await t.until(async () => (await t.rpc("agent_browser.get", { repo: t.repo, id: f.id })).url.includes(`127.0.0.1:${port}`), { what: "the browser on the dev server", timeout: 30_000 });
      await t.until(async () => (await t.rpc("agent_browser.get", { repo: t.repo, id: f.id })).title === "Pocket dev", { what: "the page's title" });
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText(`http://127.0.0.1:${port}/`));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("TypeError at").last());
      await t.rpc("agent_browser.run", { repo: t.repo, id: f.id, cmd: { cmd: "close" }, you: true }).catch(() => undefined);
      server.close();
    });
  },
  "Draw with the GPU and show pictures": async (t) => {
    let f;
    let a;
    let renderer;
    await t.step("Turn GPU drawing on", async () => {
      plainPrompt(t);
      await t.open(t.fixture("pocket"));
      f = await t.feature(SPEC);
      await t.page.evaluate(() => localStorage.setItem("threadline.termGpu", "on"));
      await reopenTerminal(t, f);
      a = await firstShell(t, f);
      await run(t, a, "echo gpu-line-ok", /gpu-line-ok\s*\n/);
      renderer = await t.page.locator(`[data-pane="${a}"] [data-renderer]`).getAttribute("data-renderer");
      if (renderer === "webgl") {
        if ((await t.page.locator(`[data-pane="${a}"] .xterm-screen canvas`).count()) === 0) throw new Error("no canvas though the pane says it draws with WebGL");
      } else {
        console.log("       this browser has no WebGL: the pane fell back to DOM rows by itself");
        await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("gpu-line-ok").last());
      }
    });
    await t.step("Lose the GPU context: the pane keeps working", async () => {
      if (renderer === "webgl") {
        const lost = await t.page.evaluate((pane) => {
          for (const c of document.querySelectorAll(`[data-pane="${pane}"] .xterm-screen canvas`)) {
            const gl = c.getContext("webgl2");
            const ext = gl?.getExtension("WEBGL_lose_context");
            if (ext) {
              ext.loseContext();
              return true;
            }
          }
          return false;
        }, a);
        if (!lost) throw new Error("couldn't find the WebGL canvas to lose its context");
        await t.until(async () => (await t.page.locator(`[data-pane="${a}"] [data-renderer]`).getAttribute("data-renderer")) === "dom", { what: "the fallback to DOM rows" });
      }
      await run(t, a, "echo after-fallback-ok", /after-fallback-ok\s*\n/);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm-rows`).getByText("after-fallback-ok").last());
    });
    await t.step("An inline picture (iTerm2 protocol)", async () => {
      const file = join(t.work, "red.seq");
      const red = png(24, 10, [230, 30, 30]);
      writeFileSync(file, `\x1b]1337;File=inline=1;size=${red.length};width=12;height=5;preserveAspectRatio=0:${red.toString("base64")}\x07\n`);
      await run(t, a, `cat ${file}; echo picture-one-done`, /picture-one-done\s*\n/);
      const px = await t.until(async () => {
        const p = await picturePixels(t, a);
        return p.red > 400 ? p : null;
      }, { what: "red pixels from the inline picture" });
      if (px.red < px.painted * 0.9) throw new Error(`the picture isn't the red one: ${JSON.stringify(px)}`);
    });
    await t.step("A sixel picture", async () => {
      const file = join(t.work, "blue.seq");
      const band = "#1" + "~".repeat(60) + "-";
      writeFileSync(file, `\x1bPq"1;1;60;24#1;2;10;10;95${band.repeat(4)}\x1b\\\n`);
      await run(t, a, `clear; cat ${file}; echo picture-two-done`, /picture-two-done\s*\n/);
      await t.until(async () => (await picturePixels(t, a)).blue > 400, { what: "blue pixels from the sixel picture" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.see(t.page.locator(`[data-pane="${a}"] .xterm`));
    });
    await t.step("Settings keeps the choice", async () => {
      await t.nav("Settings", "Appearance");
      const draw = t.page.getByRole("radiogroup", { name: "Terminal drawing" });
      await draw.scrollIntoViewIfNeeded();
      await t.see(draw.getByRole("radio", { name: "GPU", checked: true }));
      await t.tap(draw.getByRole("radio", { name: "Standard" }));
      if ((await t.page.evaluate(() => localStorage.getItem("threadline.termGpu"))) !== "off") throw new Error("the choice wasn't kept");
    });
  },
  "A sleeping agent terminal wakes for a message": async (t) => {
    let f;
    let pane;
    await t.step("Claude Code runs in a terminal of the sparse app", async () => {
      f = await openTerminal(t, "pocket");
      mkdirSync(t.fakeDir, { recursive: true });
      writeFileSync(join(t.fakeDir, "interactive"), "");
      pane = JSON.parse((await tl(t, f.id, ["terminal", "create", "--agent", "claude", "--title", "claude", "--json"])).out).result.pane;
      await t.see(t.page.getByRole("tab").getByText("claude"));
      await t.until(async () => (await read(t, pane).catch(() => "")).includes("claude stand-in ready"), { what: "the agent to start", timeout: 20_000 });
    });
    await t.step("It is put to sleep and gives its memory back", async () => {
      await t.rpc("resources.stop", { repo: t.repo, id: `pane:${pane}` });
      await t.until(async () => (await t.rpc("resources.get", {})).items.some((i) => i.id === `pane:${pane}` && i.state === "asleep"), { what: "the terminal to be asleep" });
      const r = await tl(t, f.id, ["terminal", "read", pane], { fails: true });
      if (r.code === 0) throw new Error(`a sleeping terminal still reads: ${r.out}`);
    });
    await t.step("An agent sends it a message: it wakes, resumes and gets it", async () => {
      const sent = await tl(t, f.id, ["terminal", "send", pane, "Run the tests again"]);
      if (!sent.out.includes("Woke the terminal and sent.")) throw new Error(`send printed:\n${sent.out}`);
      const waited = await tl(t, f.id, ["terminal", "wait", pane, "--text", "claude heard: Run the tests again", "--timeout", "20"]);
      if (!waited.out.includes("claude heard: Run the tests again")) throw new Error(`wait printed:\n${waited.out}`);
      if ((await t.rpc("resources.get", {})).items.some((i) => i.id === `pane:${pane}` && i.state === "asleep")) throw new Error("still listed as asleep");
      const heard = t.calls("claude").filter((c) => c.interactive);
      if (heard.filter((c) => c.args).length !== 2) throw new Error(`the agent should have started twice: ${JSON.stringify(heard)}`);
    });
    await t.step("The pane shows the woken session", async () => {
      await reopenTerminal(t, f);
      await t.see(t.page.locator(".xterm-rows").getByText("claude heard: Run the tests again").last(), 20_000);
    });
  },
  "An agent reads and drives the terminals": async (t) => {
    let f;
    let pane;
    let second;
    let end;
    await t.step("An agent opens a terminal while the window shows the feature", async () => {
      f = await openTerminal(t, "pocket");
      const made = await tl(t, f.id, ["terminal", "create", "--title", "agent shell", "--json"]);
      pane = JSON.parse(made.out).result.pane;
      await t.see(t.page.getByRole("tab").getByText("agent shell"));
      await prompt(t, pane);
    });
    await t.step("It sends a command and waits for the output", async () => {
      const sent = JSON.parse((await tl(t, f.id, ["terminal", "send", pane, "echo from-agent-$((6*7))", "--json"])).out).result;
      end = sent.end;
      if (!(end > 0)) throw new Error(`send didn't say where the output stood: ${JSON.stringify(sent)}`);
      const waited = await tl(t, f.id, ["terminal", "wait", pane, "--after", String(end), "--text", "from-agent-42", "--timeout", "20", "--json"]);
      const w = JSON.parse(waited.out).result;
      if (w.reason !== "text" || !w.text.includes("from-agent-42")) throw new Error(`wait answered ${waited.out}`);
      await t.see(t.page.locator(".xterm-rows").getByText("from-agent-42").last());
    });
    await t.step("It reads the tail and only what came after", async () => {
      const all = await tl(t, f.id, ["terminal", "read", pane, "--lines", "3"]);
      if (!all.out.includes("from-agent-42")) throw new Error(`read printed:\n${all.out}`);
      const later = JSON.parse((await tl(t, f.id, ["terminal", "read", pane, "--after", String(end + 100000), "--json"])).out).result;
      if (later.text !== "") throw new Error(`read past the end returned ${JSON.stringify(later.text)}`);
    });
    await t.step("Waiting on a shell that keeps running times out", async () => {
      const r = await tl(t, f.id, ["terminal", "wait", pane, "--text", "never-printed", "--timeout", "1"], { fails: true });
      if (r.code !== 124) throw new Error(`exit code ${r.code}, expected 124`);
    });
    await t.step("It splits the pane and the window follows", async () => {
      second = JSON.parse((await tl(t, f.id, ["terminal", "split", pane, "down", "--json"])).out).result.pane;
      await t.until(async () => (await t.page.locator(".xterm").count()) === 2, { what: "the split in the window" });
      const list = (await tl(t, f.id, ["terminal", "list"])).out;
      if (!list.includes(pane) || !list.includes(second) || !list.includes("agent shell")) throw new Error(`list printed:\n${list}`);
    });
    await t.step("Over MCP: list, send, wait, and close only with confirm", async () => {
      const c = await mcp(t);
      const listed = await c.tool("terminal_list", { repo: t.repo, id: f.id });
      if (listed.structuredContent.panes.length !== 2) throw new Error(`terminal_list: ${JSON.stringify(listed.structuredContent)}`);
      const sent = await c.tool("terminal_send", { repo: t.repo, pane: second, text: "echo mcp-$((40+2)); exit 3" });
      const waited = await c.tool("terminal_wait", { repo: t.repo, pane: second, after: sent.structuredContent.end, exit: true, timeout_seconds: 20 });
      if (waited.structuredContent.reason !== "exit" || waited.structuredContent.exit_code !== 3 || !waited.structuredContent.text.includes("mcp-42")) throw new Error(`terminal_wait: ${JSON.stringify(waited.structuredContent)}`);
      const refused = await c.tool("terminal_close", { repo: t.repo, id: f.id, pane: second }, { fails: true });
      if (refused.structuredContent?.error?.code !== "needs_confirm") throw new Error(`close without confirm: ${JSON.stringify(refused.structuredContent)}`);
      await c.tool("terminal_close", { repo: t.repo, id: f.id, pane: second, confirm: true });
      c.close();
      await t.until(async () => (await t.page.locator(".xterm").count()) === 1, { what: "the closed pane to leave the window" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await reopenTerminal(t, f);
      await t.see(t.page.getByRole("tab").getByText("agent shell"));
    });
  },
};
