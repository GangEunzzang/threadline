// Documents people really read, one per shape that has gone wrong: long Korean prose, wide tables, much code, an English README.
const KO = [
  ["배경과 목표", "주문이 하루에 수만 건씩 들어오면서 창고별 재고가 실제 수량과 어긋나는 일이 잦아졌습니다. 이 문서는 재고를 맞추는 작업이 언제 돌고, 무엇을 고치고, 실패했을 때 누가 어떤 순서로 확인해야 하는지를 한곳에 모아 둔 것입니다. 처음 맡은 사람도 이 글만 읽고 새벽 알림에 대응할 수 있어야 합니다."],
  ["용어 정리", "기준 수량은 마지막 실사에서 사람이 직접 센 수량이고, 예상 수량은 기준 수량에 그 뒤의 입고와 출고를 더하고 뺀 값입니다. 두 값의 차이가 허용 범위를 넘으면 차이 기록이 남고, 담당자가 확인할 때까지 자동 발주에서 빠집니다."],
  ["전체 흐름", "예약 작업이 새벽 두 시에 시작되면 먼저 창고 목록을 읽고, 창고마다 따로 잠금을 잡은 다음 예상 수량을 다시 계산합니다. 한 창고가 실패해도 나머지 창고는 계속 진행되며, 실패한 창고는 다음 실행에서 가장 먼저 처리됩니다."],
  ["실패했을 때 확인할 것", "알림에 적힌 실행 번호로 기록을 찾고, 마지막으로 성공한 창고가 어디인지부터 확인합니다. 같은 창고가 세 번 연속 실패했다면 데이터 문제일 가능성이 높으므로 다시 실행하지 말고 차이 기록을 먼저 살펴보세요."],
  ["되돌리는 방법", "수량을 잘못 고쳤다면 되돌리기 명령으로 해당 실행이 만든 변경만 취소할 수 있습니다. 이미 발주가 나간 품목은 되돌리지 않고 목록으로만 알려 주므로, 구매 담당자에게 전달한 뒤 직접 수정해야 합니다."],
];

/** Eleven screens of Korean prose with three heading levels, nested lists, a callout, a quote and names too long to fit. */
function longKorean() {
  const parts = KO.flatMap(([title, body], i) => [
    `## ${i + 1}. ${title}`,
    body,
    `코드는 \`app/inventory/reconcile_${i + 1}.py\`에 있고, 설정값 \`INVENTORY_RECONCILIATION_ALLOWED_DIFFERENCE_PERCENTAGE\`로 허용 범위를 바꿀 수 있습니다. ${body}`,
    `### ${title}에서 자주 묻는 질문`,
    "- 창고가 새로 생기면 다음 실행부터 자동으로 포함됩니다.\n  - 단, 기준 수량이 없으면 첫 실사가 끝날 때까지 건너뜁니다.\n    - 건너뛴 창고는 실행 요약의 마지막 줄에 나옵니다.\n- 주말에도 같은 시각에 실행되며, 공휴일이라고 해서 멈추지 않습니다. 오래 걸리는 창고가 있으면 다음 창고의 시작이 늦어질 수 있습니다.\n- 담당자가 바뀌면 알림 받는 사람 목록도 함께 바꿔야 합니다.",
    `### ${title} 점검 순서`,
    "1. 실행 기록에서 시작 시각과 끝난 시각을 확인합니다.\n2. 차이가 큰 품목부터 열어 보고 마지막 입고 내역과 비교합니다.\n   1. 입고가 두 번 기록됐는지 봅니다.\n   2. 반품이 빠졌는지 봅니다.\n3. 고친 내용을 실행 기록에 남깁니다.",
    i === 1 ? "> [!WARNING]\n> 실사 중인 창고에서는 이 작업을 직접 실행하지 마세요. 세고 있던 수량이 바뀝니다." : i === 2 ? "> 숫자가 맞지 않을 때는 시스템보다 창고를 먼저 믿습니다." : "",
    body,
  ]);
  return `# 재고 맞추기 작업의 동작 방식과 장애 대응 절차\n\n${KO[0][1]}\n\n자세한 표는 [되돌리는 방법](#5-되돌리는-방법)과 [용어 정리](#2-용어-정리)를 참고하세요. 주소는 https://example.com/runbooks/inventory/reconciliation/2026/12/very-long-address-without-any-break-point-in-it 입니다.\n\n${parts.filter(Boolean).join("\n\n")}\n`;
}

/** Tables from two columns to nine, with long Korean cells and code that must not break apart. */
function tables() {
  const wide = Array.from({ length: 12 }, (_, i) => `| \`warehouse_${i + 1}\` | 중앙 물류센터 ${i + 1}층 | \`2026-12-${String(i + 1).padStart(2, "0")}T02:00:00+09:00\` | ${(i + 1) * 1204} | ${(i + 1) * 1198} | 0.${i}% | 자동 확인 | \`reconcile_job_${i + 1}_finished\` | 담당자가 확인하면 다음 발주부터 다시 포함됩니다 |`).join("\n");
  return `# 재고 상태 값과 오류 코드 표

상태와 오류 코드를 한곳에 모았습니다.

## 상태 값

| 상태 | 뜻 |
|---|---|
| \`matched\` | 예상 수량과 기준 수량이 같음 |
| \`different\` | 차이가 허용 범위를 넘어 확인이 필요함 |
| \`skipped\` | 기준 수량이 없어 이번 실행에서 빠짐 |

## 오류 코드

| 코드 | 언제 나오나 | 어떻게 하나 |
|---|---|---|
| \`INVENTORY_LOCK_TIMEOUT\` | 다른 작업이 같은 창고를 십 분 넘게 잡고 있을 때 나옵니다 | 앞선 작업이 끝났는지 확인하고, 끝났는데도 남아 있으면 잠금을 풀어 주세요 |
| \`BASELINE_NOT_FOUND\` | 새 창고인데 아직 첫 실사를 하지 않았을 때 나옵니다 | 실사 일정을 잡은 뒤 기준 수량을 등록하면 다음 실행부터 포함됩니다 |

## 창고별 마지막 실행

| 창고 | 위치 | 실행 시각 | 예상 | 기준 | 차이 | 확인 | 이벤트 | 비고 |
|---|---|---|---:|---:|---:|---|---|---|
${wide}

## 권한

| 역할 | 보기 | 고치기 | 되돌리기 |
|---|:-:|:-:|:-:|
| 창고 직원 | 예 | 아니요 | 아니요 |
| 관리자 | 예 | 예 | 예 |
`;
}

/** Short prose between code blocks: a one-liner, a wide line that scrolls, and a long file. */
function code() {
  const long = Array.from({ length: 46 }, (_, i) => `def step_${i + 1}(session: Session, warehouse_id: int) -> int:\n    return session.scalar(select(func.count()).where(Item.warehouse_id == warehouse_id)) or ${i}`).join("\n\n");
  return `# 코드로 보는 재고 맞추기

짧은 예제부터 차례대로 따라 해 보세요.

## 설치

\`\`\`sh
uv sync && uv run alembic upgrade head
\`\`\`

## 한 창고만 실행하기

\`warehouse_id\`를 넘기면 그 창고만 다시 계산합니다. 결과는 \`ReconcileResult\`로 돌아옵니다.

\`\`\`python
from app.inventory.reconcile import reconcile

result = reconcile(session, warehouse_id=12, dry_run=True, allowed_difference_percentage=0.5, notify=["ops@example.com", "warehouse@example.com"], reason="quarterly count")
print(result.changed, result.skipped)
\`\`\`

### 응답

\`\`\`json
{ "warehouse_id": 12, "changed": 4, "skipped": 0 }
\`\`\`

## 단계별 전체 코드

\`\`\`python
${long}
\`\`\`

## 다음에 읽을 것

표는 상태 값 문서에 있습니다.
`;
}

const readme = () => `# Stockkeeper

Keeps the numbers in the warehouse and the numbers in the database the same, so nobody has to count twice. It runs every night, compares what should be on the shelf with what was counted last, and writes down every difference with the reason it thinks caused it.

## Features

- Compares every warehouse on its own, so one failure never stops the rest
- Explains each difference: a delivery booked twice, a return that was never entered, a count that is still going on
- Undoes a run, and only what that run changed

## Getting started

You need Python 3.12 and PostgreSQL 16. Clone the repository, then install and start it:

\`\`\`sh
uv sync
uv run stockkeeper serve --port 8000
\`\`\`

Open http://localhost:8000/docs to see every endpoint. The first run takes a few minutes because it reads the whole history; later runs only read what changed since the last one.

## Configuration

| Variable | Default | What it does |
|---|---|---|
| \`DATABASE_URL\` | none | Where the inventory lives |
| \`ALLOWED_DIFFERENCE\` | \`0.5\` | Percent a count may be off before someone is asked to look |

## How it works

The nightly job takes a lock per warehouse, recomputes the expected quantity from the last count and every movement since, and compares the two. When they are further apart than the allowed difference it records a finding and leaves the item out of automatic orders until a person confirms it.

### Locks

A lock is held for at most ten minutes. If a job dies, the next one waits for the lock to run out and then starts with the warehouse that was left unfinished.

## Contributing

Bug reports and pull requests are welcome. Please open an issue first when a change touches how differences are calculated.
`;

export const READING = {
  korean: { path: "docs/inventory/reconciliation-runbook.md", title: "재고 맞추기 작업의 동작 방식과 장애 대응 절차" },
  tables: { path: "docs/inventory/status-and-error-codes.md", title: "재고 상태 값과 오류 코드 표" },
  code: { path: "docs/inventory/reconcile-by-code.md", title: "코드로 보는 재고 맞추기" },
  readme: { path: "packages/stockkeeper/README.md", title: "Stockkeeper" },
};

export const readingFiles = () => ({ [READING.korean.path]: longKorean(), [READING.tables.path]: tables(), [READING.code.path]: code(), [READING.readme.path]: readme() });

/** Runs in the page: how many characters each full line of the paragraphs `where` finds holds, and any Korean word cut between two lines. */
export function linesOf(where = "article [data-doc-body] p") {
  const full = [];
  const split = [];
  const paragraphs = [...document.querySelectorAll(where)].filter((p) => p.innerText.length > 80 && !p.querySelector("code, a"));
  for (const p of paragraphs) {
    const walker = document.createTreeWalker(p, NodeFilter.SHOW_TEXT);
    let line = "";
    let at = null;
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      for (let i = 0; i < node.data.length; i++) {
        const range = document.createRange();
        range.setStart(node, i);
        range.setEnd(node, i + 1);
        const box = range.getClientRects()[0];
        if (box && box.width > 0) {
          const middle = box.top + box.height / 2;
          if (at !== null && middle - at > 8) {
            if (/[가-힣]$/.test(line) && /[가-힣]/.test(node.data[i])) split.push(`${line.slice(-6)}|${node.data.slice(i, i + 6)}`);
            full.push(line.trim().length);
            line = "";
          }
          at = middle;
        }
        line += node.data[i];
      }
    }
  }
  return { full, split };
}
