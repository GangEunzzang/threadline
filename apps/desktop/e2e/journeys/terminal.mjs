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

async function openTerminal(t) {
  await t.open(t.fixture());
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Terminal", exact: true }));
  return f;
}

export default {
  "Run a command in the feature folder": async (t) => {
    let f;
    await t.step("Open Terminal on a built feature", async () => {
      f = await openTerminal(t);
      await t.see(t.page.getByText(/Runs in the .* folder\./));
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
};
