import { snap } from "../lib/showcase.mjs";

const pill = (t) => t.page.getByTitle("What Threadline is using. Open Resources.").first();

// why: the pill and the per-feature list read this machine's processes, which the service measures only on macOS.
export const macOnly = ["Open Resources from the sidebar pill", "A working agent is listed by feature"];

export default {
  "Open Resources from the sidebar pill": async (t) => {
    await t.open(t.fixture());
    await t.step("The sidebar status shows CPU and memory", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /ready$/ }));
      await t.see(pill(t), 15_000);
      const text = await pill(t).innerText();
      if (!/CPU|Memory|memory/.test(text) || !/\d+(\.\d+)? (KB|MB|GB)/.test(text)) throw new Error(`pill says "${text}"`);
    });
    await t.step("In Korean the CPU figure stays on one line", async () => {
      await t.lang("ko");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /준비됐어요$/ }));
      const cpu = t.page.getByRole("dialog", { name: "상태" }).getByText(/^CPU \d+(\.\d+)?%$/);
      await t.see(cpu, 15_000);
      const lines = await cpu.evaluate((el) => el.getClientRects().length);
      if (lines !== 1) throw new Error(`the CPU figure wraps over ${lines} lines`);
      await t.lang("en");
      await t.tap(t.page.locator("aside").getByRole("button", { name: /ready$/ }));
    });
    await t.step("Click it", async () => {
      await t.tap(pill(t));
      await t.see(t.page.getByRole("heading", { name: "Resources" }).first());
    });
    await t.step("This Mac and the background service are measured", async () => {
      await t.see("This Mac");
      await t.see("Background service");
      await t.until(async () => !(await t.page.getByText("Measuring…").first().isVisible()), { what: "the first measurement" });
      await t.see("Only the background service is running. Agent runs, terminals and previews show here while they run.");
    });
    await t.step("Resources in dark", async () => {
      await t.theme("dark");
      await t.see("Background service");
    });
  },

  "A working agent is listed by feature": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("Start a slow agent run", async () => {
      t.scenario([{ mode: "edit", sleep_ms: 20_000, text: "Slow work done." }]);
      f = await t.feature("Show the cart count in the header", { build: false });
      await t.rpc("message.send", { repo: t.repo, id: f.id, text: "Build it", agent: null, allow_commands: null, attachments: [] });
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).last_run?.running, { what: "the run to start" });
    });
    await t.step("Resources lists it as Working", async () => {
      await t.tap(t.page.locator("aside").getByRole("button", { name: /ready$/ }));
      await t.tap(pill(t));
      await t.see(t.page.getByText(`${f.id}`).first(), 15_000);
      await t.see(t.page.getByText("Working").first());
      await t.see(t.page.getByText(/1 agent working/).first());
    });
    await t.step("Resources in Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByText("작업 중").first(), 15_000);
    });
    await t.step("Stop ends the run", async () => {
      await t.lang("en");
      await t.tap(t.page.getByRole("button", { name: "Stop" }).first());
      await t.idle(f.id, 15_000);
      await t.see("Only the background service is running. Agent runs, terminals and previews show here while they run.", 15_000);
    });
  },

  "The sidebar names the agents it found": async (t) => {
    await t.open(t.fixture());
    await t.step("Claude Code and Codex are ready", async () => {
      const row = t.page.locator("aside").getByRole("button", { name: "2 agents ready", exact: true });
      await t.see(row, 15_000);
      await t.tap(row);
      await t.see(t.page.getByRole("dialog", { name: "Status" }).getByText("Claude Code · Codex ready"));
      await t.page.keyboard.press("Escape");
      await t.until(async () => (await t.page.getByRole("dialog", { name: "Status" }).count()) === 0, { what: "the details to close" });
    });
    await t.step("Still ready after a reload, never “No agent found” on the way", async () => {
      await t.page.reload();
      const seen = [];
      const end = Date.now() + 8000;
      while (Date.now() < end) {
        const footer = await t.page.getByText(/ready$|No agent found|Starting background service/).first().innerText().catch(() => "");
        if (footer && !seen.includes(footer)) seen.push(footer);
        if (footer.endsWith("ready")) break;
        await new Promise((r) => setTimeout(r, 50));
      }
      if (seen.includes("No agent found")) throw new Error(`the footer said: ${seen.join(" → ")}`);
      if (!seen.at(-1)?.endsWith("ready")) throw new Error(`never ready: ${seen.join(" → ")}`);
    });
  },
  "Memory warning names the Mac": async (t) => {
    let idle = 0;
    await t.page.route("**/__tl/rpc", async (route) => {
      const body = route.request().postDataJSON();
      const res = await route.fetch();
      if (body?.method !== "resources.get") return route.fulfill({ response: res });
      const json = await res.json();
      if (json.ok && json.result) {
        json.result.machine = { ...(json.result.machine ?? {}), pressure: "warn" };
        json.result.idle_memory = idle;
      }
      return route.fulfill({ response: res, json });
    });
    await t.open(t.fixture());
    await t.step("Short of memory with nothing to let go: no alarm, just a note", async () => {
      const status = t.page.locator("aside").getByRole("button", { name: /ready$/ });
      await t.see(status, 15_000);
      await t.page.waitForTimeout(1000);
      if (await t.page.getByRole("button", { name: /^Mac memory tight/ }).count()) throw new Error("warned about memory Threadline can't give back");
      await t.tap(status);
      await t.see("The Mac’s memory is tight; nothing of Threadline’s can be let go right now");
      await t.page.keyboard.press("Escape");
    });
    await t.step("Resources agrees: no warning card, a quiet note under Memory", async () => {
      await t.page.evaluate((repo) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "resources" })), t.repo);
      await t.page.reload();
      await t.see("The Mac is short of memory, but nothing of Threadline’s can be let go.", 15_000);
      if (await t.page.locator("main").getByRole("alert").filter({ hasText: /Memory is getting tight|almost out of memory/ }).count()) throw new Error("Resources warns about memory the status row says Threadline can't give back");
      await t.page.evaluate((repo) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "features" })), t.repo);
    });
    await t.step("The Mac runs short of memory while an idle preview could sleep", async () => {
      idle = 512 * 1024 * 1024;
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: /^Mac memory tight · Threadline / }), 15_000);
    });
    const fits = async (name) => {
      const button = t.page.getByRole("button", { name });
      await t.see(button, 15_000);
      const text = await button.innerText();
      if (/CPU/.test(text) || !/\d+(\.\d+)? (KB|MB|GB)/.test(text)) throw new Error(`the pill says "${text}"`);
      const cut = await button.locator("span").nth(1).evaluate((el) => el.scrollWidth > el.clientWidth);
      if (cut) throw new Error(`the memory next to the alert is cut off: "${text}"`);
    };
    await t.step("Only the memory sits next to the alert, uncut", async () => {
      await snap(t, "sidebar-memory", () => t.see(t.page.getByRole("button", { name: /^Mac memory tight · Threadline / }), 15_000));
      await fits(/^Mac memory tight · Threadline /);
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await fits(/^Mac 메모리 부족 직전 · Threadline /);
    });
  },
};
