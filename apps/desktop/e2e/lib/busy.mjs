// The busy fixture: one made-up backend feature after weeks of use. A long Korean title, a spec with 20 conditions,
// three agent turns that each changed 150 files, long shell commands, failed checks with a long output and a long chat.
//   const { id } = await busyFeature(t, { turns: 40 })
import { mkdirSync } from "node:fs";
import { join } from "node:path";

export const TITLE = "장바구니와 결제 화면 뒤의 가격 계산 모듈을 읽기 쉬운 구조로 나누고 이름을 한 가지 규칙으로 맞추기";

const AREAS = ["cart", "checkout", "pricing", "coupons", "shipping", "catalog"];
const KINDS = ["reader", "repository", "service", "dto", "request", "planner", "builder", "notifier", "dependencies", "price_rule_reader", "discount_history_reader", "stock_level_check"];

/** 150 paths at mixed depths with long names, the way a refactor across a backend reads. */
export function manyFiles(round = 1) {
  const files = {};
  let n = 0;
  for (const area of AREAS) {
    for (const kind of KINDS) {
      files[`app/${area}_module/service/${area}_${kind}.py`] = `# ${area} ${kind}\n${"value = 1\n".repeat((n % 7) + round)}`;
      files[`tests/app/${area}_module/service/${area}_${kind}_test.py`] = `def test_${kind}():\n    assert ${round} == ${round}\n${"\n# case\n".repeat(n % 5)}`;
      n += 1;
    }
  }
  for (let i = 0; i < 6; i++) files[`app/shared/settings/profile_${i}.py`] = `LEVEL = ${i + round}\n`;
  return files;
}

export const CONDITIONS = [
  "`GET /cart/total` 응답이 나누기 전과 한 글자도 다르지 않다.",
  "가격 표와 쿠폰 표의 열은 그대로 둔다.",
  "장바구니 합계 테스트 40개가 기대값을 바꾸지 않고 통과한다.",
  "`app/pricing_module/service`에서 밖으로 내보내는 함수 이름이 같다.",
  "합계는 `subtotal, discount, shipping, total` 순서로 계산한다.",
  "`PriceRulePlanner`는 규칙을 우선순위 순으로 한 번만 읽는다.",
  "만료된 쿠폰은 `include_expired=true`일 때만 목록에 나온다.",
  "금액은 모두 원 단위 정수다.",
  "통화와 지역 설정이 계산 함수까지 전달된다.",
  "`ruff check`와 `mypy`에 새 경고가 없다.",
  "모듈끼리 서로를 import하는 고리가 없다.",
  "`dependencies.py`는 모듈마다 하나다.",
  "조회는 `*_reader.py`, 변경은 `*_service.py`에 둔다.",
  "저장소 계층은 연결을 직접 열지 않는다.",
  "요청과 응답 모양은 `dto/` 아래에만 둔다.",
  "테스트 준비 코드는 `tests/support`로 모은다.",
  "아무도 부르지 않는 함수는 지운다.",
  "기록에 남는 이벤트 이름은 바꾸지 않는다.",
  "마이그레이션 파일은 만들지 않는다.",
  "README의 실행 순서대로 하면 서버가 뜬다.",
];

export const SPEC = `${TITLE}
가격 계산이 장바구니, 결제, 쿠폰 코드 여기저기에 흩어져 있어서 한 군데를 고치면 다른 곳의 합계가 달라진다. 계산 결과는 그대로 두고 자리만 정리한다.

## Problem
\`app/pricing_module\`의 서비스와 저장소가 서로를 직접 부르고, 같은 조회가 \`PriceRuleReader\`와 \`PriceRuleRepository\` 두 곳에 있다. \`CheckoutTotalPlanner\`는 \`DiscountHistoryReader\`와 \`StockLevelCheckBuilder\`를 함수 하나에서 만든다.

## Done when
${CONDITIONS.map((c) => `- [ ] ${c}`).join("\n")}

## Out of scope
- 새 할인 종류나 새 주소
- 표 구조와 \`alembic\` 마이그레이션

## Screens
- 화면은 그대로다. 이 저장소에는 화면이 없어서 \`GET /cart/total\` 응답만 본다.
- \`docs/orders.md\`

## Journeys
- 합계 보기: 쿠폰을 넣고 \`GET /cart/total\`을 부르면 전과 같은 금액이 나온다

## Risks
- 테스트가 파일 위치를 알고 있어서 옮기기만 해도 깨질 수 있다
`;

const report = (unmet = 2) =>
  JSON.stringify(
    CONDITIONS.map((c, i) => ({
      criterion: c.replaceAll("`", ""),
      status: i >= CONDITIONS.length - unmet ? "todo" : "done",
      note: i >= CONDITIONS.length - unmet ? "The README still starts the old entry point" : i % 3 === 0 ? "Same response for the 12 recorded requests" : "Covered by the cart total tests",
    })),
  );

const withReport = (text) => `${text}\n\`\`\`criteria\n${report(2)}\n\`\`\``;

const LONG_CMD = "cd ~/code/shop-api && rg --files app/pricing_module | sort | head -60 && rg -n \"class .*Planner\" app tests --glob '*.py' | cut -c1-160 && python -m compileall -q app/pricing_module app/cart_module app/checkout_module";

const TOOLS = [
  { name: "Bash", target: "ls app/pricing_module app/cart_module/service | head -50" },
  { name: "Bash", target: LONG_CMD },
  { name: "Read", target: "app/pricing_module/service/pricing_planner.py" },
  { name: "Grep", target: "CheckoutTotalPlanner" },
  { name: "Bash", target: "python -m pytest tests/app/pricing_module -q -x 2>&1 | tail -40" },
  { name: "Edit", target: "app/pricing_module/service/pricing_reader.py" },
];

const REPLY = `자리를 정리했어요. 계산 결과는 그대로예요.

**조회와 변경을 나눴어요** (\`origin/main\` 기준)

1. **조회**는 \`*_reader.py\`로 옮겼어요.
   - \`PriceRuleReader\`
   - \`DiscountHistoryReader\`
2. **변경**은 \`*_service.py\`에 남겼어요.
3. 저장소 계층은 연결을 직접 열지 않아요.

| 모듈 | 옮긴 파일 | 테스트 |
|---|---|---|
| \`pricing_module\` | 24 | 통과 |
| \`cart_module\` | 24 | 통과 |
| \`shipping_module\` | 24 | 2개 실패 |

둘 중 하나를 골라 주세요.

- README도 같이 고치기 *(추천)*
- 지금 그대로 두기

\`\`\`python
class CheckoutTotalPlanner:
    def lines(self, cart):
        for item in cart.items:
            yield item.price * item.quantity
\`\`\`
`;

const TRACEBACK = `============================= test session starts ==============================
collected 42 items / 1 error

==================================== ERRORS ====================================
________ ERROR collecting tests/app/pricing_module/service/pricing_reader_test.py ________
/tmp/shop-api/.threadline/worktrees/FEAT-1/tests/app/pricing_module/service/pricing_reader_test.py:3: in <module>
    from app.pricing_module.service.pricing_reader import PriceRuleReader
app/pricing_module/service/pricing_reader.py:5: in <module>
    from app.shared.money import round_half_up
E   ImportError: cannot import name 'round_half_up' from 'app.shared.money'
${Array.from({ length: 30 }, (_, i) => `tests/app/cart_module/service/cart_reader_test.py:${40 + i}: AssertionError: line ${i} total differs`).join("\n")}
=========================== 1 error, 30 failed in 0.84s ===========================
`;

/** A check command that fails with the traceback, written into the repository so the daemon really runs it. */
function failingChecks() {
  return { "scripts/check.sh": `#!/bin/sh\ncat <<'EOF'\n${TRACEBACK}EOF\nexit 1\n` };
}

/**
 * Opens a copy of the backend fixture and leaves one feature there: spec drafted by the agent with questions, approved,
 * design skipped, built in three turns of 150 files, a refused command, `turns` short exchanges and failed checks sent back to the agent.
 */
export async function busyFeature(t, { turns = 4, fixture = "api", view } = {}) {
  const repo = t.fixture(fixture, { files: { ...failingChecks(), "threadline/config.json": { checks: "sh scripts/check.sh", agent: "claude_code" } } });
  await t.open(repo, view);
  const say = (text) => t.rpc("message.send", { repo: t.repo, id, text, agent: null, allow_commands: null, attachments: [] });
  const draft = `스펙 초안을 썼어요.\n\`\`\`spec\n${SPEC}\`\`\`\n\`\`\`questions\n${JSON.stringify(
    ["반올림 방식을 바꿔도 되나요?", "테스트의 기대 금액을 고쳐도 되나요?", "README도 같이 고칠까요?", "밖에서 쓰는 함수 이름을 그대로 둘까요?", "한 번에 옮길까요, 모듈별로 나눌까요?"].map((question, i) => ({ id: `q${i + 1}`, question, options: ["아니요, 그대로 둬요", "네, 바꿔도 돼요"] })),
  )}\n\`\`\``;
  t.scenario([
    { mode: "plan", match: "Draft the spec", once: true, text: "스펙 초안을 썼어요.", result: draft },
    { mode: "edit", match: "refused-step", once: true, refuse: [{ tool: "Bash", command: "pip install hypothesis" }], text: "먼저 `hypothesis`를 설치해야 해요." },
    { mode: "edit", match: "round-1", once: true, tools: TOOLS, edits: manyFiles(1), plan: ["조회와 변경 나누기", "저장소 계층 정리", "테스트 옮기기"], plan_done: ["completed", "completed", "in_progress"], text: REPLY, result: withReport(REPLY), cost: 26.23, usage: { input: 1_500_000, output: 300_000 } },
    { mode: "edit", match: "round-2", once: true, tools: TOOLS.slice(0, 3), edits: manyFiles(2), text: "테스트를 새 자리로 옮겼어요.", result: withReport("테스트를 새 자리로 옮겼어요."), cost: 3.1 },
    { mode: "edit", match: "round-3", once: true, tools: [{ name: "Bash", target: LONG_CMD }], edits: manyFiles(3), text: "남은 import를 정리했어요.\n\n1. `pricing`\n   - reader\n   - service\n2. `cart`\n3. `shipping`", result: withReport("남은 import를 정리했어요."), cost: 1.2 },
    { mode: "edit", match: "The checks failed", text: "`round_half_up`이 옮겨지지 않았어요. 고치는 중이에요.", result: withReport("`round_half_up`이 옮겨지지 않았어요."), cost: 0.4 },
    { mode: "edit", tools: [{ name: "Read", target: "app/pricing_module/service/pricing_reader.py" }], text: "봤어요. `PriceRuleReader`는 그대로예요.", result: withReport("봤어요. `PriceRuleReader`는 그대로예요."), cost: 0.02 },
  ]);
  const created = await t.rpc("feature.create", { repo: t.repo, description: TITLE });
  const id = created.id;
  const idle = () => t.idle(id, 60_000);
  await t.rpc("spec.draft", { repo: t.repo, id });
  await idle();
  let f = await t.rpc("feature.get", { repo: t.repo, id });
  for (const q of f.questions) await t.rpc("spec.answer", { repo: t.repo, id, question: q.id, answer: q.options?.[0] ?? "네" });
  await t.rpc("spec.approve", { repo: t.repo, id });
  await t.rpc("design.skip", { repo: t.repo, id }).catch(() => undefined);
  for (const round of ["round-1", "round-2", "round-3"]) {
    await say(`${round}: 스펙에 적은 대로 나눠 주세요. 계산 결과는 건드리지 말고요.`);
    await idle();
  }
  await say("refused-step: 값을 바꿔 가며 하는 테스트도 추가해 주세요.");
  await idle();
  for (let i = 0; i < turns; i++) {
    await say(`${i + 1}번째로 묻기: \`PriceRuleReader\`가 그대로인지 봐 주세요.`);
    await idle();
  }
  await t.rpc("checks.run", { repo: t.repo, id, command: "sh scripts/check.sh" });
  await t.until(async () => (f = await t.rpc("feature.get", { repo: t.repo, id })).checks && !f.checks.running, { timeout: 30_000, what: "the checks to finish" });
  return { id, repo, feature: f };
}

/** Screenshots of every part of the feature screen into BUSY_SHOTS, each best-effort; nothing without it. */
export async function tour(t, id, tag) {
  const dir = process.env.BUSY_SHOTS;
  if (!dir) return;
  mkdirSync(dir, { recursive: true });
  const page = t.page;
  const snap = async (name) => {
    await page.waitForTimeout(350); // why: a local screenshot tour, never run in CI; lets transitions settle
    await page.screenshot({ path: join(dir, `${tag}-${name}.png`) });
  };
  const tryDo = async (name, fn) => {
    try {
      await fn();
      await snap(name);
    } catch (e) {
      console.log(`    tour: ${name} skipped (${String(e.message).split("\n")[0]})`);
    }
  };
  const main = page.locator("main");
  const tab = (re) => page.getByRole("tab", { name: re }).first().click({ timeout: 3000 });
  const scrollStage = (y) => page.evaluate((y) => document.querySelector("[role=tabpanel]")?.scrollTo(0, y), y);
  await t.goFeature(id);
  await page.getByRole("tab").first().waitFor();
  await snap("open");
  await tryDo("spec", () => tab(/Spec|스펙/));
  await tryDo("spec-mid", () => scrollStage(700));
  await tryDo("spec-bottom", () => scrollStage(5000));
  await tryDo("design", () => tab(/Design|디자인/));
  await tryDo("build", () => tab(/Build|빌드/));
  await tryDo("build-changes", () => main.getByRole("tab", { name: /^(Changes|변경 내용)/ }).first().click({ timeout: 3000 }));
  await tryDo("build-commit", () => main.getByRole("tab", { name: /^(Commit|커밋)/ }).first().click({ timeout: 3000 }));
  await tryDo("build-progress", () => main.getByRole("tab", { name: /^(Progress|진행)/ }).first().click({ timeout: 3000 }));
  await tryDo("build-usage", () => main.getByRole("button", { name: /^(Details|자세히)/ }).first().click({ timeout: 3000 }));
  await tryDo("checks", () => tab(/Checks|점검/));
  await tryDo("checks-mid", () => scrollStage(600));
  await tryDo("checks-bottom", () => scrollStage(5000));
  await tryDo("ship", () => tab(/Ship|출시/));
  await tryDo("ship-bottom", () => scrollStage(5000));
  await tryDo("menu-more", () => main.getByRole("button", { name: /^(More|더 보기)$/ }).first().click({ timeout: 3000 }));
  await page.keyboard.press("Escape");
  await tryDo("menu-open-in", () => page.locator("header").getByRole("button", { name: /(Open in another app|다른 앱|Choose an app|앱 선택)/ }).first().click({ timeout: 3000 }));
  await page.keyboard.press("Escape");
  for (const [name, re] of [["preview", /^(Preview|미리보기)/], ["browser", /^(Browser|브라우저)/], ["device", /^(Device|기기)/], ["terminal", /^(Terminal|터미널)/], ["files", /^(Files|파일)/]]) {
    await tryDo(`pane-${name}`, () => page.locator("header").getByRole("button", { name: re }).first().click({ timeout: 3000 }));
  }
  await tryDo("stage-again", () => page.locator("header").getByRole("button", { name: /^(Stage|단계)/ }).first().click({ timeout: 3000 }));
  const chat = page.locator("#feature-chat");
  const scrollChat = (to) => chat.evaluate((el, to) => { const s = [...el.querySelectorAll("div")].find((d) => d.scrollHeight > d.clientHeight + 50 && getComputedStyle(d).overflowY !== "visible"); s?.scrollTo(0, to === "top" ? 0 : to === "mid" ? s.scrollHeight / 2 : to === "files" ? s.scrollHeight * 0.3 : s.scrollHeight); }, to);
  await tryDo("chat-top", () => scrollChat("top"));
  await tryDo("chat-files", () => scrollChat("files"));
  await tryDo("chat-mid", () => scrollChat("mid"));
  await tryDo("chat-steps", () => chat.getByRole("button", { expanded: false }).filter({ hasText: /steps|단계를/ }).first().click({ timeout: 3000 }));
  await tryDo("chat-hover", () => chat.locator("[data-selectable]").first().hover({ timeout: 3000 }));
  await tryDo("chat-bottom", () => scrollChat("bottom"));
}
