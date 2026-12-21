// Design options a stand-in agent draws: a checkout screen that takes every colour, size and radius from CSS variables,
// so the same file renders under another design set, and has enough layers to watch it come together.

const TOKENS = {
  "--color-brand": "#4f46e5",
  "--color-brand-hover": "#4338ca",
  "--color-on-brand": "#ffffff",
  "--color-text": "#17181c",
  "--color-text-muted": "#5c5f6a",
  "--color-border": "#e3e4e8",
  "--color-surface": "#ffffff",
  "--color-surface-alt": "#f5f5f7",
  "--color-success": "#17744a",
  "--font-sans": "-apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif",
  "--text-body": "14px",
  "--text-title": "22px",
  "--radius": "12px",
  "--radius-control": "8px",
  "--space": "8px",
};

const css = (tokens) => `
    :root { ${Object.entries(tokens).map(([k, v]) => `${k}: ${v};`).join(" ")} }
    * { box-sizing: border-box; }
    body { margin: 0; font: var(--text-body)/1.5 var(--font-sans); color: var(--color-text); background: var(--color-surface-alt); }
    .topbar { display: flex; align-items: center; gap: calc(var(--space) * 2); height: 56px; padding: 0 calc(var(--space) * 4); background: var(--color-surface); border-bottom: 1px solid var(--color-border); }
    .brand { font-weight: 700; letter-spacing: -0.01em; }
    .steps { display: flex; gap: calc(var(--space) * 2); margin-left: auto; color: var(--color-text-muted); }
    .steps .on { color: var(--color-brand); font-weight: 600; }
    .page { display: grid; grid-template-columns: 1fr 380px; gap: calc(var(--space) * 3); max-width: 1120px; margin: calc(var(--space) * 4) auto; padding: 0 calc(var(--space) * 4); }
    .stack { grid-template-columns: 1fr; max-width: 720px; }
    h1 { margin: 0 0 calc(var(--space) * 2); font-size: var(--text-title); letter-spacing: -0.02em; }
    h2 { margin: 0; font-size: 15px; }
    .card { display: flex; flex-direction: column; gap: calc(var(--space) * 1.5); padding: calc(var(--space) * 2.5); background: var(--color-surface); border: 1px solid var(--color-border); border-radius: var(--radius); }
    .slots { display: grid; grid-template-columns: repeat(3, 1fr); gap: var(--space); }
    .slot { display: flex; flex-direction: column; gap: 2px; padding: calc(var(--space) * 1.5); border: 1px solid var(--color-border); border-radius: var(--radius-control); background: var(--color-surface); }
    .slot.picked { border-color: var(--color-brand); box-shadow: inset 0 0 0 1px var(--color-brand); }
    .slot small, .muted { color: var(--color-text-muted); }
    .row { display: flex; justify-content: space-between; align-items: center; }
    .total { padding-top: calc(var(--space) * 1.5); border-top: 1px solid var(--color-border); font-weight: 600; }
    .field { display: flex; flex-direction: column; gap: 4px; }
    .field input { height: 36px; padding: 0 12px; border: 1px solid var(--color-border); border-radius: var(--radius-control); font: inherit; color: inherit; background: var(--color-surface); }
    .pay { height: 40px; padding: 0 calc(var(--space) * 2); border: 0; border-radius: var(--radius-control); background: var(--color-brand); color: var(--color-on-brand); font: inherit; font-weight: 600; }
    .note { display: flex; align-items: center; gap: var(--space); color: var(--color-success); }
    .dot { width: 8px; height: 8px; border-radius: 50%; background: var(--color-success); }
    .side { display: flex; flex-direction: column; gap: calc(var(--space) * 2); }
`;

const slot = (day, time, extra = "") => `        <div class="slot${extra}"><b>${day}</b><span>${time}</span><small>Free delivery</small></div>`;

const summary = (pay) => `      <section class="card summary">
        <h2>Order summary</h2>
        <div class="row"><span>Weekly veg box</span><span>$24.00</span></div>
        <div class="row"><span>Sourdough loaf</span><span>$6.50</span></div>
        <div class="row muted"><span>Delivery</span><span>Free</span></div>
        <div class="row total"><span>Total</span><span>$30.50</span></div>
        <button class="pay">${pay}</button>
        <div class="note"><span class="dot"></span><span>Arrives Thursday, 9–11 am</span></div>
      </section>`;

const slots = (n) => `      <section class="card">
        <h2>Delivery slot</h2>
        <div class="slots">
${[["Thu 12", "9–11 am", " picked"], ["Thu 12", "1–3 pm"], ["Fri 13", "9–11 am"], ["Fri 13", "5–7 pm"], ["Sat 14", "10–12 am"], ["Sat 14", "2–4 pm"]].slice(0, n).map(([d, h, x]) => slot(d, h, x)).join("\n")}
        </div>
      </section>`;

const address = `      <section class="card">
        <h2>Deliver to</h2>
        <label class="field"><span class="muted">Address</span><input value="12 Orchard Lane"></label>
        <label class="field"><span class="muted">Note for the driver</span><input placeholder="Gate code, doorbell"></label>
      </section>`;

const head = (title, covers, tokens) => `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>${title}</title>
  <meta name="threadline:covers" content="${covers}">
  <style>${css(tokens)}  </style>
</head>`;

const topbar = `  <header class="topbar">
    <span class="brand">Greengrocer</span>
    <nav class="steps"><span>Basket</span><span class="on">Delivery</span><span>Payment</span></nav>
  </header>`;

/** Three layouts of the same checkout. `tokens` replaces the variables the file declares. */
export function checkout(key, tokens = TOKENS) {
  if (key === "B") {
    return `${head("B · One column", "1", tokens)}
<body>
${topbar}
  <main class="page stack">
    <div class="side">
      <h1>Pick a delivery slot</h1>
${slots(3)}
${address}
${summary("Pay $30.50")}
    </div>
  </main>
</body>
</html>
`;
  }
  if (key === "C") {
    return `${head("C · Summary first", "1,2", tokens)}
<body>
${topbar}
  <main class="page">
    <div class="side">
${summary("Continue to payment")}
    </div>
    <div class="side">
      <h1>When should it arrive?</h1>
${slots(4)}
    </div>
  </main>
</body>
</html>
`;
  }
  return `${head("A · Summary on the right", "1,2", tokens)}
<body>
${topbar}
  <main class="page">
    <div class="side">
      <h1>Pick a delivery slot</h1>
${slots(6)}
${address}
    </div>
    <aside class="side">
${summary("Pay $30.50")}
    </aside>
  </main>
</body>
</html>
`;
}

/** Cuts a file into pieces the stand-in agent writes one after another, never caring where a tag ends. */
export function chunks(html, size = 220) {
  const out = [];
  for (let i = 0; i < html.length; i += size) out.push(html.slice(i, i + size));
  return out;
}

/** A dense order board with about `cells * 4` layers, to see that a large design stays smooth. */
export function board(cells = 120) {
  const cell = (i) => `      <div class="slot"><b>Order ${1000 + i}</b><span>${(i * 7) % 90} items</span><small>Due in ${i % 9} days</small></div>`;
  return `${head("A · Order board", "1", TOKENS)}
<body>
${topbar}
  <main class="page stack">
    <h1>Orders to pack</h1>
    <div class="slots">
${Array.from({ length: cells }, (_, i) => cell(i)).join("\n")}
    </div>
  </main>
</body>
</html>
`;
}

export const CHECKOUT_TOKENS = TOKENS;
