import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { makeRepo } from "./repo.mjs";

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const GEAR_MENU = new Set(["Settings", "Agents", "Repository setup", "Shortcuts", "Getting started", "설정", "에이전트", "저장소 설정", "단축키", "시작 가이드"]);

/** What a journey gets: the page, the daemon, a fixture repository maker, and `step`, which records evidence. */
export class Journey {
  constructor({ name, page, context, client, work, fakeDir, evidence, ui, home }) {
    Object.assign(this, { name, page, context, client, work, fakeDir, evidence, ui, home });
    this.hotspot = null;
    this.repo = null;
    this.problems = [];
    page.on("pageerror", (e) => this.problems.push(`page error: ${e.message}`));
  }

  rpc(method, params) {
    return this.client.call(method, params);
  }

  /** Stops the background service and starts it again on the same data folder, as quitting and reopening the app does. Set by run.mjs. */
  async restartDaemon() {
    throw new Error("this harness can't restart the daemon");
  }

  /** Runs one step and keeps a screenshot of how the screen looked after it, or when it failed. */
  async step(name, fn) {
    this.evidence.begin(this.name, name);
    this.hotspot = null;
    const started = Date.now();
    let status = "pass";
    let detail = "";
    try {
      await fn?.();
    } catch (e) {
      status = "fail";
      detail = String(e?.message ?? e).split("\n").slice(0, 6).join("\n");
    }
    const screenshot = this.evidence.file(`${this.name}-${name}`);
    await this.page.screenshot({ path: join(this.evidence.dir, screenshot), animations: "disabled" }).catch(() => undefined);
    this.evidence.add({ journey: this.name, name, status, detail, ms: Date.now() - started, screenshot, hotspot: this.hotspot ?? undefined });
    const mark = status === "pass" ? "ok  " : "FAIL";
    console.log(`  ${mark} ${name}${detail ? `\n       ${detail.replaceAll("\n", "\n       ")}` : ""}`);
    if (status === "fail") throw new StepFailed(name, detail);
  }

  /** Clicks and remembers where, so the prototype view can show the hotspot. */
  async tap(locator) {
    await locator.waitFor({ state: "visible" });
    const box = await locator.boundingBox();
    const view = this.page.viewportSize();
    if (box && view) this.hotspot = { x: box.x / view.width, y: box.y / view.height, w: box.width / view.width, h: box.height / view.height };
    await locator.click();
  }

  /** A fresh repository from `fixtures/<name>`; see repo.mjs for options. */
  fixture(name = "shop", options = {}) {
    const dir = join(this.work, "repos", `${name}-${Math.random().toString(36).slice(2, 8)}`);
    return makeRepo(dir, name, options);
  }

  /** Opens a repository in the app the way the first-run screen does, and lands on `view`. */
  async open(repoPath, view = { name: "features" }, { guide = false } = {}) {
    const info = await this.rpc("repo.open", { path: repoPath });
    this.repo = info.path ?? repoPath;
    await this.page.evaluate(
      ([info, view, guide]) => {
        localStorage.setItem("threadline.repo", JSON.stringify(info));
        localStorage.setItem(`threadline.view.${info.path}`, JSON.stringify(view));
        localStorage.setItem("threadline.guide.v2", guide ? "open" : "closed");
      },
      [info, view, guide],
    );
    await this.page.reload();
    await this.page.getByRole("button", { name: "Features", exact: true }).first().waitFor({ timeout: 20_000 }).catch(() => undefined);
    return info;
  }

  /** Several repositories in the sidebar at once; the first is the current one. Returns their infos. */
  async openAll(paths, view = { name: "features" }, extra = []) {
    const infos = [];
    for (const p of paths) infos.push(await this.rpc("repo.open", { path: p }));
    this.repo = infos[0].path;
    await this.page.evaluate(
      ([infos, view]) => {
        localStorage.setItem("threadline.repo", JSON.stringify(infos[0]));
        localStorage.setItem("threadline.repos", JSON.stringify(infos));
        localStorage.setItem(`threadline.view.${infos[0].path}`, JSON.stringify(view));
        localStorage.setItem("threadline.guide.v2", "closed");
      },
      [[...infos, ...extra], view],
    );
    await this.page.reload();
    await this.page.getByRole("button", { name: "Features", exact: true }).first().waitFor({ timeout: 20_000 }).catch(() => undefined);
    return infos;
  }

  /** Light or dark, the way Settings → Appearance stores it; reloads the page. */
  async theme(name) {
    await this.page.evaluate((n) => localStorage.setItem("threadline.theme", n), name);
    await this.page.reload();
  }

  async lang(code) {
    await this.page.evaluate((c) => localStorage.setItem("threadline.lang", c), code);
    await this.page.reload();
  }

  /** Goes to a sidebar entry by its label; the ones in the gear menu at the bottom are opened through it. */
  /** A sidebar page by its label. Settings takes the name of one of its pages too: `t.nav("Settings", "Usage")`. */
  async nav(label, page) {
    if (GEAR_MENU.has(label)) {
      const side = this.page.locator("aside");
      await this.tap(side.getByRole("button", { name: /^(Help and settings|도움말과 설정)$/ }));
      await this.tap(side.locator("[role=menu] button", { hasText: label }).first());
      if (page) await this.tap(this.page.getByRole("navigation", { name: /^(Settings pages|설정 페이지)$/ }).getByRole("button", { name: page, exact: true }));
      return;
    }
    await this.tap(this.page.getByRole("button", { name: label, exact: true }).first());
  }

  /** Opens a feature pane that sits behind a count (Workers, Ports): its chip in the header when there is one, otherwise the ⋯ menu. */
  async pane(name) {
    await this.page.locator("main").getByRole("button", { name: /^(More|더 보기)$/ }).first().waitFor();
    const chip = this.page.locator("header").getByRole("button", { name: new RegExp(`^${name}`) }).first();
    if (await chip.isVisible().catch(() => false)) return this.tap(chip);
    await this.more(name);
  }

  /** Picks an entry of the ⋯ menu in a screen's header (the feature screen, Docs). */
  async more(name) {
    const main = this.page.locator("main");
    await this.tap(main.getByRole("button", { name: /^(More|더 보기)$/ }).first());
    await this.tap(main.locator("[role=menu] button", { hasText: name }).first());
  }

  /** What the stand-in agents answer next; see fakes/scenario.mjs. */
  scenario(rules) {
    mkdirSync(this.fakeDir, { recursive: true });
    writeFileSync(join(this.fakeDir, "scenario.json"), JSON.stringify({ rules }, null, 2));
    writeFileSync(join(this.fakeDir, "used.json"), "[]");
  }

  gh(script) {
    writeFileSync(join(this.fakeDir, "gh.json"), JSON.stringify(script, null, 2));
  }

  /** Every call the stand-in agent CLIs got, oldest first. */
  calls(agent) {
    const f = join(this.fakeDir, "calls.jsonl");
    if (!existsSync(f)) return [];
    return readFileSync(f, "utf8").trim().split("\n").filter(Boolean).map((l) => JSON.parse(l)).filter((c) => !agent || c.agent === agent);
  }

  text(t, options) {
    return this.page.getByText(t, options).first();
  }

  async see(t, timeout = 10_000) {
    const loc = typeof t === "string" || t instanceof RegExp ? this.text(t) : t;
    await loc.waitFor({ state: "visible", timeout });
    return loc;
  }

  async until(fn, { timeout = 15_000, every = 200, what = "condition" } = {}) {
    const end = Date.now() + timeout;
    let last;
    while (Date.now() < end) {
      try {
        last = await fn();
        if (last) return last;
      } catch (e) {
        last = e;
      }
      await sleep(every);
    }
    throw new Error(`timed out waiting for ${what}${last instanceof Error ? `: ${last.message}` : ""}`);
  }

  /** Waits until a feature's agent run has ended. */
  async idle(id, timeout = 30_000) {
    return this.until(async () => {
      const f = await this.rpc("feature.get", { repo: this.repo, id });
      return f.last_run && !f.last_run.running ? f : null;
    }, { timeout, what: `${id} to finish its run` });
  }

  /** A feature made over RPC: created, its spec approved, and built once by the stand-in agent unless `build: false`. */
  async feature(description, { approve = true, build = true, message = "Build it" } = {}) {
    let f = await this.rpc("feature.create", { repo: this.repo, description });
    if (approve) f = await this.rpc("spec.approve", { repo: this.repo, id: f.id });
    if (approve && build) {
      await this.rpc("message.send", { repo: this.repo, id: f.id, text: message, agent: null, allow_commands: null, attachments: [] });
      f = await this.idle(f.id);
    }
    return f;
  }

  composer() {
    return this.page.locator("#composer");
  }

  /** Types into the feature chat and sends it with Enter. */
  async say(text) {
    const box = this.composer();
    await box.fill(text);
    await box.press("Enter");
  }

  async goFeature(id) {
    await this.page.evaluate(([repo, id]) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "feature", id })), [this.repo, id]);
    await this.page.reload();
  }
}

export class StepFailed extends Error {
  constructor(step, detail) {
    super(`${step}: ${detail}`);
    this.step = step;
  }
}
