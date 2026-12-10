// Pages of Northwind, the sample shop of the rich fixture: screenshots for its map screens and the design options its features draft.

const CSS = `
*{box-sizing:border-box}body{margin:0;font:14px/1.5 -apple-system,BlinkMacSystemFont,"Inter","Segoe UI",sans-serif;color:#1d1d1f;background:#f7f6f3}
a{color:inherit;text-decoration:none}
.top{display:flex;align-items:center;gap:28px;height:64px;padding:0 40px;background:#fff;border-bottom:1px solid #e8e6e1}
.logo{font-weight:700;font-size:18px;letter-spacing:-.02em;display:flex;align-items:center;gap:8px}.logo i{width:22px;height:22px;border-radius:6px;background:#2f5d50;display:inline-block}
.nav{display:flex;gap:22px;color:#55534e}.nav b{color:#1d1d1f;font-weight:600}
.search{flex:1;max-width:340px;margin-left:auto;height:36px;border-radius:18px;background:#f1efea;display:flex;align-items:center;padding:0 14px;color:#8a877f}
.cart{display:flex;align-items:center;gap:6px;font-weight:600}.cart span{background:#2f5d50;color:#fff;border-radius:10px;padding:0 7px;font-size:12px}
.wrap{max-width:1120px;margin:0 auto;padding:32px 40px}
h1{font-size:30px;letter-spacing:-.02em;margin:0 0 6px}h2{font-size:18px;margin:0 0 12px}
.muted{color:#75726b}.small{font-size:12px}
.btn{display:inline-flex;align-items:center;justify-content:center;height:42px;padding:0 20px;border-radius:10px;background:#2f5d50;color:#fff;font-weight:600;border:0}
.btn.ghost{background:#fff;color:#1d1d1f;border:1px solid #dcd9d2}
.card{background:#fff;border:1px solid #e8e6e1;border-radius:14px;padding:20px}
.grid{display:grid;grid-template-columns:repeat(4,1fr);gap:20px}
.ph{border-radius:12px;aspect-ratio:4/5;background:linear-gradient(135deg,var(--a),var(--b))}
.p1{--a:#d9cbb4;--b:#b59b78}.p2{--a:#9fb8ad;--b:#5f8577}.p3{--a:#e6d3d1;--b:#c4938d}.p4{--a:#c9cfdc;--b:#7d8aa8}.p5{--a:#e9dfc4;--b:#cdb57a}.p6{--a:#cfd8c4;--b:#8ea27a}
.price{font-weight:600}
.field{height:42px;border:1px solid #dcd9d2;border-radius:10px;background:#fff;display:flex;align-items:center;padding:0 12px;color:#8a877f}
.label{font-size:12px;font-weight:600;color:#55534e;margin:12px 0 6px}
.row{display:flex;align-items:center;gap:12px}.between{justify-content:space-between}
.line{display:flex;gap:14px;align-items:center;padding:14px 0;border-bottom:1px solid #eeece7}
.thumb{width:64px;height:76px;border-radius:10px;flex:none}
.pill{display:inline-flex;align-items:center;height:26px;padding:0 10px;border-radius:13px;background:#eef3f0;color:#2f5d50;font-size:12px;font-weight:600}
.pill.warn{background:#fbefe2;color:#a4520f}
.two{display:grid;grid-template-columns:1.5fr 1fr;gap:28px;align-items:start}
.chip{height:34px;padding:0 14px;border-radius:9px;border:1px solid #dcd9d2;background:#fff;display:inline-flex;align-items:center;gap:6px;font-weight:500}
.chip.on{border-color:#2f5d50;box-shadow:inset 0 0 0 1px #2f5d50;background:#f2f7f4}
`;

const head = (title, { covers, extra = "" } = {}) =>
  `<!doctype html><html lang="en"><head><meta charset="utf-8"><title>${title}</title>` +
  (covers ? `<meta name="threadline:covers" content="${covers}">` : "") +
  `<meta name="threadline:reference" content="src/checkout/Checkout.tsx"><style>${CSS}${extra}</style></head><body>`;

const top = (active, count = 2) =>
  `<header class="top"><a class="logo"><i></i>Northwind</a><nav class="nav">${["Women", "Men", "Home", "Journal"].map((n) => (n === active ? `<b>${n}</b>` : `<a>${n}</a>`)).join("")}</nav><div class="search">Search linen, wool, candles…</div><a>Account</a><a class="cart">Bag <span>${count}</span></a></header>`;

const product = (cls, name, price, note = "") => `<div><div class="ph ${cls}"></div><div class="row between" style="margin-top:10px"><b>${name}</b><span class="price">${price}</span></div><div class="muted small">${note}</div></div>`;

const summary = (rows, total, extra = "") =>
  `<aside class="card"><h2>Order summary</h2>${rows.map(([a, b]) => `<div class="row between" style="padding:6px 0"><span class="muted">${a}</span><span>${b}</span></div>`).join("")}${extra}<div class="row between" style="padding:12px 0 16px;border-top:1px solid #eeece7;margin-top:8px"><b>Total</b><b>${total}</b></div><a class="btn" style="width:100%">Continue to payment</a></aside>`;

const lines = () =>
  [
    ["p1", "Merino crew sweater", "Oat · M", "$128"],
    ["p2", "Linen throw", "Sage · 130×170", "$86"],
  ]
    .map(([c, n, v, p]) => `<div class="line"><div class="thumb ph ${c}"></div><div style="flex:1"><b>${n}</b><div class="muted small">${v}</div><div class="small muted">Qty 1</div></div><span class="price">${p}</span></div>`)
    .join("");

/** The running app, one page per map screen. */
export const screens = {
  home: () =>
    head("Northwind") + top("Women") +
    `<div class="wrap"><section class="card" style="display:grid;grid-template-columns:1.2fr 1fr;gap:0;padding:0;overflow:hidden;margin-bottom:28px"><div style="padding:44px"><span class="pill">Autumn edit</span><h1 style="font-size:40px;margin-top:14px">Layers for the long walk home</h1><p class="muted" style="max-width:380px">Merino, waxed cotton and linen in colours taken from the coast. Free returns for 60 days.</p><a class="btn">Shop the edit</a></div><div class="ph p2" style="border-radius:0;aspect-ratio:auto"></div></section>` +
    `<div class="row between"><h2>New this week</h2><a class="muted">See all</a></div><div class="grid">${product("p1", "Merino crew", "$128", "4 colours")}${product("p3", "Waxed jacket", "$240", "New")}${product("p5", "Linen shirt", "$92", "Back in stock")}${product("p4", "Wool beanie", "$38", "2 colours")}</div></div></body></html>`,
  product: () =>
    head("Merino crew sweater · Northwind") + top("Women") +
    `<div class="wrap"><div class="muted small" style="margin-bottom:14px">Women / Knitwear / Merino crew</div><div class="two"><div class="ph p1" style="aspect-ratio:1/1"></div><div><h1>Merino crew sweater</h1><div class="price" style="font-size:20px">$128</div><p class="muted">Extra-fine merino from a single farm in Otago. Light enough for spring, warm enough for October.</p><div class="label">Colour · Oat</div><div class="row"><span class="chip on">Oat</span><span class="chip">Sage</span><span class="chip">Ink</span></div><div class="label">Size</div><div class="row"><span class="chip">XS</span><span class="chip">S</span><span class="chip on">M</span><span class="chip">L</span><span class="chip">XL</span></div><div class="row" style="margin-top:22px"><a class="btn" style="flex:1">Add to bag</a><a class="btn ghost">Save</a></div><p class="small muted" style="margin-top:14px">Free delivery over $100 · Returns within 60 days</p></div></div></div></body></html>`,
  search: () =>
    head("Search · Northwind") + top("") +
    `<div class="wrap"><div class="field" style="height:48px;font-size:16px;color:#1d1d1f">linen</div><div class="row" style="margin:16px 0 22px"><span class="chip on">All 24</span><span class="chip">Women 11</span><span class="chip">Home 9</span><span class="chip">Men 4</span><span class="muted small" style="margin-left:auto">Sort · Relevance</span></div><div class="grid">${product("p5", "Linen shirt", "$92")}${product("p2", "Linen throw", "$86")}${product("p6", "Linen apron", "$48")}${product("p3", "Linen pillowcase", "$34")}</div></div></body></html>`,
  cart: () =>
    head("Bag · Northwind") + top("") +
    `<div class="wrap"><h1>Your bag</h1><p class="muted">2 items · Free delivery unlocked</p><div class="two"><div class="card">${lines()}<div class="row" style="padding-top:16px"><div class="field" style="flex:1">Gift card or code</div><a class="btn ghost">Apply</a></div></div>${summary([["Subtotal", "$214"], ["Delivery", "Free"], ["Tax", "$17.12"]], "$231.12")}</div></div></body></html>`,
  checkout: () =>
    head("Checkout · Northwind") + top("") +
    `<div class="wrap"><h1>Checkout</h1><div class="two"><div class="card"><h2>Delivery address</h2><div class="row"><div style="flex:1"><div class="label">First name</div><div class="field">Mina</div></div><div style="flex:1"><div class="label">Last name</div><div class="field">Park</div></div></div><div class="label">Address</div><div class="field">88 Harbour Street, Apt 4</div><div class="row"><div style="flex:1"><div class="label">City</div><div class="field">Portland</div></div><div style="flex:1"><div class="label">Postcode</div><div class="field">97209</div></div></div><h2 style="margin-top:24px">Payment</h2><div class="field">•••• •••• •••• 4242</div></div>${summary([["Subtotal", "$214"], ["Delivery", "Free"], ["Tax", "$17.12"]], "$231.12")}</div></div></body></html>`,
  order: () =>
    head("Order confirmed · Northwind") + top("", 0) +
    `<div class="wrap" style="max-width:720px"><div class="card" style="text-align:center;padding:40px"><span class="pill">Order NW-20418</span><h1 style="margin-top:14px">Thanks, Mina</h1><p class="muted">We’ll email you when it ships. Usually within 2 working days.</p><div class="row" style="justify-content:center;gap:28px;margin:22px 0"><span><b>Placed</b><div class="small muted">Today 14:02</div></span><span class="muted">→</span><span class="muted"><b>Packed</b><div class="small">Tomorrow</div></span><span class="muted">→</span><span class="muted"><b>Delivered</b><div class="small">Fri 14 Nov</div></span></div><a class="btn ghost">View order</a></div><div class="card" style="margin-top:18px">${lines()}</div></div></body></html>`,
  signin: () =>
    head("Sign in · Northwind") + top("", 0) +
    `<div class="wrap" style="max-width:420px;padding-top:70px"><div class="card" style="padding:32px"><h1 style="font-size:24px">Sign in</h1><p class="muted">Track orders and check out faster.</p><div class="label">Email</div><div class="field">mina@example.com</div><div class="label">Password</div><div class="field">••••••••••</div><a class="btn" style="width:100%;margin-top:20px">Sign in</a><p class="small muted" style="text-align:center;margin-top:14px">New here? <b>Create an account</b></p></div></div></body></html>`,
  orders: () =>
    head("Orders · Northwind") + top("") +
    `<div class="wrap"><h1>Your orders</h1><p class="muted">Since March 2024</p><div class="card">${[
      ["NW-20418", "Today", "Packing", "$231.12", "p1"],
      ["NW-19877", "12 Oct", "Delivered", "$92.00", "p5"],
      ["NW-18802", "28 Aug", "Delivered", "$164.00", "p2"],
      ["NW-17345", "3 Jul", "Returned", "$38.00", "p4"],
    ]
      .map(([n, d, s, p, c]) => `<div class="line"><div class="thumb ph ${c}"></div><div style="flex:1"><b>${n}</b><div class="muted small">${d} · ${p}</div></div><span class="pill ${s === "Returned" ? "warn" : ""}">${s}</span><a class="btn ghost" style="height:34px">Buy again</a></div>`)
      .join("")}</div></div></body></html>`,
};

const slotCss = `.days{display:flex;gap:10px;margin:8px 0 16px}.day{width:76px;padding:10px 0;border:1px solid #dcd9d2;border-radius:12px;text-align:center;background:#fff}.day b{display:block;font-size:20px}.day.on{border-color:#2f5d50;box-shadow:inset 0 0 0 1px #2f5d50;background:#f2f7f4}.slots{display:grid;grid-template-columns:repeat(3,1fr);gap:10px}.slot{border:1px solid #dcd9d2;border-radius:10px;padding:10px 12px;background:#fff}.slot.on{border-color:#2f5d50;box-shadow:inset 0 0 0 1px #2f5d50;background:#f2f7f4}.slot.off{color:#b3b0a8;background:#f6f5f2}.cal{display:grid;grid-template-columns:repeat(7,1fr);gap:6px;text-align:center}.cal span{padding:8px 0;border-radius:8px}.cal .on{background:#2f5d50;color:#fff}.cal .off{color:#c4c1b9}.radio{display:flex;gap:12px;align-items:center;padding:12px 14px;border:1px solid #dcd9d2;border-radius:10px;margin-bottom:8px;background:#fff}.radio i{width:16px;height:16px;border-radius:50%;border:1.5px solid #8a877f}.radio.on{border-color:#2f5d50;background:#f2f7f4}.radio.on i{border:5px solid #2f5d50}`;

const checkoutWith = (title, covers, delivery) =>
  head(title, { covers, extra: slotCss }) + top("") +
  `<div class="wrap"><h1>Checkout</h1><div class="two"><div class="card"><h2>Delivery address</h2><div class="field" style="color:#1d1d1f">Mina Park · 88 Harbour Street, Apt 4, Portland 97209</div><h2 style="margin-top:24px">When should it arrive?</h2>${delivery}</div>${summary([["Subtotal", "$214"], ["Delivery", "$6 · Thu 13 Nov, 9–12"], ["Tax", "$17.12"]], "$237.12")}</div></div></body></html>`;

const cartWith = (title, covers, coupon) =>
  head(title, { covers }) + top("") +
  `<div class="wrap"><h1>Your bag</h1><p class="muted">2 items</p><div class="two"><div class="card">${lines()}${coupon}</div>${summary([["Subtotal", "$214"], ["AUTUMN15", "−$32.10"], ["Delivery", "Free"]], "$181.90")}</div></div></body></html>`;

const payWith = (title, covers, pay) =>
  head(title, { covers }) + top("") +
  `<div class="wrap"><h1>Checkout</h1><div class="two"><div class="card"><h2>Payment</h2>${pay}</div>${summary([["Subtotal", "$214"], ["Delivery", "Free"], ["Tax", "$17.12"]], "$231.12")}</div></div></body></html>`;

const gate = (title, covers, body) => head(title, { covers }) + top("", 2) + `<div class="wrap" style="max-width:880px;padding-top:56px">${body}</div></body></html>`;

/** Three options per feature, as the design agent would draw them. */
export const options = {
  guest: {
    A: () => gate("A · Email only", "1", `<div class="card" style="max-width:440px;margin:0 auto;padding:32px"><h1 style="font-size:24px">Where should we send the receipt?</h1><div class="label">Email</div><div class="field">mina@example.com</div><a class="btn" style="width:100%;margin-top:18px">Continue to delivery</a><p class="small muted" style="text-align:center;margin-top:12px">Have an account? <b>Sign in</b></p></div>`),
    B: () => gate("B · Sign in first", "1,2", `<div class="card" style="max-width:440px;margin:0 auto;padding:32px"><h1 style="font-size:24px">Sign in to check out</h1><div class="label">Email</div><div class="field">mina@example.com</div><div class="label">Password</div><div class="field">••••••••</div><a class="btn" style="width:100%;margin-top:18px">Sign in</a><a class="btn ghost" style="width:100%;margin-top:10px">Continue as a guest</a></div>`),
    C: () => gate("C · Side by side", "1,2", `<div class="row" style="align-items:stretch;gap:20px"><div class="card" style="flex:1;padding:28px"><h2>New here?</h2><p class="muted">Check out with just your email. Make an account after, with one tap.</p><div class="label">Email</div><div class="field">mina@example.com</div><a class="btn" style="width:100%;margin-top:18px">Continue as a guest</a></div><div class="card" style="flex:1;padding:28px"><h2>Welcome back</h2><div class="label">Email</div><div class="field">Email</div><div class="label">Password</div><div class="field">Password</div><a class="btn ghost" style="width:100%;margin-top:18px">Sign in</a></div></div>`),
  },
  slots: {
    A: () =>
      checkoutWith("A · Day strip", "1,2,3", `<div class="days">${[["Wed", 12, ""], ["Thu", 13, "on"], ["Fri", 14, ""], ["Sat", 15, ""], ["Mon", 17, ""]].map(([d, n, c]) => `<div class="day ${c}"><span class="small muted">${d}</span><b>${n}</b></div>`).join("")}</div><div class="slots">${[["9–12", "$6", "on"], ["12–15", "$6", ""], ["15–18", "$6", ""], ["18–21", "$9", ""], ["7–9", "Full", "off"], ["Any time", "Free", ""]].map(([a, b, c]) => `<div class="slot ${c}"><b>${a}</b><div class="small muted">${b}</div></div>`).join("")}</div><p class="small muted" style="margin-top:12px">Slots fill up. We hold yours for 15 minutes.</p>`),
    B: () =>
      checkoutWith("B · Calendar", "1,3", `<div class="row" style="align-items:start;gap:24px"><div style="flex:1"><div class="row between"><b>November</b><span class="muted">‹ ›</span></div><div class="cal small muted" style="margin-top:8px">${["M", "T", "W", "T", "F", "S", "S"].map((d) => `<span>${d}</span>`).join("")}</div><div class="cal">${Array.from({ length: 21 }, (_, i) => i + 3).map((n) => `<span class="${n === 13 ? "on" : n < 12 ? "off" : ""}">${n}</span>`).join("")}</div></div><div style="width:200px">${["9–12", "12–15", "15–18", "18–21"].map((s, i) => `<div class="radio ${i === 0 ? "on" : ""}"><i></i>${s}</div>`).join("")}</div></div>`),
    C: () =>
      checkoutWith("C · Next slots", "1,2", `${[["Tomorrow, 9–12", "$6", "on"], ["Tomorrow, 18–21", "$9", ""], ["Fri 14 Nov, 12–15", "$6", ""], ["Any day this week", "Free", ""]].map(([a, b, c]) => `<div class="radio ${c}"><i></i><span style="flex:1">${a}</span><span class="muted">${b}</span></div>`).join("")}<a class="muted small">More days</a>`),
  },
  coupon: {
    A: () => cartWith("A · Inline field", "1,2,3", `<div class="row" style="padding-top:16px"><div class="field" style="flex:1;color:#1d1d1f">AUTUMN15</div><a class="btn ghost">Applied</a></div><p class="small" style="color:#2f5d50">AUTUMN15 · 15% off knitwear · −$32.10</p>`),
    B: () => cartWith("B · Code drawer", "1,3", `<details open style="padding-top:16px"><summary><b>Have a code?</b></summary><div class="row" style="margin-top:10px"><div class="field" style="flex:1">Enter code</div><a class="btn">Apply</a></div></details>`),
    C: () => cartWith("C · Saved offers", "2,3", `<div style="padding-top:16px"><b>Offers for you</b>${["AUTUMN15 · 15% off knitwear", "FREESHIP · Free delivery"].map((o, i) => `<div class="radio ${i === 0 ? "on" : ""}" style="margin-top:8px"><i></i>${o}</div>`).join("")}</div>`),
  },
  cards: {
    A: () => payWith("A · Saved cards first", "1,2", `${[["Visa •••• 4242", "Expires 08/27", "on"], ["Mastercard •••• 5100", "Expires 01/26", ""]].map(([a, b, c]) => `<div class="radio ${c}"><i></i><span style="flex:1"><b>${a}</b><div class="small muted">${b}</div></span></div>`).join("")}<a class="muted small">Use a new card</a>`),
    B: () => payWith("B · Card tiles", "1", `<div class="row">${["4242", "5100"].map((n, i) => `<div class="card" style="flex:1;${i === 0 ? "border-color:#2f5d50;box-shadow:inset 0 0 0 1px #2f5d50" : ""}"><b>•••• ${n}</b><div class="small muted">Default</div></div>`).join("")}</div>`),
    C: () => payWith("C · Remember toggle", "2", `<div class="field">Card number</div><label class="row small" style="margin-top:12px"><input type="checkbox" checked> Save this card for next time</label>`),
  },
};

options.slots2 = {
  A: () => options.slots.A().replace("<title>A · Day strip</title>", "<title>A · Day strip, prices on tiles</title>").replace("Slots fill up. We hold yours for 15 minutes.", "Prices shown per slot. We hold yours for 15 minutes."),
  B: () => options.slots.B().replace("<title>B · Calendar</title>", "<title>B · Week view</title>"),
  C: () => options.slots.C().replace("<title>C · Next slots</title>", "<title>C · Next slots, grouped by day</title>"),
};
