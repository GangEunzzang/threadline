import { existsSync, mkdirSync, realpathSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const SPEC = "Show the cart count in the header\nCustomers see how many items are in the cart.\n\n## Done when\n- The header shows the count";

/** A Claude Code session started in a terminal in the repository, the way Claude Code keeps it on disk. */
function seedClaudeSession(t, repo) {
  const cwd = realpathSync(repo);
  const dir = join(t.home, ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (s) => new Date(Date.now() - 3_600_000 + s * 1000).toISOString();
  const lines = [
    { type: "user", cwd, entrypoint: "cli", gitBranch: "main", sessionId: "outside-1", timestamp: at(0), message: { role: "user", content: "Why does the cart total ignore quantity?" } },
    { type: "assistant", cwd, sessionId: "outside-1", timestamp: at(5), message: { model: "claude-fake", content: [{ type: "text", text: "It multiplies price by qty in src/cart.js; the total is right." }] } },
    { type: "ai-title", aiTitle: "Cart total and quantity", sessionId: "outside-1" },
  ];
  writeFileSync(join(dir, "outside-1.jsonl"), lines.map((l) => JSON.stringify(l)).join("\n") + "\n");
}

/** A longer terminal session: several asks, replies and tool calls, the way Claude Code keeps it on disk. */
function seedSession(t, repo, id, title, turns) {
  const cwd = realpathSync(repo);
  const dir = join(t.home, ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (s) => new Date(Date.now() - 7_200_000 + s * 1000).toISOString();
  const lines = turns.map((turn, i) =>
    turn.user
      ? { type: "user", cwd, entrypoint: "cli", gitBranch: "main", sessionId: id, timestamp: at(i * 10), message: { role: "user", content: turn.user } }
      : { type: "assistant", cwd, sessionId: id, timestamp: at(i * 10), message: { model: "claude-fake", content: [...(turn.agent ? [{ type: "text", text: turn.agent }] : []), ...(turn.tool ? [{ type: "tool_use", name: turn.tool[0], input: { command: turn.tool[1] } }] : [])] } },
  );
  lines.push({ type: "ai-title", aiTitle: title, sessionId: id });
  writeFileSync(join(dir, `${id}.jsonl`), lines.map((l) => JSON.stringify(l)).join("\n") + "\n");
}

const SHIPPING = [
  { user: "Free shipping should apply once the cart total passes 50." },
  { agent: "The threshold lives in src/cart.js. I will add a freeShipping flag next to the total." },
  { tool: ["Bash", "npm test -- cart"] },
  { user: "Also show the free shipping note in the header." },
  { agent: "Done: the header reads the flag and shows the note when free shipping applies." },
];

const results = (t) => t.page.getByRole("list", { name: "Search results" });

async function twoTurns(t) {
  const f = await t.feature(SPEC, { build: false });
  t.scenario([
    { mode: "edit", match: "first", edits: { "src/header.js": "export const header = 1;\n" }, text: "First pass done." },
    { mode: "edit", match: "second", edits: { "src/footer.js": "export const footer = 1;\n" }, text: "Second pass done." },
  ]);
  for (const text of ["Do the first pass", "Do the second pass"]) {
    await t.rpc("message.send", { repo: t.repo, id: f.id, text, agent: null, allow_commands: null, attachments: [] });
    await t.idle(f.id);
  }
  await t.goFeature(f.id);
  await t.see("Second pass done.");
  return f;
}

/** The session file a run of a feature leaves: each run forks the chat, so the file repeats everything before it. */
function seedRun(t, id, turns, agoMs = 600_000) {
  const cwd = realpathSync(t.repo);
  const dir = join(t.home, ".claude", "projects", cwd.replace(/[^A-Za-z0-9]/g, "-"));
  mkdirSync(dir, { recursive: true });
  const at = (s) => new Date(Date.now() - agoMs + s * 1000).toISOString();
  const lines = turns.map((turn, i) =>
    turn.user
      ? { type: "user", cwd, entrypoint: "sdk-cli", gitBranch: "main", sessionId: id, timestamp: at(i * 10), message: { role: "user", content: turn.user } }
      : { type: "assistant", cwd, sessionId: id, timestamp: at(i * 10), message: { model: "claude-fake", content: [{ type: "text", text: turn.agent }] } },
  );
  writeFileSync(join(dir, `${id}.jsonl`), lines.map((l) => JSON.stringify(l)).join("\n") + "\n");
}

export default {
  "A feature's chat is one search result": async (t) => {
    const said = [{ user: "Draft the spec for FEAT-1. Write the done-when list and ask what is unclear." }, { agent: "The spec is drafted: the header shows the cart count." }];
    const ids = [];
    await t.step("A feature whose chat ran three times", async () => {
      await t.open(t.fixture());
      const f = await t.feature(SPEC, { build: false });
      t.scenario([
        { mode: "edit", match: "first", edits: { "src/header.js": "export const header = 1;\n" }, text: "First pass done." },
        { mode: "edit", match: "second", edits: { "src/footer.js": "export const footer = 1;\n" }, text: "Second pass done." },
        { mode: "edit", match: "third", edits: { "src/nav.js": "export const nav = 1;\n" }, text: "Third pass done." },
      ]);
      for (const n of ["first", "second", "third"]) {
        await t.rpc("message.send", { repo: t.repo, id: f.id, text: `Do the ${n} pass on the cart badge`, agent: null, allow_commands: null, attachments: [] });
        const id = (await t.idle(f.id)).last_run.session_id;
        said.push({ user: `Do the ${n} pass on the cart badge` }, { agent: `${n[0].toUpperCase()}${n.slice(1)} pass done.` });
        seedRun(t, id, said);
        ids.push(id);
      }
      if (new Set(ids).size !== 3) throw new Error(`each run should leave its own session: ${ids}`);
    });
    await t.step("Search what was asked in the first run", async () => {
      await t.nav("Sessions");
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("cart badge");
      await t.see(results(t).getByRole("listitem").first());
      await t.see(results(t).getByRole("button", { name: "Show the cart count in the header", exact: true }));
      const shown = await results(t).getByRole("listitem").count();
      if (shown !== 1) throw new Error(`the same conversation shows ${shown} times`);
      if (await results(t).getByText(/Draft the spec for FEAT-1/).count()) throw new Error("the result is titled with the prompt Threadline sent");
    });
    await t.step("It is the newest run, so nothing said is missing", async () => {
      const page = await t.rpc("sessions.search", { search: { query: "cart badge", repos: [t.repo] } });
      if (page.hits.length !== 1 || page.hits[0].id !== ids[2] || page.hits[0].matches !== 3) throw new Error(JSON.stringify(page.hits.map((h) => [h.id, h.title, h.matches])));
      await t.tap(results(t).getByRole("button", { name: /You.*Do the third pass/ }));
      await t.see(t.page.locator("[data-found]"));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("cart badge");
      await t.see(results(t).getByRole("button", { name: "Show the cart count in the header", exact: true }));
    });
  },
  "Find a session started outside": async (t) => {
    const repo = t.fixture();
    await t.step("Open Sessions", async () => {
      await t.open(repo);
      seedClaudeSession(t, t.repo);
      await t.nav("Sessions");
      await t.see(t.page.getByRole("heading", { name: "Sessions", exact: true }));
      await t.see("Cart total and quantity");
    });
    await t.step("Search every message", async () => {
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("quantity");
      await t.see(t.page.getByRole("button", { name: "Cart total and quantity" }));
    });
    await t.step("Read it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Cart total and quantity" }));
      await t.see("It multiplies price by qty in src/cart.js; the total is right.");
    });
    await t.step("Continue in a new feature", async () => {
      await t.tap(t.page.getByRole("button", { name: "Continue in a new feature" }));
      const list = await t.until(async () => {
        const l = await t.rpc("features.list", { repo: t.repo });
        return l.length === 1 ? l : null;
      }, { what: "a feature made from the session" });
      await t.see(t.page.getByText(list[0].id).first());
    });
    await t.step("Dark mode", async () => {
      await t.nav("Sessions");
      await t.theme("dark");
      await t.see("Cart total and quantity");
    });
  },
  "A tool's own runs stay out of the list": async (t) => {
    const ops = JSON.stringify(Array.from({ length: 6 }, (_, i) => ({ op: "rename_screen", screen: `screen-${i}`, name: `Screen ${i}` })), null, 1);
    await t.step("Sessions a person started and runs a tool started", async () => {
      await t.open(t.fixture());
      seedClaudeSession(t, t.repo);
      seedRun(t, "naming-1", [{ user: "Name this chat from the user's first request.\n\nRequest: stack coupons" }, { agent: "Coupon stacking" }]);
      seedRun(t, "tidy-1", [{ user: "Tidy this project's app map and docs index. Both were drafted by rules from the code, so names and groups can be poor.\n\nMap:\n-" }, { agent: `Two names read better.\n\n\`\`\`json\n${ops}\n\`\`\`` }]);
      seedRun(t, "link-1", [{ user: "file:///Users/mina/notes/plan-for-the-quarter.md" }, { agent: "Read it." }, { user: "Now list the next steps from it" }]);
      await t.nav("Sessions");
      await t.see("Cart total and quantity");
    });
    const list = t.page.getByRole("table", { name: "Sessions" });
    await t.step("Only what a person started is listed, named in words", async () => {
      await t.see(list.getByRole("button", { name: "Now list the next steps from it" }));
      const text = await list.innerText();
      for (const leaked of ["Name this chat", "Tidy this project", "file://", "/Users/"]) if (text.includes(leaked)) throw new Error(`the list shows “${leaked}”`);
      if ((await list.getByRole("row").count()) !== 3) throw new Error("two sessions and the header row were expected");
    });
    await t.step("System runs shows them, marked", async () => {
      await t.tap(t.page.getByRole("button", { name: /^System runs\s*2$/ }));
      await t.see(list.getByRole("button", { name: "Looking for map and docs clean-ups" }));
      await t.see(list.getByRole("button", { name: "Naming a chat for another app" }));
      await t.see(list.getByText("System", { exact: true }).first());
    });
    const panel = t.page.getByRole("complementary", { name: "Looking for map and docs clean-ups" });
    await t.step("Its prompt is not my message and its JSON is folded", async () => {
      await t.tap(list.getByRole("button", { name: "Looking for map and docs clean-ups" }));
      await t.see(panel.getByText("Two names read better."));
      await t.see(panel.getByRole("button", { name: "Instruction the tool sent" }));
      await t.see(panel.getByRole("button", { name: /lines of JSON/ }));
      const shown = await panel.innerText();
      if (shown.includes("Tidy this project") || shown.includes("rename_screen")) throw new Error("the prompt or the raw JSON shows before it is opened");
      if (await panel.getByRole("button", { name: "Continue in a new feature" }).count()) throw new Error("a tool's run offers to be continued");
      await t.tap(panel.getByRole("button", { name: /lines of JSON/ }));
      await t.see(panel.getByText(/rename_screen/).first());
    });
    await t.step("Clicking the row again closes it", async () => {
      await t.tap(list.getByRole("button", { name: "Looking for map and docs clean-ups" }));
      await panel.waitFor({ state: "detached" });
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: /^시스템 실행\s*2$/ }));
      await t.see(t.page.getByRole("button", { name: "지도·문서 정리 제안 찾기" }));
      await t.see(t.page.getByRole("button", { name: "다시 읽기" }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.tap(t.page.getByRole("button", { name: "다른 앱의 대화 제목 짓기" }));
      await t.see(t.page.getByRole("button", { name: "도구가 보낸 지시" }));
    });
  },
  "What Threadline sent is never my bubble": async (t) => {
    const note = "\n\n(Write your replies to me in Korean. Keep code, identifiers, file names, commit messages and any JSON blocks in English.)";
    const build = `You are building FEAT-9: Retry failed exports.\n\nApproved spec:\nRetry failed exports\n\nWork directly in this folder.\n\nMy message:\nStart with the retry table\n\n(When you finish, end your reply with a criteria block with exactly one entry for each of these 1 "Done when" items:\n- [dw-1] Exports retry\n)${note}`;
    await t.step("Sessions Threadline opened, many a person opened, and four that start the same", async () => {
      await t.open(t.fixture());
      seedRun(t, "built-1", [{ user: build }, { agent: "The table is in." }, { user: `Show the count in the list${note}` }, { agent: "The list shows it." }], 300_000);
      seedRun(t, "draft-1", [{ user: "Draft the spec for FEAT-9: Retry failed exports. Read the code it touches so the spec is concrete. Do not change any files.\n\nThe request:\nRetry failed exports" }, { agent: "Drafted." }], 900_000);
      seedRun(t, "docs-1", [{ user: 'Bring the doc docs/guide.md ("Guide") up to date with the code. These files it points at changed after the doc was last edited:\n- src/cart.js' }, { agent: "Nothing to change." }], 350_000);
      for (let i = 0; i < 4; i++) seedRun(t, `same-${i}`, [{ user: "Is the export safe to run twice?" }, { agent: "Yes." }], 400_000);
      for (let i = 0; i < 110; i++) seedRun(t, `many-${i}`, [{ user: `Check rounding rule ${i + 1} of the settlement report` }, { agent: "Checked." }]);
      await t.nav("Sessions");
      await t.see(t.page.getByRole("heading", { name: "Sessions", exact: true }));
    });
    const list = t.page.getByRole("table", { name: "Sessions" });
    await t.step("The list is cut at 50 and no prompt of Threadline's names a row", async () => {
      await t.see(t.page.getByRole("button", { name: "Show 50 more" }));
      const rows = await list.getByRole("row").count();
      if (rows !== 51) throw new Error(`${rows - 1} rows are mounted of 111`);
      const text = await list.innerText();
      for (const leaked of ["You are building", "Draft the spec for", "Bring the doc"]) if (text.includes(leaked)) throw new Error(`the list shows “${leaked}”`);
    });
    await t.step("Four sessions that start the same are one line that opens", async () => {
      const same = list.getByRole("button", { name: /Is the export safe to run twice\?/ });
      await t.see(list.getByText("4 sessions", { exact: true }));
      if ((await same.count()) !== 1) throw new Error("the same opening shows on more than one line");
      await t.tap(same);
      if ((await list.getByRole("button", { name: /^Started / }).count()) !== 4) throw new Error("the four sessions are not listed under their line");
      await t.tap(same);
    });
    await t.step("Runs whose feature is gone sit behind System runs, named in words", async () => {
      await t.tap(t.page.getByRole("button", { name: /^System runs\s*3$/ }));
      await t.see(list.getByRole("button", { name: "Drafting docs" }));
      await t.see(list.getByText("2 sessions", { exact: true }));
    });
    await t.step("My words are my bubble and what Threadline added is a folded line", async () => {
      await t.tap(list.getByRole("button", { name: /A step of a feature that is no longer here/ }));
      await t.tap(list.getByRole("button", { name: /^Started / }).first());
      const panel = t.page.getByRole("complementary", { name: "A step of a feature that is no longer here" });
      await t.see(panel.getByText("Start with the retry table", { exact: true }));
      await t.see(panel.getByText("Show the count in the list", { exact: true }));
      if ((await panel.getByRole("button", { name: "Instructions Threadline sent with it" }).count()) !== 2) throw new Error("each wrapped message should carry one folded line");
      const shown = await panel.innerText();
      for (const leaked of ["You are building", "Approved spec", "criteria block", "Write your replies"]) if (shown.includes(leaked)) throw new Error(`“${leaked}” shows before the line is opened`);
      await t.tap(panel.getByRole("button", { name: "Instructions Threadline sent with it" }).first());
      await t.see(panel.getByText(/You are building FEAT-9/));
    });
    const openDraft = async () => {
      const rows = t.page.getByRole("table", { name: "세션" });
      const group = rows.getByRole("button", { name: /지금은 없는 기능의 작업/ });
      if ((await group.getAttribute("aria-expanded")) !== "true") await t.tap(group);
      await t.tap(rows.getByRole("button", { name: / 시작/ }).last());
      return t.page.getByRole("complementary", { name: "지금은 없는 기능의 작업" });
    };
    await t.step("A prompt with none of my words is only the line, in Korean too", async () => {
      await t.lang("ko");
      const panel = await openDraft();
      await t.see(panel.getByRole("button", { name: "에이전트에게 스펙 초안을 요청했어요" }));
      if ((await panel.innerText()).includes("Draft the spec for")) throw new Error("the spec-draft prompt shows as a message");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.see((await openDraft()).getByRole("button", { name: "에이전트에게 스펙 초안을 요청했어요" }));
    });
  },
  "Search every session": async (t) => {
    const shop = t.fixture();
    const api = t.fixture("api");
    await t.step("Sessions in two repositories", async () => {
      await t.openAll([shop, api], { name: "sessions" });
      seedClaudeSession(t, t.repo);
      seedSession(t, t.repo, "shipping-1", "Free shipping over 50", SHIPPING);
      seedSession(t, api, "api-1", "Shipping rates endpoint", [{ user: "Add GET /shipping/rates." }, { agent: "Added the route; free shipping is rate 0 over 50." }]);
      await t.page.reload();
      await t.see("Free shipping over 50");
    });
    await t.step("Search free shipping", async () => {
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("free shipping");
      await t.see(results(t).getByRole("button", { name: "Free shipping over 50" }));
      await t.see(results(t).getByText("4 matches"));
      await t.see(results(t).locator("mark").first());
      if ((await results(t).getByRole("listitem").count()) !== 1) throw new Error("only this repository's session should match");
    });
    await t.step("Open the agent's reply in place", async () => {
      await t.tap(results(t).getByRole("button", { name: /Agent.*threshold lives in src\/cart\.js/ }));
      const found = t.page.locator("[data-found]");
      await t.see(found);
      if (!(await found.innerText()).includes("I will add a freeShipping flag")) throw new Error("the found message isn't the one clicked");
    });
    await t.step("Only what I asked", async () => {
      await t.tap(t.page.getByRole("tab", { name: "I asked" }));
      await t.see(results(t).getByText("2 matches"));
      if (await results(t).getByText("Agent", { exact: true }).count()) throw new Error("an agent message is still listed");
    });
    await t.step("Tool calls", async () => {
      await t.tap(t.page.getByRole("tab", { name: "Tool calls" }));
      await t.see("No message mentions “free shipping” with these filters.");
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("npm test");
      await t.see(results(t).getByText("Bash npm test -- cart"));
      await t.tap(t.page.getByRole("tab", { name: "Anyone" }));
    });
    await t.step("All repositories", async () => {
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("free shipping");
      await t.tap(t.page.getByRole("tab", { name: "All repositories" }));
      await t.see(results(t).getByRole("button", { name: "Shipping rates endpoint" }));
      await t.tap(results(t).getByRole("button", { name: "Shipping rates endpoint" }));
      await t.see(t.page.getByRole("button", { name: /^Open in api-/ }));
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("free shipping");
      await t.tap(results(t).getByRole("button", { name: /You.*Also show the free shipping note/ }));
      await t.see(t.page.locator("[data-found]"));
    });
    await t.step("⌘K finds it too", async () => {
      await t.theme("light");
      await t.page.locator("body").click({ position: { x: 700, y: 10 } });
      await t.page.keyboard.press("ControlOrMeta+k");
      const palette = t.page.getByRole("dialog", { name: "Command palette" });
      await palette.getByRole("combobox").fill("threshold lives");
      await t.see(palette.getByText("Sessions", { exact: true }).first());
      await t.see(palette.getByRole("option", { name: /Free shipping over 50/ }));
    });
    await t.step("Enter opens the message", async () => {
      const palette = t.page.getByRole("dialog", { name: "Command palette" });
      await t.tap(palette.getByRole("option", { name: /Free shipping over 50/ }));
      await t.see(t.page.locator("[data-found]"));
      if (!(await t.page.locator("[data-found]").innerText()).includes("The threshold lives in src/cart.js")) throw new Error("⌘K didn't open the session at the message");
    });
    await t.step("The same search for agents", async () => {
      const page = await t.rpc("sessions.search", { search: { query: "\"free shipping\" header", repos: [t.repo], role: "user" } });
      if (page.hits.length !== 1 || page.hits[0].messages[0].n !== 3 || page.indexing) throw new Error(`unexpected: ${JSON.stringify(page).slice(0, 400)}`);
      const next = await t.rpc("sessions.search", { search: { query: "the", repos: [], limit: 1 } });
      if (!next.next || next.hits.length !== 1) throw new Error("a first page of one should have a cursor");
      const second = await t.rpc("sessions.search", { search: { query: "the", repos: [], limit: 1, cursor: next.next } });
      if (second.hits[0].id === next.hits[0].id) throw new Error("the cursor gave the same session again");
    });
  },
  "Search with no sessions": async (t) => {
    await t.step("A sparse repository", async () => {
      await t.open(t.fixture("pocket"), { name: "sessions" });
      await t.see("No agent sessions for this repository yet.");
    });
    await t.step("Search anyway", async () => {
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("free shipping");
      await t.see("There are no agent sessions to search yet.");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.page.getByRole("textbox", { name: "Search every message…" }).fill("free shipping");
      await t.see("There are no agent sessions to search yet.");
    });
  },
  "Rewind chat and files then undo": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with two agent turns", async () => {
      f = await twoTurns(t);
    });
    await t.step("Rewind to before the second message", async () => {
      const msg = t.page.getByText("Do the second pass", { exact: true }).first();
      await msg.hover();
      await t.tap(t.page.getByRole("button", { name: "Rewind to before this message" }).last());
      await t.tap(t.page.getByRole("menuitem", { name: /Chat and files/ }));
      await t.see("Rewind chat and files?");
      await t.see("src/footer.js");
    });
    await t.step("Confirm", async () => {
      await t.tap(t.page.getByRole("button", { name: "Rewind", exact: true }));
      await t.see(t.page.getByText(/Rewound chat and files to before/));
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (existsSync(join(after.last_run.worktree, "src/footer.js"))) throw new Error("src/footer.js is still in the feature folder");
      if (!existsSync(join(after.last_run.worktree, "src/header.js"))) throw new Error("src/header.js from the first turn is gone");
      await t.see(t.composer());
      await t.until(async () => (await t.composer().inputValue()) === "Do the second pass", { timeout: 5_000, what: "the message to come back to the box" });
    });
    await t.step("Undo the rewind", async () => {
      await t.tap(t.page.getByRole("button", { name: "Undo", exact: true }).first());
      await t.see("Second pass done.");
      const after = await t.rpc("feature.get", { repo: t.repo, id: f.id });
      if (!existsSync(join(after.last_run.worktree, "src/footer.js"))) throw new Error("src/footer.js didn't come back");
    });
  },
  "Fork from a reply": async (t) => {
    await t.open(t.fixture());
    let f;
    await t.step("A feature with two agent turns", async () => {
      f = await twoTurns(t);
    });
    await t.step("Fork from the first reply", async () => {
      await t.tap(t.page.getByRole("button", { name: "Fork from here" }).first());
      const fork = await t.until(async () => (await t.rpc("features.list", { repo: t.repo })).find((x) => x.id !== f.id), { what: "a forked feature" });
      await t.see(t.page.getByText(`${fork.id} · `).first());
    });
    await t.step("The fork goes on with the first turn's files only", async () => {
      const list = await t.rpc("features.list", { repo: t.repo });
      const fork = list.find((x) => x.id !== f.id);
      t.scenario([{ mode: "edit", match: "fork", edits: { "src/badge.js": "export const badge = 1;\n" }, text: "Fork pass done." }]);
      await t.say("Go on in the fork");
      await t.see("Fork pass done.", 20_000);
      const view = await t.idle(fork.id);
      const dir = view.last_run.worktree;
      if (!existsSync(join(dir, "src/header.js"))) throw new Error("the first turn's src/header.js is missing in the fork");
      if (existsSync(join(dir, "src/footer.js"))) throw new Error("the second turn's src/footer.js leaked into the fork");
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.see(t.page.getByRole("button", { name: "여기서 분기" }).or(t.page.getByText("기능")).first());
    });
  },
};
