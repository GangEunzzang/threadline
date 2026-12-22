import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { git } from "./repo.mjs";

// A shop with a lived-in map: eight screens in two areas with screenshots in every state,
// one feature that adds and changes journeys (run before and after), and one not run yet.

const SCREENS = [
  { area: "Shop", id: "products", name: "Products", route: "/products", kind: "list", journeys: [["Browse products", ["Open the list", "Filter by size", "Sort by price", "Load more", "Open a product"]]] },
  { area: "Shop", id: "product", name: "Product detail", route: "/products/:id", kind: "detail", journeys: [["Pick a size", ["Open a product", "Pick size M", "Add to cart"]]], fail: "Add to cart" },
  { area: "Shop", id: "cart", name: "Cart", route: "/cart", kind: "cart", journeys: [["Change the quantity", ["Open the cart", "Add one more"]], ["Pay", ["Press Checkout"]]] },
  { area: "Shop", id: "checkout", name: "Checkout", route: "/checkout", kind: "form", title: "Checkout", journeys: [["Pay", ["Fill the address", "Pick delivery", "Pay"]]] },
  { area: "Shop", id: "done", name: "Order placed", route: "/orders/:id", kind: "done", journeys: [["See the order", ["See the number", "Keep shopping"]]] },
  { area: "Account", id: "signin", name: "Sign in", route: "/signin", kind: "form", title: "Sign in", journeys: [["Sign in", ["Type the email", "Type the password"]]] },
  { area: "Account", id: "settings", name: "Settings", route: "/settings", kind: "settings", journeys: [["Change the language", ["Open settings", "Pick Korean"]]], missing: true },
];

const FREE = "Free shipping";

/** Phone screenshots of a small shop app, drawn in the page so they look like the real thing. */
async function drawFrames(t, dir) {
  const specs = [
    ...SCREENS.filter((s) => !s.missing).map((s) => ({ key: s.id, kind: s.kind, title: s.title ?? s.name })),
    { key: "cart-after", kind: "cart", title: "Cart", banner: true },
    { key: "checkout-after", kind: "form", title: "Checkout", banner: true },
  ];
  const jpegs = await t.page.evaluate((specs) => {
    const W = 390;
    const H = 844;
    const hue = [12, 200, 140, 280, 40, 330];
    const out = {};
    for (const s of specs) {
      const c = document.createElement("canvas");
      c.width = W;
      c.height = H;
      const g = c.getContext("2d");
      const box = (x, y, w, h, r, fill) => {
        g.fillStyle = fill;
        g.beginPath();
        g.roundRect(x, y, w, h, r);
        g.fill();
      };
      const text = (str, x, y, size, color = "#17171c", weight = 500) => {
        g.fillStyle = color;
        g.font = `${weight} ${size}px -apple-system, "Helvetica Neue", sans-serif`;
        g.fillText(str, x, y);
      };
      g.fillStyle = "#ffffff";
      g.fillRect(0, 0, W, H);
      text("9:41", 28, 34, 15, "#17171c", 600);
      text(s.title, 24, 104, 30, "#17171c", 700);
      let y = 130;
      if (s.banner) {
        box(20, y, W - 40, 48, 12, "#e7f6ee");
        text("Free shipping on orders over $50", 36, y + 30, 14, "#17744a", 600);
        y += 64;
      }
      if (s.kind === "list") {
        box(20, y, W - 40, 40, 10, "#f1f1f3");
        text("Search", 36, y + 26, 14, "#8c8c96");
        y += 58;
        for (let i = 0; i < 6; i++) {
          const x = 20 + (i % 2) * 180;
          const yy = y + Math.floor(i / 2) * 210;
          box(x, yy, 170, 150, 14, `hsl(${hue[i]}, 55%, 86%)`);
          box(x + 50, yy + 40, 70, 70, 35, `hsl(${hue[i]}, 45%, 70%)`);
          text(["Linen shirt", "Field jacket", "Wool scarf", "Canvas tote", "Rain boots", "Knit cap"][i], x, yy + 174, 14);
          text(`$${[48, 120, 36, 24, 89, 18][i]}`, x, yy + 194, 13, "#62626b");
        }
      } else if (s.kind === "detail") {
        box(0, y, W, 330, 0, "hsl(200, 50%, 88%)");
        box(130, y + 90, 130, 150, 18, "hsl(200, 40%, 72%)");
        y += 360;
        text("Field jacket", 24, y, 22, "#17171c", 700);
        text("$120", 24, y + 30, 16, "#62626b");
        ["S", "M", "L", "XL"].forEach((sz, i) => {
          box(24 + i * 62, y + 54, 50, 40, 10, i === 1 ? "#17171c" : "#f1f1f3");
          text(sz, 42 + i * 62, y + 80, 15, i === 1 ? "#ffffff" : "#17171c", 600);
        });
        box(24, H - 110, W - 48, 54, 14, "#17171c");
        text("Add to cart", 140, H - 76, 17, "#ffffff", 600);
      } else if (s.kind === "cart") {
        for (let i = 0; i < 3; i++) {
          const yy = y + i * 92;
          box(20, yy, 72, 72, 12, `hsl(${hue[i + 1]}, 55%, 86%)`);
          text(["Field jacket", "Wool scarf", "Knit cap"][i], 108, yy + 28, 15, "#17171c", 600);
          text(`$${[120, 36, 18][i]}`, 108, yy + 52, 13, "#62626b");
          box(W - 116, yy + 20, 96, 32, 16, "#f1f1f3");
          text(`−   ${i === 0 ? 2 : 1}   +`, W - 100, yy + 41, 14);
        }
        y += 300;
        g.fillStyle = "#e7e7ea";
        g.fillRect(20, y, W - 40, 1);
        text("Subtotal", 24, y + 34, 15, "#62626b");
        text("$294", W - 70, y + 34, 15);
        text("Shipping", 24, y + 64, 15, "#62626b");
        text(s.banner ? "Free" : "$6", W - 70, y + 64, 15, s.banner ? "#17744a" : "#17171c", 600);
        text("Total", 24, y + 104, 18, "#17171c", 700);
        text(s.banner ? "$294" : "$300", W - 80, y + 104, 18, "#17171c", 700);
        box(24, H - 110, W - 48, 54, 14, "#17171c");
        text("Checkout", 150, H - 76, 17, "#ffffff", 600);
      } else if (s.kind === "form") {
        const fields = s.title === "Sign in" ? ["Email", "Password"] : ["Full name", "Address", "City", "Delivery"];
        fields.forEach((f, i) => {
          const yy = y + i * 86;
          text(f, 24, yy + 16, 13, "#62626b", 600);
          box(20, yy + 26, W - 40, 46, 10, "#f4f4f6");
          const values = s.title === "Sign in" ? ["jamie@shop.test", "••••••••"] : ["Jamie Park", "12 Harbor Rd", "Busan", s.banner ? "Standard · Free" : "Standard · $6"];
          text(values[i], 36, yy + 55, 15);
        });
        box(24, H - 110, W - 48, 54, 14, "#5b56d6");
        text(s.title === "Sign in" ? "Sign in" : "Pay $300", s.title === "Sign in" ? 160 : 150, H - 76, 17, "#ffffff", 600);
      } else if (s.kind === "done") {
        box(W / 2 - 48, 240, 96, 96, 48, "#e7f6ee");
        g.strokeStyle = "#17744a";
        g.lineWidth = 8;
        g.beginPath();
        g.moveTo(W / 2 - 22, 288);
        g.lineTo(W / 2 - 4, 306);
        g.lineTo(W / 2 + 26, 272);
        g.stroke();
        text("Thanks, Jamie", 112, 390, 24, "#17171c", 700);
        text("Order #10482 is on its way", 98, 420, 15, "#62626b");
        box(24, H - 110, W - 48, 54, 14, "#f1f1f3");
        text("Keep shopping", 130, H - 76, 17, "#17171c", 600);
      }
      out[s.key] = c.toDataURL("image/jpeg", 0.86).split(",")[1];
    }
    return out;
  }, specs);
  mkdirSync(dir, { recursive: true });
  for (const [key, b64] of Object.entries(jpegs)) writeFileSync(join(dir, `${key}.jpg`), Buffer.from(b64, "base64"));
}

const RUN = `import { copyFileSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
const dir = process.env.THREADLINE_RUN_DIR;
const plan = JSON.parse(readFileSync(new URL("./plan.json", import.meta.url), "utf8"))[process.env.THREADLINE_SCREEN];
const steps = [];
for (const j of plan.journeys) for (const s of j.steps) {
  const shot = steps.length + ".jpg";
  copyFileSync(s.frame, join(dir, shot));
  steps.push({ journey: j.name, name: s.name, status: s.status, detail: s.status === "fail" ? "The button stayed grey" : "", ms: 400, screenshot: shot });
}
writeFileSync(join(dir, "manifest.json"), JSON.stringify({ target: "Shop · iPhone 15", steps }));
console.log(steps.filter((s) => s.status === "pass").length + " of " + steps.length + " steps passed");
process.exit(steps.some((s) => s.status === "fail") ? 1 : 0);
`;

const journey = (name, steps, command) => ({ name, steps, pass_when: `${steps.at(-1)} works`, watch_out: "", command });

function mapOf(extra = {}) {
  const areas = [];
  for (const s of SCREENS) {
    const area = areas.find((a) => a.name === s.area) ?? (areas.push({ name: s.area, screens: [] }), areas.at(-1));
    const command = s.missing ? "node journeys/settings.mjs" : "node journeys/run.mjs";
    const journeys = s.journeys.map(([name, steps]) => journey(name, steps, command));
    area.screens.push({ id: s.id, name: s.name, route: s.route, files: [`src/${s.id}.js`], journeys: extra[s.id]?.(journeys) ?? journeys });
  }
  return { areas };
}

function planOf(frames, after = false) {
  const plan = {};
  for (const s of SCREENS.filter((x) => !x.missing)) {
    const frame = join(frames, `${after && (s.id === "cart" || s.id === "checkout") ? `${s.id}-after` : s.id}.jpg`);
    plan[s.id] = { journeys: s.journeys.map(([name, steps]) => ({ name, steps: steps.map((n) => ({ name: n, frame, status: n === s.fail ? "fail" : "pass" })) })) };
  }
  if (after) {
    plan.cart.journeys.push({ name: FREE, steps: ["Add $60 of items", "See Free shipping"].map((name) => ({ name, frame: join(frames, "cart-after.jpg"), status: "pass" })) });
    plan.checkout.journeys[0].steps.splice(1, 0, { name: "See Free delivery", frame: join(frames, "checkout-after.jpg"), status: "pass" });
  }
  return JSON.stringify(plan, null, 2) + "\n";
}

const AFTER_MAP = {
  cart: (js) => [...js, journey(FREE, ["Add $60 of items", "See Free shipping"], "node journeys/run.mjs")],
  checkout: (js) => js.map((j) => ({ ...j, steps: ["Fill the address", "See Free delivery", "Pick delivery", "Pay"] })),
};

/** Builds the shop and its history; returns the two features. */
export async function showcase(t) {
  const frames = join(t.work, `showcase-${Math.random().toString(36).slice(2, 8)}`);
  await drawFrames(t, frames);
  const files = { "threadline/map.json": mapOf(), "journeys/run.mjs": RUN, "journeys/plan.json": planOf(frames) };
  for (const s of SCREENS) files[`src/${s.id}.js`] = `export const screen = ${JSON.stringify(s.name)};\n`;
  const repo = t.fixture("shop", { files });
  await t.open(repo, { name: "map" });
  await t.until(async () => (await t.rpc("map.follow", { repo: t.repo })).follows, { what: "the map to follow the code" });

  await t.rpc("map.run_all", { repo: t.repo, scope: "all" });
  await t.until(async () => (await t.rpc("map.get", { repo: t.repo })).queue.batch?.finished_ms, { timeout: 60_000, what: "every screen to run" });

  writeFileSync(join(repo, "wishlist.html"), "<!doctype html><title>Wishlist</title>\n");
  writeFileSync(join(repo, "src/checkout.js"), "export const screen = \"Checkout\";\nexport const fields = 4;\n");
  git(repo, "add", "-A");
  git(repo, "commit", "-q", "-m", "Add a wishlist and tighten checkout");
  await t.until(async () => (await t.rpc("map.get", { repo: t.repo })).screens.some((s) => s.mark === "new"), { what: "the map to take in the commit" });

  t.scenario([
    { mode: "edit", match: "Free shipping", edits: { "src/cart.js": "export const freeOver = 50;\n", "threadline/map.json": JSON.stringify(mapOf(AFTER_MAP), null, 2) + "\n", "journeys/plan.json": planOf(frames, true) }, text: "Free shipping over $50 in the cart and checkout, with a journey for it." },
    { mode: "edit", match: "Wishlist heart", edits: { "src/products.js": "export const screen = \"Products\";\nexport const heart = true;\n" }, text: "A heart on each product." },
  ]);
  const ship = await t.feature("Free shipping over $50\nShow it in the cart and at checkout.");
  const heart = await t.feature("Wishlist heart on products\nTap the heart to save a product.");
  await t.rpc("qa.run_screens", { repo: t.repo, id: ship.id });
  await t.until(async () => {
    const s = await t.rpc("qa.screens", { repo: t.repo, id: ship.id });
    return !s.queue.current && s.queue.waiting.length === 0 && s.screens.every((x) => x.after && !x.after.running);
  }, { timeout: 60_000, what: "the feature's screens to run" });
  return { repo, ship, heart };
}

/** With MAP_SHOTS set, a 1440×900 screenshot in light and dark; `ready` puts the page back after the theme reloads it. */
export async function snap(t, name, ready) {
  const dir = process.env.MAP_SHOTS;
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  for (const theme of ["light", "dark"]) {
    await t.theme(theme);
    await ready();
    await t.page.waitForTimeout(600);
    await t.page.screenshot({ path: join(dir, `${name}-${theme}.png`) });
  }
  await t.theme("light");
  await ready();
}

/** Light and dark screenshots of the page as it stands, for states a reload would lose (a dialog, typed text). */
export async function snapHere(t, name) {
  const dir = process.env.MAP_SHOTS;
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  const was = await t.page.evaluate(() => document.documentElement.dataset.theme ?? "");
  const set = (id) => t.page.evaluate((v) => (v ? (document.documentElement.dataset.theme = v) : delete document.documentElement.dataset.theme), id);
  for (const theme of ["light", "dark"]) {
    await set(theme);
    await t.page.waitForTimeout(300);
    await t.page.screenshot({ path: join(dir, `${name}-${theme}.png`) });
  }
  await set(was);
}
