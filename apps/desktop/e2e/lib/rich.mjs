// The rich fixture: Northwind, a shop with 8 mapped screens, screenshots, docs and features at every stage.
//   const nw = await richShop(t)  →  { repo, ids: { shipped, building, design, spec, draft, ready } }
import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { FAKES } from "./paths.mjs";
import { options, screens } from "./northwind.mjs";

const AREAS = [
  { name: "Storefront", screens: [["home", "Home", "/", ["src/home"]], ["product", "Product", "/products/[id]", ["src/product"]], ["search", "Search", "/search", ["src/search"]]] },
  { name: "Checkout", screens: [["cart", "Cart", "/cart", ["src/cart"]], ["checkout", "Checkout", "/checkout", ["src/checkout"]], ["order", "Order confirmation", "/orders/[id]", ["src/orders/confirm"]]] },
  { name: "Account", screens: [["signin", "Sign in", "/signin", ["src/account/signin"]], ["orders", "Order history", "/account/orders", ["src/account/orders"]]] },
];

const JOURNEYS = {
  home: [["Open the edit", ["Open /", "Press Shop the edit"], "The edit lists 12 products"]],
  product: [["Add a size to the bag", ["Open a product", "Pick size M", "Press Add to bag"], "The bag shows 1 more item"]],
  search: [["Search for linen", ["Type linen", "Press Enter"], "Results list linen items first"]],
  cart: [["Change quantity", ["Open the bag", "Set quantity to 2"], "The total doubles"], ["Remove an item", ["Open the bag", "Press Remove"], "The line goes and the total drops"]],
  checkout: [["Pay with a card", ["Open checkout", "Fill the address", "Pay with 4242"], "The order confirmation opens"]],
  order: [["See the confirmation", ["Finish a checkout"], "The order number and delivery date show"]],
  signin: [["Sign in", ["Open /signin", "Enter email and password"], "The account menu shows Mina"]],
  orders: [["Buy again", ["Open orders", "Press Buy again on NW-19877"], "The linen shirt is in the bag"]],
};

const FAILING = new Set(["search"]);

const DOCS = {
  "README.md": "# Northwind\n\nThe Northwind web shop: storefront, checkout and accounts.\n\n- `npm start` serves it on port 4173.\n- `npm test` runs the checks.\n\nSee [architecture](docs/architecture.md) and the [deploy runbook](docs/runbooks/deploy.md).\n",
  "CHANGELOG.md": "# Changelog\n\n## 2.14.0\n- Saved cards at checkout\n- Faster product images\n\n## 2.13.2\n- Fix: the bag count lagged after removing an item\n",
  "docs/architecture.md": "# Architecture\n\nA server-rendered storefront with a small client for the bag and checkout.\n\n## Parts\n\n| Part | Where | Owns |\n|---|---|---|\n| Storefront | `src/home`, `src/product`, `src/search` | Browsing |\n| Checkout | `src/cart`, `src/checkout` | Bag, payment |\n| Accounts | `src/account` | Sign in, orders |\n\nPayments go through the payments service; card numbers never touch our servers.\n",
  "docs/runbooks/deploy.md": "# Deploy\n\n1. Merge to `main`.\n2. CI builds and deploys to staging.\n3. Check the smoke run, then promote.\n\nRoll back with `npm run rollback -- <version>`.\n",
  "docs/runbooks/incidents.md": "# Incidents\n\nWho to call and what to check first when checkout fails.\n",
  "docs/decisions/0007-payments-provider.md": "# 0007 · Payments provider\n\nWe keep cards with the payments provider and store only a token and the last four digits.\n",
  "docs/design/system.md": "# Design system\n\nTokens live in `src/styles/tokens.css`. Green `#2f5d50` is the one accent; everything else is warm grey.\n",
  "docs/design/checkout.md": "# Checkout screens\n\nHow the bag, checkout and confirmation fit together.\n",
  "docs/notes/gift-wrap.md": "# Gift wrapping\n\nNotes from the support team on wrapping requests.\n",
};

const SRC = {
  "src/home/Home.tsx": "export function Home() {\n  return null;\n}\n",
  "src/product/Product.tsx": "export function Product() {\n  return null;\n}\n",
  "src/search/Search.tsx": "export function Search() {\n  return null;\n}\n",
  "src/cart/Cart.tsx": "export function Cart() {\n  return null;\n}\n",
  "src/cart/total.ts": "export const total = (lines) => lines.reduce((n, l) => n + l.price * l.qty, 0);\n",
  "src/checkout/Checkout.tsx": "export function Checkout() {\n  return null;\n}\n",
  "src/orders/confirm/Confirm.tsx": "export function Confirm() {\n  return null;\n}\n",
  "src/account/signin/SignIn.tsx": "export function SignIn() {\n  return null;\n}\n",
  "src/account/orders/Orders.tsx": "export function Orders() {\n  return null;\n}\n",
  "src/styles/tokens.css": ":root {\n  --accent: #2f5d50;\n  --ink: #1d1d1f;\n  --paper: #f7f6f3;\n}\n",
};

export const SPECS = {
  slots: `Pick a delivery slot at checkout

## Problem
Customers can't say when an order arrives, so 1 in 9 deliveries fails on the first try and support spends hours rebooking.

## Who it's for
Customers checking out with home delivery.

## Done when
- Checkout shows the next 5 delivery days with their time slots
- A full slot can't be picked and says it's full
- The picked slot and its price show in the order summary

## Out of scope
- Changing the slot after the order is placed
- Store pick-up

## Screens
- Checkout
- Order confirmation

## Journeys
- Pick a slot: open checkout, pick Thursday 9–12, pay; the confirmation shows Thursday 9–12

## Risks
- The courier's slot feed is slow at peak; cache it for 5 minutes

## Decisions
- Slots are held for 15 minutes once picked
`,
  coupon: `Apply coupon codes in the cart

## Problem
Codes from the newsletter only work at the last step, so people abandon the bag when they can't see the discount.

## Who it's for
Customers with a promo code from email or a partner.

## Done when
- A code can be entered in the bag and applies at once
- The discount shows as its own line in the summary
- An expired or unknown code says why and keeps the bag as it was
- Removing the code restores the total

## Out of scope
- Stacking more than one code

## Screens
- Cart
- Checkout

## Journeys
- Apply a code: open the bag, enter AUTUMN15; the total drops by 15% on knitwear

## Risks
- Codes are case-sensitive in the old pricing service

## Decisions
- One code per order
- Codes are matched without case
`,
  cards: `Save cards for faster checkout

## Problem
Returning customers type their card every time; mobile checkout takes 3 minutes on average.

## Who it's for
Signed-in customers who bought before.

## Done when
- A signed-in customer can save a card at checkout
- Saved cards show first, newest first, with their last four digits

## Out of scope
- Wallets (Apple Pay, Google Pay)

## Screens
- Checkout
- Sign in

## Journeys
- Pay with a saved card: sign in, open checkout, pick •••• 4242, pay; the confirmation opens

## Decisions
- Only a token and the last four digits are stored
`,
  stock: `Low-stock alerts on product pages

## Problem
People find out an item sold out only after they reach checkout.

## Who it's for
Shoppers looking at items with fewer than 5 left.

## Done when
- A product with fewer than 5 left says how many are left
- Sold-out sizes are greyed out in the size picker

## Out of scope
- Back-in-stock emails

## Screens
- Product

## Journeys
- See low stock: open a product with 3 left; it says "Only 3 left"

## Risks
- Stock counts lag the warehouse by up to 10 minutes
`,
  reorder: `Buy again from order history

## Problem
Regulars reorder the same basics but have to search for each one.

## Done when
- Each past order has Buy again
- Buy again adds the items that are still in stock to the bag

## Screens
- Order history
- Cart
`,
  search: "Search suggestions as you type",
  guest: `Check out as a guest

## Problem
A third of first-time buyers leave at the sign-in wall.

## Who it's for
First-time customers who don't want an account yet.

## Done when
- Checkout works with only an email address
- After paying, a guest can make an account with one tap

## Out of scope
- Guest order tracking without the email link

## Screens
- Sign in
- Checkout

## Decisions
- Guest orders link to an account later by email
`,
};

const dir = (title) =>
  title
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .split("-")
    .filter(Boolean)
    .slice(0, 5)
    .join("-");

const draftRule = (spec, set, text, round = 1) => {
  const d = `threadline/designs/${dir(spec.split("\n")[0])}/v${round}`;
  return { mode: "edit", match: "You are designing", once: true, sleep_ms: 50, usage: { input: 18_400, output: 6_200 }, cost: 0.21, edits: Object.fromEntries(Object.entries(options[set]).map(([k, page]) => [`${d}/${k}.html`, page()])), text, result: text };
};

async function renderFrames(t) {
  const out = join(t.work, "frames");
  const page = await t.context.newPage();
  await page.setViewportSize({ width: 1280, height: 800 });
  for (const [id, html] of Object.entries(screens)) {
    mkdirSync(join(out, id), { recursive: true });
    await page.setContent(html());
    await page.screenshot({ path: join(out, id, "0.jpg"), type: "jpeg", quality: 82 });
  }
  await page.close();
  return out;
}

function mapOf(frames) {
  return {
    areas: AREAS.map((a) => ({
      name: a.name,
      screens: a.screens.map(([id, name, route, files]) => ({
        id,
        name,
        route,
        files,
        journeys: JOURNEYS[id].map(([jn, steps, pass]) => ({ name: jn, steps, pass_when: pass, watch_out: "", command: `node ${join(FAKES, "journey.mjs")} ${FAILING.has(id) ? "fail" : "pass"} ${steps.length} 30 --frames ${join(frames, id)}` })),
      })),
    })),
  };
}

const send = (t, id, text) => t.rpc("message.send", { repo: t.repo, id, text, agent: null, allow_commands: null, attachments: [] });

/** Builds Northwind and opens it. `stages: false` stops after the map runs (no features). */
/** `tidy` turns on looking for clean-ups without asking, which setup leaves off. */
export async function richShop(t, { stages = true, tidy = false } = {}) {
  const frames = await renderFrames(t);
  const repo = t.fixture("shop", { files: { ...DOCS, ...SRC, "threadline/map.json": mapOf(frames), "threadline/config.json": { agent: "claude_code", checks: "npm test", ...(tidy ? { tidy_auto: true } : {}) } }, drop: ["docs/checkout.md"] });
  await t.open(repo);
  for (const a of AREAS) for (const [id] of a.screens) await t.rpc("map.run", { repo: t.repo, screen: id });
  await t.until(async () => {
    const runs = await Promise.all(AREAS.flatMap((a) => a.screens.map(([id]) => t.rpc("map.runs", { repo: t.repo, screen: id, feature: null }))));
    return runs.every((r) => r.length > 0 && r.every((x) => x.finished_ms));
  }, { timeout: 60_000, what: "the map runs" });
  if (!stages) return { repo, ids: {} };

  const ids = {};
  const feature = async (key, { approve = true } = {}) => {
    let f = await t.rpc("feature.create", { repo: t.repo, description: SPECS[key] });
    if (approve) f = await t.rpc("spec.approve", { repo: t.repo, id: f.id });
    return f.id;
  };
  const design = async (id, key, set, text, round = 1, brief = "") => {
    t.scenario([draftRule(SPECS[key], set, text, round)]);
    await t.rpc("design.start", { repo: t.repo, id, brief, allow_commands: null, references: null });
    await t.idle(id);
  };
  const build = async (id, rule, message = "Build it") => {
    t.scenario([{ mode: "edit", sleep_ms: 50, usage: { input: 46_800, output: 3_100 }, cost: 0.64, result: rule.text, ...rule }]);
    await send(t, id, message);
    await t.idle(id);
  };

  ids.cards = await feature("cards");
  await design(ids.cards, "cards", "cards", "A puts saved cards first. B shows them as tiles. C only adds a remember switch.");
  await t.rpc("design.approve", { repo: t.repo, id: ids.cards, round: 1, key: "A" });
  await build(ids.cards, {
    plan: ["Store card tokens", "Show saved cards first", "Add the save switch"],
    plan_done: ["completed", "completed", "completed"],
    step_ms: 120,
    tools: [{ name: "Read", target: "src/checkout/Checkout.tsx", first: true }, { name: "Bash", target: "npm test" }],
    edits: { "src/checkout/SavedCards.tsx": "export function SavedCards() {\n  return null;\n}\n", "src/checkout/Checkout.tsx": "import { SavedCards } from './SavedCards';\nexport function Checkout() {\n  return SavedCards();\n}\n" },
    text: 'Saved cards show first at checkout.\n```criteria\n[{"criterion":"A signed-in customer can save a card at checkout","status":"done"},{"criterion":"Saved cards show first, newest first, with their last four digits","status":"done"}]\n```',
  });
  await t.rpc("ship.run", { repo: t.repo, id: ids.cards, method: "merge", text: null }).catch(() => undefined);

  ids.coupon = await feature("coupon");
  await design(ids.coupon, "coupon", "coupon", "A keeps the field inline. B tucks it in a drawer. C lists saved offers.");
  await t.rpc("design.approve", { repo: t.repo, id: ids.coupon, round: 1, key: "A" });
  await build(ids.coupon, {
    plan: ["Read the pricing service", "Add the code field to the bag", "Show the discount line", "Handle expired codes", "Run the cart checks"],
    step_ms: 320,
    plan_done: ["completed", "completed", "completed", "in_progress", "pending"],
    tools: [
      { name: "Read", target: "src/cart/Cart.tsx", first: true },
      { name: "Read", target: "src/cart/total.ts", first: true },
      { name: "Grep", target: "discount|coupon", first: true },
      { name: "Read", target: "docs/architecture.md", first: true },
      { name: "Bash", target: "npm test -- cart" },
      { name: "Bash", target: "npx tsc --noEmit" },
    ],
    edits: {
      "src/cart/Coupon.tsx": "export function Coupon() {\n  return null;\n}\n\nexport const label = (code) => code.toUpperCase();\n",
      "src/cart/total.ts": "export const total = (lines, off = 0) => lines.reduce((n, l) => n + l.price * l.qty, 0) * (1 - off);\n",
      "src/cart/codes.ts": "export const codes = { AUTUMN15: 0.15 };\nexport const find = (c) => codes[c.toUpperCase()];\n",
      "src/cart/Cart.tsx": "import { Coupon } from './Coupon';\nexport function Cart() {\n  return Coupon();\n}\n",
      "tests/coupon.check.mjs": "console.log('coupon ok');\n",
    },
    text: 'The code field is in the bag and the discount shows as its own line. Expired codes still need their message.\n```criteria\n[{"criterion":"A code can be entered in the bag and applies at once","status":"done"},{"criterion":"The discount shows as its own line in the summary","status":"done"},{"criterion":"An expired or unknown code says why and keeps the bag as it was","status":"partial","note":"Unknown codes say so; expired ones don\'t yet"},{"criterion":"Removing the code restores the total","status":"todo"}]\n```',
  });

  ids.slots = await feature("slots");
  await design(ids.slots, "slots", "slots", "A is a strip of days with slot tiles. B is a month calendar. C lists the next slots.");
  await design(ids.slots, "slots", "slots2", "Prices now sit on each slot. B shows one week at a time. C groups the slots by day.", 2, "Show the price on every slot, and keep it to one week");
  await t.rpc("design.pin_add", { repo: t.repo, id: ids.slots, round: 2, key: "A", x: 420, y: 330, text: "Full slots stay visible so people see why they can’t pick them" });
  await t.rpc("design.pin_add", { repo: t.repo, id: ids.slots, round: 2, key: "B", x: 300, y: 420, text: "Next week is a tap away; check people find it" });

  const gaps = '```questions\n[{"id":"q1","question":"What counts as low stock for items sold in sizes?","options":["Fewer than 5 in the picked size","Fewer than 5 across all sizes"]},{"id":"q2","question":"Should sold-out sizes stay in the picker?","options":["Yes, greyed out","No, hide them"]}]\n```';
  const drafted = `I drafted the spec from your request. Two things need you.\n\`\`\`spec\n${SPECS.stock}\`\`\`\n${gaps}`;
  let stock = await t.rpc("feature.create", { repo: t.repo, description: SPECS.stock.split("\n")[0] });
  ids.stock = stock.id;
  t.scenario([{ mode: "plan", once: true, text: drafted, result: drafted }]);
  if (process.env.RICH_NO_DRAFT === "1") {
    await t.rpc("spec.edit", { repo: t.repo, id: ids.stock, body: SPECS.stock });
    stock = await t.rpc("spec.review", { repo: t.repo, id: ids.stock });
  } else stock = await t.rpc("spec.draft", { repo: t.repo, id: ids.stock });
  await t.idle(ids.stock);

  ids.reorder = await feature("reorder");
  await build(ids.reorder, { edits: { "src/account/orders/BuyAgain.tsx": "export function BuyAgain() {\n  return null;\n}\n" }, text: 'Buy again is on each order.\n```criteria\n[{"criterion":"Each past order has Buy again","status":"done"},{"criterion":"Buy again adds the items that are still in stock to the bag","status":"done"}]\n```' });

  ids.search = await feature("search", { approve: false });
  ids.guest = await feature("guest");
  await design(ids.guest, "guest", "guest", "A asks for an email only. B offers sign-in first. C puts guest and sign-in side by side.");
  await t.rpc("design.approve", { repo: t.repo, id: ids.guest, round: 1, key: "C" });
  return { repo, ids };
}
