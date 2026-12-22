import { execFile } from "node:child_process";
import { existsSync, readdirSync, writeFileSync } from "node:fs";
import { createServer as netServer } from "node:net";
import { homedir } from "node:os";
import { join } from "node:path";
import { BIN } from "../lib/cli.mjs";
import { checkoutSketch } from "../lib/sketch.mjs";

const SPEC = "Checkout summary\nShoppers see what they pay before paying.\n\n## Done when\n- The total shows before the Pay button";
const DIR = "threadline/designs/checkout-summary/v1";

const REBUILT = `<!doctype html><html><head><meta charset="utf-8"><title>A · Checkout</title>
<style>:root{--color-brand:#5b56d6;--color-text:#1b1b1f;--color-surface-alt:#f1f1f3;--radius:8px}
body{margin:0;font-family:system-ui,sans-serif;color:var(--color-text)}
.top-bar{height:56px;background:var(--color-surface-alt);padding:0 32px;display:flex;align-items:center;font-weight:600}
.page-title{margin:40px 32px 24px;font-size:22px}
.layout{display:grid;grid-template-columns:1fr 304px;gap:32px;padding:0 32px}
.order-lines,.summary{background:var(--color-surface-alt);border-radius:var(--radius);padding:24px}
.order-line{display:flex;justify-content:space-between;padding:10px 0;border-bottom:1px solid #d4d4d9}
.pay-button{width:100%;height:44px;border:0;border-radius:var(--radius);background:var(--color-brand);color:#fff;font-size:15px}</style></head>
<body><header class="top-bar">Shop</header><h1 class="page-title">Checkout</h1>
<main class="layout"><section class="order-lines"><div class="order-line"><span>Blue mug</span><span>$12.00</span></div><div class="order-line"><span>Tea towel</span><span>$8.00</span></div><div class="order-line"><span>Shipping</span><span>$4.00</span></div></section>
<aside class="summary"><h2 class="summary-title">Summary</h2><p class="summary-total">Total $24.00</p><button class="pay-button">Pay $24.00</button></aside></main></body></html>
`;

const REBUILD = { mode: "edit", match: "Start from this image", sleep_ms: 500, edits: { [`${DIR}/A.html`]: REBUILT }, text: "Rebuilt the checkout page: a header, the order lines and the summary with the Pay button. Guessed the wording of the rows." };

const repo = (t, extra = {}) => t.fixture("shop", { files: { "threadline/config.json": { agent: "claude_code", checks: "npm test", ...extra } } });

function sketchFile(t, name = "Checkout sketch.png") {
  const file = join(t.work, name);
  writeFileSync(file, checkoutSketch());
  return file;
}

const dialog = (t) => t.page.getByRole("dialog", { name: "Start a design from an image" });
const compare = (t) => t.page.getByRole("region", { name: "Rebuilt from your image" });

async function designStep(t) {
  const f = await t.feature(SPEC, { build: false });
  await t.goFeature(f.id);
  await t.see("See it before it’s built");
  return f;
}

async function rebuilt(t, id) {
  await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id })).design?.rounds.at(-1)?.variants.length === 1, { timeout: 30_000, what: "the rebuilt design" });
  await t.idle(id);
  await t.see(compare(t), 15_000);
}

/** Pastes an image the way ⌘V does: a paste event that carries a file and no text. */
async function paste(t, file) {
  const bytes = [...(await import("node:fs")).readFileSync(file)];
  await t.page.evaluate((data) => {
    const transfer = new DataTransfer();
    transfer.items.add(new File([new Uint8Array(data)], "image.png", { type: "image/png" }));
    document.dispatchEvent(new ClipboardEvent("paste", { clipboardData: transfer, bubbles: true, cancelable: true }));
  }, bytes);
}

function headlessChromium() {
  const roots = [process.env.PLAYWRIGHT_BROWSERS_PATH, join(homedir(), "Library", "Caches", "ms-playwright"), join(homedir(), ".cache", "ms-playwright")].filter(Boolean);
  for (const root of roots) {
    if (!existsSync(root)) continue;
    for (const d of readdirSync(root).filter((d) => d.startsWith("chromium_headless_shell-")).sort().reverse()) {
      for (const sub of readdirSync(join(root, d))) {
        for (const name of ["chrome-headless-shell", "headless_shell"]) {
          const p = join(root, d, sub, name);
          if (existsSync(p)) return p;
        }
      }
    }
  }
  return "";
}

export const env = () => ({ THREADLINE_CHROME: headlessChromium() });

function tl(t, id, ...args) {
  return new Promise((resolve, reject) => {
    const env = { ...process.env, THREADLINE_SOCKET: t.client.sock, THREADLINE_REPO: t.repo, THREADLINE_FEATURE: id };
    execFile(BIN, args, { cwd: t.repo, env, timeout: 120_000 }, (err, stdout, stderr) => (err ? reject(new Error(`threadline ${args.join(" ")}: ${stderr || stdout || err.message}`.slice(0, 800))) : resolve(stdout)));
  });
}

const freePort = () => new Promise((resolve) => {
  const s = netServer().listen(0, () => {
    const { port } = s.address();
    s.close(() => resolve(port));
  });
});

export default {
  "Rebuild a screenshot as an editable design": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("Open the Design step of an approved feature", async () => {
      f = await designStep(t);
      await t.see("Start from an image");
    });
    await t.step("Choose an image", async () => {
      await t.page.locator("#design-image-file").setInputFiles(sketchFile(t));
      await t.see(dialog(t));
      await t.see(dialog(t).getByRole("img", { name: "The image the design starts from" }));
      await t.see(dialog(t).getByText("Checkout sketch"));
      await t.see(dialog(t).getByText(f.id));
    });
    t.scenario([REBUILD]);
    await t.step("Rebuild as a design", async () => {
      await dialog(t).getByLabel(/Direction/).fill("Keep the summary on the right");
      await t.tap(dialog(t).getByRole("button", { name: "Rebuild as a design" }));
      await rebuilt(t, f.id);
      const round = (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design.rounds[0];
      if (!round.source?.includes("/.threadline/attachments/")) throw new Error(`the round kept no image: ${round.source}`);
      const call = t.calls("claude").find((c) => JSON.stringify(c).includes("Start from this image"));
      const sent = JSON.stringify(call ?? {});
      for (const part of [round.source, `${DIR}/A.html`, "never embed", "Keep the summary on the right"]) if (!sent.includes(part)) throw new Error(`the agent wasn't told: ${part}`);
    });
    await t.step("The image sits beside the design", async () => {
      await t.see(compare(t).getByRole("img", { name: "The image the design starts from" }));
      await t.see(compare(t).getByText("Design · A · Checkout"));
      const frame = compare(t).frameLocator("iframe").getByRole("button", { name: "Pay $24.00" });
      await frame.waitFor({ timeout: 10_000 });
    });
    await t.step("Overlay with the slider", async () => {
      await t.tap(compare(t).getByRole("radio", { name: "Overlay" }));
      const slider = compare(t).getByRole("slider", { name: "How much of the design shows over the image" });
      await slider.fill("30");
      const mix = await compare(t).locator("[class*=onion]").first().evaluate((el) => getComputedStyle(el).getPropertyValue("--onion").trim());
      if (mix !== "0.3") throw new Error(`the overlay is at ${mix}`);
      await t.page.keyboard.press("o");
      await t.see(compare(t).getByRole("radio", { name: "Side by side", checked: true }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(compare(t), 15_000);
    });
    await t.step("Edit this design opens the editor", async () => {
      await t.tap(compare(t).getByRole("button", { name: "Edit this design" }));
      await t.see(t.page.getByRole("button", { name: /Done|Back/ }).first(), 15_000);
      await t.see(t.page.getByText("Layers", { exact: true }).first());
    });
  },

  "Paste an image for another round": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("A feature with a design round", async () => {
      f = await t.feature(SPEC, { build: false });
      t.scenario([REBUILD]);
      const file = sketchFile(t);
      await t.rpc("design.from_image", { repo: t.repo, id: f.id, image: file });
      await t.idle(f.id);
      await t.goFeature(f.id);
      await t.see(compare(t), 15_000);
    });
    await t.step("An image pasted into the chat stays in the chat", async () => {
      await t.composer().focus();
      const bytes = [...checkoutSketch()];
      await t.page.evaluate((data) => {
        const transfer = new DataTransfer();
        transfer.items.add(new File([new Uint8Array(data)], "image.png", { type: "image/png" }));
        document.activeElement.dispatchEvent(new ClipboardEvent("paste", { clipboardData: transfer, bubbles: true, cancelable: true }));
      }, bytes);
      await t.see(t.page.getByRole("list", { name: "Attached files" }).getByText("Pasted image"));
      if (await dialog(t).isVisible()) throw new Error("the chat's paste also started a design");
    });
    await t.step("Paste an image on the Design step", async () => {
      await paste(t, sketchFile(t, "second.png"));
      await t.see(dialog(t));
      await t.see(dialog(t).getByText("Pasted image"));
    });
    await t.step("A file that is not an image is refused in words", async () => {
      const notes = join(t.work, "notes.txt");
      writeFileSync(notes, "not an image");
      await t.page.locator("#design-image-file-dialog").setInputFiles(notes);
      await t.see("That isn’t an image Threadline can start from. Use a PNG, JPEG, WebP or GIF.");
    });
    await t.step("Rebuild starts round 2", async () => {
      t.scenario([{ ...REBUILD, edits: { [`${DIR.replace("v1", "v2")}/A.html`]: REBUILT.replace("A · Checkout", "A · Checkout again") } }]);
      await t.tap(dialog(t).getByRole("button", { name: "Rebuild as a design" }));
      await t.until(async () => (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design?.rounds.length === 2, { what: "round 2" });
      await t.idle(f.id);
      await t.see(compare(t).getByText("Design · A · Checkout again"), 15_000);
    });
  },

  "An agent that reads no images hands the design to one that does": async (t) => {
    await t.open(repo(t));
    let f;
    await t.step("The repository runs on a text-only agent", async () => {
      await t.rpc("agents.save", { spec: { id: "plain", label: "Plain", command: "codex", args: ["exec", "{prompt}"], prompt: "argument", output: "text", version_args: ["--version"], install: {}, images: false } });
      await t.rpc("config.save", { repo: t.repo, config: { ...(await t.rpc("repo.setup", { repo: t.repo })).config, agent: "plain" } });
      f = await designStep(t);
      await t.theme("dark");
      await t.see("See it before it’s built");
    });
    await t.step("Choose an image", async () => {
      await t.page.locator("#design-image-file").setInputFiles(sketchFile(t));
      await t.see(dialog(t).getByRole("alert", { name: "Plain can’t read images" }));
      await t.see(dialog(t).getByText(/It only takes text/));
      if (await dialog(t).getByRole("button", { name: "Rebuild as a design" }).isEnabled()) throw new Error("the image could go to an agent that can't see it");
    });
    await t.step("Use Claude Code for this design", async () => {
      await t.tap(dialog(t).getByRole("button", { name: "Use Claude Code for this design" }));
      await t.see(dialog(t).getByText(/Claude Code rebuilds this one/));
    });
    await t.step("Undo goes back to asking", async () => {
      await t.tap(dialog(t).getByRole("button", { name: "Undo" }));
      await t.see(dialog(t).getByRole("alert", { name: "Plain can’t read images" }));
    });
    t.scenario([REBUILD]);
    await t.step("Claude Code rebuilds it", async () => {
      await t.tap(dialog(t).getByRole("button", { name: "Use Claude Code for this design" }));
      await t.tap(dialog(t).getByRole("button", { name: "Rebuild as a design" }));
      await rebuilt(t, f.id);
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (after.last_run?.agent !== "claude_code") throw new Error(`the design ran on ${after.last_run?.agent}`);
    });
    await t.step("Asked directly the text-only agent is refused", async () => {
      const r = await t.client.send("design.from_image", { repo: t.repo, id: f.id, image: sketchFile(t), agent: "plain" });
      if (r.ok || !String(r.result).includes("can’t read images") && !String(r.result).includes("can't read images")) throw new Error(`not refused: ${JSON.stringify(r)}`);
    });
  },

  "Start a new feature from an image in Designs": async (t) => {
    await t.open(t.fixture("pocket"));
    await t.step("Designs has a way in from an image", async () => {
      await t.nav("Designs");
      await t.tap(t.page.getByRole("button", { name: "From an image…" }));
      await t.see(dialog(t));
      await t.see(dialog(t).getByText("No feature has an approved spec yet, so the image starts a new one."));
      if (await dialog(t).getByRole("button", { name: "Create the feature" }).isEnabled()) throw new Error("a feature could start with no image");
    });
    await t.step("Drop a sketch and name the feature", async () => {
      await t.page.locator("#design-image-file-dialog").setInputFiles(sketchFile(t, "Budget overview.png"));
      await t.see(dialog(t).getByRole("img", { name: "The image the design starts from" }));
      const name = dialog(t).getByLabel("Feature name");
      if ((await name.inputValue()) !== "Budget overview") throw new Error(`named ${await name.inputValue()}`);
    });
    let id;
    await t.step("Create the feature", async () => {
      await t.tap(dialog(t).getByRole("button", { name: "Create the feature" }));
      id = await t.until(async () => (await t.rpc("features.list", { repo: t.repo })).find((x) => x.title === "Budget overview")?.id, { what: "the new feature" });
      await t.see(t.page.getByText(`${id} · Budget overview`).first(), 15_000);
    });
    await t.step("The image waits for the spec", async () => {
      await t.rpc("spec.approve", { repo: t.repo, id });
      await t.goFeature(id);
      await t.tap(t.page.getByRole("tab", { name: /Design/ }).first());
      await t.see("An image is waiting");
      await t.see(t.page.locator("[data-waiting-image]").getByRole("img"));
    });
    await t.step("Rebuild it", async () => {
      t.scenario([{ ...REBUILD, edits: { ["threadline/designs/budget-overview/v1/A.html"]: REBUILT.replace("A · Checkout", "A · Budget overview") } }]);
      await t.tap(t.page.locator("[data-waiting-image]").getByRole("button", { name: "Rebuild as a design" }));
      await t.see(dialog(t).getByText("No design tokens found. The agent matches your existing screens, then the image."));
      await t.tap(dialog(t).getByRole("button", { name: "Rebuild as a design" }));
      await rebuilt(t, id);
      await t.see(compare(t).getByText("Design · A · Budget overview"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see(compare(t), 15_000);
    });
  },

  "Capture the running app as a design": async (t) => {
    const port = await freePort();
    await t.open(repo(t, { preview: { command: `PORT=${port} node server.mjs`, url: `http://localhost:${port}` } }));
    let f;
    await t.step("The feature's Browser shows the app", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Browser", exact: true }));
      await tl(t, f.id, "browser", "open");
      await t.page.getByRole("img", { name: /The page in the browser/ }).waitFor({ timeout: 20_000 });
    });
    await t.step("Capture as a design", async () => {
      await t.tap(t.page.getByRole("button", { name: "Capture as a design" }));
      await t.see(dialog(t).getByRole("img", { name: "The image the design starts from" }));
      await t.see(dialog(t).getByText(f.id));
    });
    await t.step("Rebuild it", async () => {
      t.scenario([REBUILD]);
      await t.tap(dialog(t).getByRole("button", { name: "Rebuild as a design" }));
      await rebuilt(t, f.id);
      const round = (await t.rpc("feature.get", { repo: t.repo, id: f.id })).design.rounds[0];
      const shown = await t.rpc("design.image", { repo: t.repo, id: f.id, path: round.source });
      if (!shown.startsWith("data:image/png;base64,") || shown.length < 2000) throw new Error("the capture wasn't kept as a picture of the page");
    });
  },

  "Capture a map screen as a design": async (t) => {
    const shot = checkoutSketch().toString("base64");
    const journey = `import { mkdirSync, writeFileSync } from "node:fs";\nimport { join } from "node:path";\nconst dir = process.env.THREADLINE_RUN_DIR ?? "run";\nmkdirSync(dir, { recursive: true });\nwriteFileSync(join(dir, "step-1.png"), Buffer.from("${shot}", "base64"));\nwriteFileSync(join(dir, "manifest.json"), JSON.stringify({ target: "Shop", steps: [{ journey: "Add to cart", name: "Open the page", status: "pass", ms: 40, screenshot: "step-1.png" }] }));\n`;
    await t.open(t.fixture("shop", { files: { "threadline/config.json": { agent: "claude_code", checks: "npm test" }, "journeys/home.mjs": journey } }));
    let f;
    await t.step("A screen with a screenshot from its last run", async () => {
      f = await t.feature(SPEC, { build: false });
      await t.rpc("map.run", { repo: t.repo, screen: "home" });
      await t.until(async () => (await t.rpc("map.runs", { repo: t.repo, screen: "home", feature: null })).some((r) => r.finished_ms && r.exit_code === 0), { timeout: 30_000, what: "the home run to pass" });
      await t.page.evaluate((repo) => localStorage.setItem(`threadline.view.${repo}`, JSON.stringify({ name: "screen", screen: "home" })), t.repo);
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: "Capture as a design" }), 15_000);
    });
    await t.step("Capture as a design", async () => {
      await t.tap(t.page.getByRole("button", { name: "Capture as a design" }));
      await t.see(dialog(t).getByRole("img", { name: "The image the design starts from" }));
      await t.see(dialog(t).getByRole("radio", { name: new RegExp(f.id), checked: true }));
    });
    await t.step("Rebuild it for the feature", async () => {
      t.scenario([REBUILD]);
      await t.tap(dialog(t).getByRole("button", { name: "Rebuild as a design" }));
      await rebuilt(t, f.id);
      await t.see(compare(t).getByText("Design · A · Checkout"));
    });
  },
};
