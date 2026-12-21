import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { board, checkout, chunks } from "../lib/designs.mjs";

const SPEC = "Checkout v2\nCustomers pick a delivery slot before paying.\n\n## Done when\n- A slot is picked before paying\n- The total shows before the pay button";
const DIR = "threadline/designs/checkout-v2/v1";
const A = "A · Summary on the right";
const MOD = process.platform === "darwin" ? "Meta" : "Control";

/** The agent writes each option a few hundred characters at a time, one file after another. */
const streamed = (dir) => ({
  mode: "edit",
  match: "You are designing",
  chunks: { [`${dir}/A.html`]: chunks(checkout("A")), [`${dir}/B.html`]: chunks(checkout("B")), [`${dir}/C.html`]: chunks(checkout("C")) },
  chunk_ms: 80,
  text: "A: summary on the right. B: one column. C: summary first.",
});
const STREAMED = streamed(DIR);

/** The agent writes each option in one go, the way a real Write tool does. */
const WHOLE = { mode: "edit", match: "You are designing", sleep_ms: 400, edits: { [`${DIR}/A.html`]: checkout("A"), [`${DIR}/B.html`]: checkout("B"), [`${DIR}/C.html`]: checkout("C") }, text: "A, B, C." };

const repo = (t, name) => t.fixture(name, { files: { "threadline/config.json": { agent: "claude_code", checks: "npm test" } } });

async function designStep(t, fixture = "shop") {
  await t.open(repo(t, fixture));
  const f = await t.feature(SPEC, { build: false });
  await t.goFeature(f.id);
  await t.see("See it before it’s built");
  return f;
}

/** What one option's frame shows right now: layers on the page, layers still held back, and whether any markup leaked into its text. */
const frame = (t, title) =>
  t.page.evaluate((title) => {
    const el = [...document.querySelectorAll("iframe[data-assembling]")].find((f) => f.title === title);
    const doc = el?.contentDocument;
    if (!doc?.body) return null;
    const all = [...doc.body.querySelectorAll("*")];
    const waiting = all.filter((e) => e.getAttribute("data-tl-asm") === "wait").length;
    return { all: all.length, shown: all.length - waiting, waiting, text: doc.body.innerText, styled: getComputedStyle(doc.body).marginTop === "0px" && doc.querySelectorAll("style").length > 0 };
  }, title);

const stage = (t) =>
  t.page.evaluate(() => {
    const doc = document.querySelector("[data-design-stage] iframe")?.contentDocument;
    if (!doc?.body) return null;
    const all = [...doc.body.querySelectorAll("*")];
    return { all: all.length, shown: all.filter((e) => e.getAttribute("data-tl-asm") !== "wait").length, pay: doc.querySelector(".pay")?.textContent ?? "" };
  });

const bar = (t) => t.page.getByRole("group", { name: "Replay" });
const status = async (t) => (await bar(t).getByRole("status").innerText()).replace(/\s+/g, " ");
const counts = async (t) => {
  const m = /(\d+) of (\d+) layers?/.exec(await status(t));
  return m ? { shown: Number(m[1]), total: Number(m[2]) } : null;
};

/** Frame times of the app's window while `during` runs, the first two left out. */
async function frames(t, during) {
  await t.page.evaluate(() => {
    window.__frames = [];
    let last = performance.now();
    const tick = (now) => {
      window.__frames.push(now - last);
      last = now;
      window.__raf = requestAnimationFrame(tick);
    };
    window.__raf = requestAnimationFrame(tick);
  });
  await during();
  const times = await t.page.evaluate(() => {
    cancelAnimationFrame(window.__raf);
    return window.__frames.slice(2);
  });
  const mean = times.reduce((a, b) => a + b, 0) / Math.max(1, times.length);
  const worst = Math.max(0, ...times);
  return { count: times.length, mean, worst };
}

const FRAME_LIMIT = process.env.CI ? 60 : 24;

/** Keeps a picture outside the run folder when `SHOTS_OUT` is set, for looking at the motion frame by frame. */
async function keep(t, name) {
  const out = process.env.SHOTS_OUT;
  if (!out) return;
  mkdirSync(out, { recursive: true });
  await t.page.screenshot({ path: join(out, `${name}.png`) });
}

/** With `SHOTS_OUT`, a run of pictures taken as fast as the page gives them, to make a clip from. */
async function burst(t, name, ms) {
  const out = process.env.SHOTS_OUT;
  if (!out) return;
  const dir = join(out, name);
  mkdirSync(dir, { recursive: true });
  const until = Date.now() + ms;
  for (let i = 0; Date.now() < until; i++) await t.page.screenshot({ path: join(dir, `${String(i).padStart(4, "0")}.jpg`), type: "jpeg", quality: 88 });
}

async function watchAssembly(t, fixture) {
  const f = await designStep(t, fixture);
  t.scenario([STREAMED]);
  let seen = [];
  await t.step("Draft 3 designs and watch option A come together", async () => {
    await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
    await t.until(async () => ((await frame(t, A))?.shown ?? 0) >= 3, { timeout: 20_000, every: 60, what: "the first layers of option A" });
    const caption = await t.page.locator("[data-assembly-caption]").first().innerText();
    if (!/Assembling · \d+ of \d+ layers/.test(caption)) throw new Error(`the caption reads "${caption}"`);
    for (let i = 0; i < 40; i++) {
      const now = await frame(t, A);
      if (!now) break;
      seen.push(now);
      if (/<\/?[a-z][^>]*$|<[a-z]+ [a-z-]+=|^\s*[a-z-]+="/im.test(now.text)) throw new Error(`markup leaked into the page: ${now.text.slice(0, 200)}`);
      if (i === 6) await keep(t, `${fixture}-assembling-1`);
      if (i === 8 && fixture === "shop") await burst(t, "shop-assembling-light", 4000);
      if (now.shown >= 20) break;
      await t.page.waitForTimeout(70);
    }
    const shown = seen.map((s) => s.shown);
    if (new Set(shown).size < 4) throw new Error(`option A did not grow step by step: ${shown.join(", ")}`);
    if (shown.some((n, i) => i > 0 && n < shown[i - 1])) throw new Error(`layers went away while assembling: ${shown.join(", ")}`);
    if (!seen[seen.length - 1].styled) throw new Error("the design's styles had not been applied while it assembled");
    await t.see(t.page.getByRole("region", { name: "Layers of A" }).getByRole("listitem").first());
  });
  await t.step("Three options side by side, each with its layers", async () => {
    await t.until(async () => ((await frame(t, "C · Summary first"))?.shown ?? 0) >= 2, { timeout: 30_000, every: 100, what: "option C to start" });
    await keep(t, `${fixture}-assembling-3`);
    const b = await frame(t, "B · One column");
    if (!b || b.waiting !== 0 && b.shown === 0) throw new Error("option B is not on the board");
    await t.see(t.page.getByRole("region", { name: "Layers of C" }));
  });
  await t.step("The finished options, with a recording beside each", async () => {
    await t.idle(f.id);
    await t.see("3 options side by side", 20_000);
    const timeline = await t.rpc("design.timeline", { repo: t.repo, id: f.id, path: `${DIR}/A.html` });
    if (!timeline || timeline.by !== "agent" || timeline.writes.length < 5) throw new Error(`the recording has ${timeline?.writes.length ?? 0} moments`);
    const [last] = timeline.writes.slice(-1);
    if (last[1] !== checkout("A").length) throw new Error(`the recording ends at ${last[1]} of ${checkout("A").length} characters`);
    if (timeline.writes.some((w, i) => i > 0 && w[2] !== timeline.writes[i - 1][1])) throw new Error("an append was recorded as a rewrite");
  });
  return f;
}

export default {
  "Watch three designs assemble": async (t) => {
    const f = await watchAssembly(t, "shop");
    await t.step("Dark mode: another round assembles the same way", async () => {
      await t.theme("dark");
      await t.see("3 options side by side", 20_000);
      t.scenario([streamed(DIR.replace("/v1", "/v2"))]);
      await t.say("Make the summary calmer");
      await t.until(async () => ((await frame(t, A))?.shown ?? 0) >= 4, { timeout: 20_000, every: 60, what: "round 2 to start assembling" });
      await burst(t, "shop-assembling-dark", 5000);
      await keep(t, "shop-assembling-dark");
      await t.idle(f.id);
      await t.see("3 options side by side", 20_000);
      const second = await t.rpc("design.timeline", { repo: t.repo, id: f.id, path: `${DIR.replace("/v1", "/v2")}/C.html` });
      if (!second || second.writes.length < 5) throw new Error("round 2 was not recorded");
    });
  },

  "Replay a design and its hand edits": async (t) => {
    const f = await watchAssembly(t, "shop");
    let total = 0;
    await t.step("Replay option A from the board", async () => {
      await t.tap(t.page.getByRole("button", { name: `Replay how ${A} was made` }));
      await t.see(bar(t));
      await t.until(async () => (await counts(t))?.shown > 2, { timeout: 15_000, every: 60, what: "the replay to start on its own" });
      await burst(t, "shop-replay-light", 1500);
      await keep(t, "shop-replay-playing");
      await t.tap(bar(t).getByRole("button", { name: "Pause" }));
      const now = await counts(t);
      const page = await stage(t);
      total = now.total;
      if (!(now.shown > 0 && now.shown < now.total)) throw new Error(`paused at ${now.shown} of ${now.total}`);
      if (page.shown >= page.all) throw new Error("every layer is already on the page mid-replay");
      const rows = await t.page.getByRole("region", { name: "Layers", exact: true }).getByRole("listitem").count();
      if (rows !== now.shown) throw new Error(`the layer list has ${rows} rows at ${now.shown} layers`);
      if (/In document order/.test(await bar(t).innerText())) throw new Error("a recorded build is labelled as synthesized");
    });
    await t.step("Step by layer, scrub and change speed", async () => {
      const before = await counts(t);
      await t.tap(bar(t).getByRole("button", { name: "Forward one layer" }));
      const next = await counts(t);
      if (next.shown !== before.shown + 1) throw new Error(`a step went from ${before.shown} to ${next.shown}`);
      await t.tap(bar(t).getByRole("button", { name: "Back one layer" }));
      if ((await counts(t)).shown !== before.shown) throw new Error("stepping back did not undo the step");
      const slider = bar(t).getByRole("slider", { name: "Position" });
      await slider.fill("0");
      if ((await counts(t)).shown !== 0 || (await stage(t)).shown >= 3) throw new Error("scrubbing to the start left layers on the page");
      await slider.fill(String(Math.round(Number(await slider.getAttribute("max")) / 2)));
      const mid = await counts(t);
      if (!(mid.shown > 0 && mid.shown < total)) throw new Error(`the middle of the replay shows ${mid.shown} of ${total}`);
      await t.tap(bar(t).getByRole("radio", { name: "4× speed" }));
      await t.page.getByRole("application", { name: "Design canvas" }).focus();
      await t.page.keyboard.press("Space");
      await t.until(async () => (await counts(t))?.shown === total, { timeout: 15_000, every: 80, what: "the replay to reach the end" });
      await t.see(bar(t).getByRole("button", { name: "Play again" }));
      if ((await stage(t)).shown !== (await stage(t)).all) throw new Error("layers are still held back at the end");
    });
    await t.step("Esc goes back to editing; retype the pay button", async () => {
      await t.page.keyboard.press("Escape");
      await t.see(t.page.getByRole("tree", { name: "Layers" }).getByRole("treeitem").first());
      await t.until(async () => (await stage(t))?.pay, { what: "the design to be back on the canvas" });
      const at = await t.page.evaluate(() => {
        const frame = document.querySelector("[data-design-stage] iframe");
        const node = frame.contentDocument.querySelector(".pay");
        const outer = frame.getBoundingClientRect();
        const z = outer.width / frame.offsetWidth;
        const r = node.getBoundingClientRect();
        return { x: outer.left + (r.left + r.width / 2) * z, y: outer.top + (r.top + r.height / 2) * z };
      });
      await t.page.mouse.dblclick(at.x, at.y);
      await t.page.keyboard.press(`${MOD}+A`);
      await t.page.keyboard.type("Pay now");
      await t.page.keyboard.press("Enter");
      await t.see(t.page.getByText("Saved as v2"), 10_000);
      const saved = await t.rpc("design.timeline", { repo: t.repo, id: f.id, path: `${DIR}/A.r2.html` });
      if (saved?.by !== "person" || saved.base !== `${DIR}/A.html` || saved.steps.length !== 1) throw new Error(`the edit was saved as ${JSON.stringify(saved)?.slice(0, 200)}`);
      if (saved.steps[0].put.length > 20) throw new Error(`a small edit was saved as ${saved.steps[0].put.length} characters`);
    });
    await t.step("Shift+R replays the build, then the edit", async () => {
      await t.page.getByRole("application", { name: "Design canvas" }).focus();
      await t.page.keyboard.press("Shift+R");
      await t.see(bar(t));
      await t.tap(bar(t).getByRole("radio", { name: "4× speed" }));
      await t.until(async () => /Edit 1 of 1/.test(await status(t)), { timeout: 20_000, every: 80, what: "the hand edit to play" });
      if ((await stage(t)).pay !== "Pay now") throw new Error("the edit is not on the page");
      await t.tap(bar(t).getByRole("button", { name: "Back one layer" }));
      if ((await stage(t)).pay !== "Pay $30.50") throw new Error("stepping back did not take the edit off the page");
    });
    await t.step("A reloaded editor still replays the saved edit", async () => {
      await t.page.reload();
      await t.tap(t.page.getByRole("button", { name: `Replay how ${A} was made` }));
      await t.see(bar(t));
      const slider = bar(t).getByRole("slider", { name: "Position" });
      await t.until(async () => Number(await slider.getAttribute("max")) > 1, { what: "the replay to load" });
      await slider.fill(await slider.getAttribute("max"));
      await t.until(async () => /Edit 1 of 1/.test(await status(t)), { what: "the saved edit" });
      if ((await stage(t)).pay !== "Pay now") throw new Error("the saved edit did not replay");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: `Replay how ${A} was made` }));
      await t.see(bar(t));
      await t.until(async () => (await counts(t))?.shown > 8, { timeout: 15_000, every: 60, what: "the replay in dark mode" });
      await keep(t, "shop-replay-dark");
    });
  },

  "A design of 500 layers assembles and replays smoothly": async (t) => {
    const f = await designStep(t, "shop");
    const html = board(120);
    t.scenario([{ mode: "edit", match: "You are designing", chunks: { [`${DIR}/A.html`]: chunks(html, 1500) }, chunk_ms: 60, text: "A: the order board." }]);
    const title = "A · Order board";
    await t.step("About 500 layers come in without the window stalling", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      await t.until(async () => ((await frame(t, title))?.shown ?? 0) >= 10, { timeout: 20_000, every: 50, what: "the board to start assembling" });
      const live = await frames(t, () => t.until(async () => ((await frame(t, title))?.waiting ?? 1) === 0 && (await frame(t, title)).all > 450, { timeout: 30_000, every: 120, what: "every layer of the board" }));
      console.log(`       assembling: ${live.count} frames, mean ${live.mean.toFixed(1)}ms, worst ${live.worst.toFixed(0)}ms`);
      if (live.mean > FRAME_LIMIT) throw new Error(`assembling averaged ${live.mean.toFixed(1)}ms a frame`);
    });
    await t.step("The run was not held up", async () => {
      const done = await t.idle(f.id);
      const run = done.last_run;
      const timeline = await t.rpc("design.timeline", { repo: t.repo, id: f.id, path: `${DIR}/A.html` });
      if (!timeline || timeline.writes.length < 3) throw new Error(`the recording has ${timeline?.writes.length ?? 0} moments`);
      const wrote = Math.ceil(html.length / 1500) * 60;
      if (timeline.ms > wrote * 4 + 4000) throw new Error(`writing took ${timeline.ms}ms for a file that takes ${wrote}ms to write`);
      if (!run || run.running) throw new Error("the run is still going");
    });
    await t.step("Replay at 4× and scrub across it", async () => {
      await t.tap(t.page.getByRole("button", { name: `Replay how ${title} was made` }));
      await t.see(bar(t));
      await t.until(async () => (await counts(t))?.total > 450, { timeout: 15_000, what: "the replay to load" });
      await t.tap(bar(t).getByRole("radio", { name: "4× speed" }));
      const total = (await counts(t)).total;
      const played = await frames(t, () => t.until(async () => (await counts(t))?.shown === total, { timeout: 30_000, every: 120, what: "the replay to reach the end" }));
      console.log(`       replay: ${played.count} frames, mean ${played.mean.toFixed(1)}ms, worst ${played.worst.toFixed(0)}ms`);
      if (played.mean > FRAME_LIMIT) throw new Error(`the replay averaged ${played.mean.toFixed(1)}ms a frame`);
      const slider = bar(t).getByRole("slider", { name: "Position" });
      const max = Number(await slider.getAttribute("max"));
      const scrubbed = await frames(t, async () => {
        for (let i = 0; i <= 24; i++) await slider.fill(String(Math.round((max * ((i * 7) % 25)) / 24)));
      });
      console.log(`       scrubbing: ${scrubbed.count} frames, mean ${scrubbed.mean.toFixed(1)}ms, worst ${scrubbed.worst.toFixed(0)}ms`);
      if (scrubbed.mean > FRAME_LIMIT) throw new Error(`scrubbing averaged ${scrubbed.mean.toFixed(1)}ms a frame`);
      await slider.fill(String(max));
      const end = await stage(t);
      if (end.shown !== end.all) throw new Error(`${end.all - end.shown} layers are still held back at the end`);
    });
  },

  "An option assembles while the agent is still typing it": async (t) => {
    const f = await designStep(t, "shop");
    // The file lands a second after its last character, so everything seen before that came from the tool call as it streamed.
    t.scenario([{ ...streamed(DIR), chunks: { [`${DIR}/A.html`]: chunks(checkout("A")) }, stream: true, write_ms: 1200 }]);
    const onDisk = () => t.rpc("design.file", { repo: t.repo, id: f.id, path: `${DIR}/A.html` }).then(() => true, () => false);
    await t.step("Layers appear before the file exists", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      await t.until(async () => ((await frame(t, A))?.shown ?? 0) >= 8, { timeout: 20_000, every: 60, what: "layers of option A" });
      if (await onDisk()) throw new Error("the file was already written, so this shows nothing about streaming");
      const seen = [];
      for (let i = 0; i < 12; i++) {
        seen.push((await frame(t, A)).shown);
        await t.page.waitForTimeout(90);
      }
      if (new Set(seen).size < 3) throw new Error(`the option stood still while it was typed: ${seen.join(", ")}`);
      const asked = t.calls("claude").pop();
      if (!asked.args.includes("--include-partial-messages")) throw new Error("the design run was not asked to stream its writes");
    });
    await t.step("The recording follows the typing, not the write", async () => {
      await t.idle(f.id);
      await t.see(/options? side by side/, 20_000);
      const timeline = await t.rpc("design.timeline", { repo: t.repo, id: f.id, path: `${DIR}/A.html` });
      if (!timeline || timeline.writes.length < 5) throw new Error(`the recording has ${timeline?.writes.length ?? 0} moments`);
      if (timeline.writes[timeline.writes.length - 1][1] !== checkout("A").length) throw new Error("the recording does not end at the whole file");
      const build = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      const builds = t.calls("claude").filter((c) => !c.prompt.includes("You are designing"));
      if (builds.some((c) => c.args.includes("--include-partial-messages"))) throw new Error("a run that isn't drawing designs streams its writes");
      void build;
    });
  },

  "A design written in one go still assembles and replays in document order": async (t) => {
    const f = await designStep(t, "pocket");
    t.scenario([WHOLE]);
    await t.step("Draft 3 designs", async () => {
      await t.tap(t.page.getByRole("button", { name: "Draft 3 designs" }));
      const seen = [];
      await t.until(
        async () => {
          const now = await frame(t, A);
          if (now) seen.push(now.shown);
          return now && now.shown >= 6 && now.waiting > 0;
        },
        { timeout: 20_000, every: 50, what: "option A to be part of the way there" },
      );
      await keep(t, "pocket-assembling");
      if (new Set(seen).size < 3) throw new Error(`a whole file appeared at once: ${seen.join(", ")}`);
    });
    await t.step("It ends on the board", async () => {
      await t.idle(f.id);
      await t.see("3 options side by side", 20_000);
    });
    await t.step("Replay says it plays in document order", async () => {
      await t.tap(t.page.getByRole("button", { name: `Replay how ${A} was made` }));
      await t.see(bar(t).getByText("In document order"), 15_000);
      await t.until(async () => (await counts(t))?.shown > 3, { timeout: 15_000, every: 60, what: "the replay to play" });
    });
  },
};
