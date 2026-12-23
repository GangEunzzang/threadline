// The big fixture: a backend shaped like a large real one, generated so nothing private is ever copied.
// ~42 domains, 1,000+ endpoints, 60+ docs with long Korean titles and long romanized file names, features with
// long Korean titles, and one feature whose chat is 100+ messages long.
//   const big = await bigRepo(t)                →  { repo, ids: { long, failed, draft } }
//   const big = await bigRepo(t, { chat: 12 })  →  a shorter chat, for journeys that don't read it
const DOMAINS = [
  ["accounts", "계정과 접근 권한"], ["staff_members", "직원과 근무 일정"], ["store_branches", "지점과 매장 운영"], ["inventory_items", "재고와 입출고 내역"],
  ["purchase_orders", "발주와 공급 업체"], ["sales_orders", "주문과 결제 흐름"], ["billing_invoices", "청구서와 세금 계산"], ["refund_requests", "환불과 취소 처리"],
  ["customer_profiles", "고객 정보와 등급"], ["loyalty_points", "포인트 적립과 사용"], ["discount_coupons", "쿠폰과 할인 정책"], ["delivery_routes", "배송 경로와 기사 배정"],
  ["shipment_tracking", "배송 추적과 알림"], ["warehouse_zones", "창고 구역과 적재"], ["product_catalog", "상품 카탈로그와 옵션"], ["price_rules", "가격 규칙과 프로모션"],
  ["attendance_records", "출결 기록과 근태 관리"], ["payroll_runs", "급여 정산과 명세서"], ["consultation_notes", "상담 기록과 후속 조치"], ["notification_templates", "알림 템플릿과 발송 이력"],
  ["message_campaigns", "메시지 캠페인과 수신 동의"], ["report_exports", "보고서 내보내기와 예약"], ["dashboard_widgets", "대시보드 위젯 구성"], ["audit_logs", "감사 로그와 변경 이력"],
  ["file_attachments", "첨부 파일과 저장소"], ["survey_forms", "설문 양식과 응답 집계"], ["reservation_slots", "예약 시간대와 대기 명단"], ["membership_plans", "멤버십 요금제와 갱신"],
  ["partner_settlements", "제휴사 정산과 수수료"], ["tax_documents", "세무 서류와 신고 자료"], ["support_tickets", "고객 문의와 처리 현황"], ["knowledge_articles", "도움말 문서와 검색"],
  ["device_registrations", "기기 등록과 푸시 토큰"], ["feature_flags", "기능 플래그와 점진 배포"], ["integration_webhooks", "외부 연동과 웹훅"], ["scheduled_jobs", "예약 작업과 재시도"],
  ["search_indexes", "검색 색인과 동기화"], ["access_policies", "접근 정책과 역할 묶음"], ["organization_units", "조직 단위와 권한 상속"], ["calendar_events", "일정과 반복 규칙"],
  ["feedback_reviews", "후기와 평점 관리"], ["system_settings", "시스템 설정과 환경 값"],
];

const VERBS = [
  ["get", "", "list"], ["post", "", "create"], ["get", "/{item_id}", "read"], ["put", "/{item_id}", "replace"], ["patch", "/{item_id}", "update"], ["delete", "/{item_id}", "remove"],
  ["get", "/search", "search"], ["post", "/bulk", "bulk_create"], ["post", "/bulk/archive", "bulk_archive"], ["get", "/export", "export_csv"], ["post", "/import", "import_csv"],
  ["get", "/{item_id}/history", "read_history"], ["post", "/{item_id}/restore", "restore"], ["post", "/{item_id}/duplicate", "duplicate"], ["get", "/{item_id}/attachments", "list_attachments"],
  ["post", "/{item_id}/attachments", "add_attachment"], ["delete", "/{item_id}/attachments/{attachment_id}", "remove_attachment"], ["get", "/{item_id}/comments", "list_comments"],
  ["post", "/{item_id}/comments", "add_comment"], ["get", "/summary/by-month", "summarize_by_month"], ["get", "/summary/by-branch", "summarize_by_branch"], ["post", "/{item_id}/approve", "approve"],
  ["post", "/{item_id}/reject", "reject"], ["get", "/{item_id}/permissions", "read_permissions"], ["put", "/{item_id}/permissions", "replace_permissions"],
];

/** Every endpoint's summary is a full sentence, as long as the ones real backends write: a short one hides a summary column squeezed to a sliver. */
const SUMMARY = "분기 마감 전에 지점별 차이를 다시 확인하고, 권한이 없는 직원의 요청은 거절한 뒤 감사 로그에 남깁니다.";

const pascal = (s) => s.split("_").map((p) => p[0].toUpperCase() + p.slice(1)).join("");
const kebab = (s) => s.replaceAll("_", "-");

function router(slug, title) {
  const lines = ['from fastapi import APIRouter, Depends, HTTPException', "", `from app.${slug} import service`, `from app.${slug}.schemas import ${pascal(slug)}In, ${pascal(slug)}Out`, "from app.security import require_staff", "", "router = APIRouter()", ""];
  for (const [method, path, name] of VERBS) {
    const params = [...path.matchAll(/\{(\w+)\}/g)].map((m) => `${m[1]}: int`);
    if (method === "post" || method === "put" || method === "patch") params.push(`payload: ${pascal(slug)}In`);
    if (name.includes("permissions") || name === "approve" || name === "reject") params.push("staff=Depends(require_staff)");
    lines.push("", `@router.${method}("${path}")`, `def ${name}_${slug}(${params.join(", ")}) -> dict:`, `    """${title}: ${name.replaceAll("_", " ")}. ${SUMMARY}"""`, `    return service.${name}(${params.filter((p) => p.endsWith(": int")).map((p) => p.split(":")[0]).join(", ")})`, "");
  }
  return lines.join("\n");
}

function service(slug) {
  const lines = [`from app.${slug}.models import ${pascal(slug)}`, "", `_rows: dict[int, ${pascal(slug)}] = {}`, ""];
  for (const [, path, name] of VERBS) {
    const args = [...path.matchAll(/\{(\w+)\}/g)].map((m) => `${m[1]}: int`).join(", ");
    lines.push("", `def ${name}(${args}) -> dict:`, `    return {"domain": "${slug}", "action": "${name}"}`, "");
  }
  return lines.join("\n");
}

const models = (slug, i) => `from sqlalchemy import ForeignKey, String
from sqlalchemy.orm import Mapped, mapped_column

from app.tables import Base


class ${pascal(slug)}(Base):
    __tablename__ = "${slug}"

    id: Mapped[int] = mapped_column(primary_key=True)
    name: Mapped[str] = mapped_column(String(120))
    status: Mapped[str] = mapped_column(String(20), default="active")
    ${DOMAINS[(i + 1) % DOMAINS.length][0]}_id: Mapped[int | None] = mapped_column(ForeignKey("${DOMAINS[(i + 1) % DOMAINS.length][0]}.id"))


class ${pascal(slug)}History(Base):
    __tablename__ = "${slug}_history"

    id: Mapped[int] = mapped_column(primary_key=True)
    ${slug}_id: Mapped[int] = mapped_column(ForeignKey("${slug}.id"))
    changed_by: Mapped[str] = mapped_column(String(80))
`;

const schemas = (slug) => `from pydantic import BaseModel


class ${pascal(slug)}In(BaseModel):
    name: str
    status: str = "active"


class ${pascal(slug)}Out(${pascal(slug)}In):
    id: int
`;

const DOC_KINDS = [
  ["guide", "운영 가이드", "처음 맡은 사람이 하루 안에 따라 할 수 있도록 순서대로 정리한 안내"],
  ["runbook", "장애 대응 절차", "알림을 받았을 때 무엇부터 확인하고 누구에게 알릴지 적어 둔 절차"],
  ["reference", "API 레퍼런스와 응답 형식 정리", "요청과 응답의 필드, 오류 코드와 권한을 표로 정리한 문서"],
];

function doc(slug, title, [kind, kindTitle, lead], i) {
  const rows = VERBS.slice(0, 9).map(([m, p, n]) => `| \`${m.toUpperCase()}\` | \`/${kebab(slug)}${p}\` | \`app/${slug}/router.py\` | ${n.replaceAll("_", " ")} |`).join("\n");
  return `# ${title} ${kindTitle}: 분기 마감 전에 반드시 확인해야 하는 항목과 예외 처리

${lead}입니다. 코드는 \`app/${slug}/router.py\`와 \`app/${slug}/service.py\`에 있고, 표는 \`${slug}\`와 \`${slug}_history\`를 씁니다.

## 한눈에 보기

- [ ] 마감 전날까지 \`${slug}_history\`에 누락된 변경이 없는지 확인
- [x] 권한이 없는 직원에게 \`403\`이 나가는지 확인
- 관련 문서: [${DOMAINS[(i + 3) % DOMAINS.length][1]}](../${DOMAINS[(i + 3) % DOMAINS.length][0]}/${kind}-${kebab(DOMAINS[(i + 3) % DOMAINS.length][0])}-quarterly-closing-checklist.md)

## 엔드포인트

| 메서드 | 경로 | 파일 | 하는 일 |
|---|---|---|---|
${rows}

## 자주 생기는 문제

1. 대량 등록(\`POST /${kebab(slug)}/bulk\`)이 중간에 멈추면 이미 들어간 행은 그대로 남습니다.
   - 같은 파일을 다시 올리기 전에 \`GET /${kebab(slug)}/search?status=pending\`으로 남은 행을 확인하세요.
   - 중복이 생겼다면 *(권장)* \`POST /${kebab(slug)}/bulk/archive\`로 묶어서 보관 처리합니다.
2. 내보내기가 30초를 넘기면 예약 작업으로 넘어가고, 끝나면 알림이 옵니다.
3. 월별 요약은 자정 기준으로 다시 계산되므로 당일 수치는 한 시간까지 늦을 수 있습니다.

\`\`\`sh
uv run pytest tests/${slug} -q
\`\`\`
`;
}

/** Every generated file of the big repository, by path. */
export function bigRepoFiles() {
  const files = {};
  const includes = [];
  DOMAINS.forEach(([slug, title], i) => {
    files[`app/${slug}/__init__.py`] = "";
    files[`app/${slug}/router.py`] = router(slug, title);
    files[`app/${slug}/service.py`] = service(slug);
    files[`app/${slug}/models.py`] = models(slug, i);
    files[`app/${slug}/schemas.py`] = schemas(slug);
    files[`tests/${slug}/test_${slug}_service.py`] = `from app.${slug} import service\n\n\ndef test_list_${slug}():\n    assert service.list()["domain"] == "${slug}"\n`;
    includes.push([slug, `from app.${slug}.router import router as ${slug}`, `app.include_router(${slug}, prefix="/${kebab(slug)}", tags=["${slug}"])`]);
    const kinds = i % 2 === 0 ? DOC_KINDS.slice(0, 2) : DOC_KINDS.slice(2);
    for (const k of kinds) files[`docs/${slug}/${k[0]}-${kebab(slug)}-quarterly-closing-checklist.md`] = doc(slug, title, k, i);
  });
  files["app/__init__.py"] = "";
  files["app/tables.py"] = "from sqlalchemy.orm import DeclarativeBase\n\n\nclass Base(DeclarativeBase):\n    pass\n";
  files["app/security.py"] = "def require_staff() -> dict:\n    return {\"role\": \"staff\"}\n";
  files["app/main.py"] = `from fastapi import FastAPI\n\n${includes.map((x) => x[1]).join("\n")}\n\napp = FastAPI(title="Acme operations")\n${includes.map((x) => x[2]).join("\n")}\n\n\n@app.get("/health")\ndef health() -> dict[str, str]:\n    return {"status": "ok"}\n`;
  files["docs/architecture-overview-of-the-operations-platform-and-its-boundaries.md"] = `# 운영 플랫폼 아키텍처 개요: 도메인 경계와 데이터 흐름, 그리고 배포 단위\n\n도메인 ${DOMAINS.length}개가 FastAPI 서비스 하나에 모여 있습니다. 각 도메인은 \`app/<domain>\` 아래에 라우터, 서비스, 모델, 스키마를 둡니다.\n\n${DOMAINS.map(([s, t]) => `- \`app/${s}\` — ${t}`).join("\n")}\n`;
  files["docs/onboarding-first-week-checklist-for-new-backend-engineers.md"] = "# 새로 온 백엔드 엔지니어의 첫 주 체크리스트와 자주 묻는 질문 모음\n\n1. 저장소를 받고 `uv sync`를 실행합니다.\n2. `uv run pytest -q`가 통과하는지 확인합니다.\n3. 맡을 도메인의 운영 가이드를 읽습니다.\n";
  files["docs/decisions/0001-one-service-many-domains.md"] = "# 0001 · 서비스 하나에 여러 도메인을 두기로 한 결정\n\n배포 단위를 나누는 비용이 팀 규모보다 크다고 판단해 도메인을 폴더로만 나눕니다.\n";
  return files;
}

const LEDGERS = ["settlement", "inventory", "membership", "delivery", "campaign", "attendance", "payroll", "consultation", "reservation", "partner", "survey", "catalog"];

/**
 * A data layer as wide as a large real one, for the database reference: 12 folders of 36 models (432 tables) with long
 * names, Korean column comments, keys that point across folders, and temporary tables declared without a model.
 *   t.fixture("bigco", { files: { ...bigRepoFiles(), ...bigDatabaseFiles() } })
 */
export function bigDatabaseFiles() {
  const files = {};
  const table = (area, i) => `${area}_adjustment_approval_history_${String(i).padStart(2, "0")}`;
  LEDGERS.forEach((area, a) => {
    const next = LEDGERS[(a + 1) % LEDGERS.length];
    const lines = ["from sqlalchemy import Boolean, Column, DateTime, ForeignKey, Integer, MetaData, Numeric, String, Table", "", "from app.tables import Base", ""];
    for (let i = 0; i < 36; i++) {
      lines.push(
        "",
        `class ${pascal(table(area, i))}(Base):`,
        `    __tablename__ = "${table(area, i)}"`,
        "",
        `    id = Column(Integer, primary_key=True, comment="기본 키")`,
        `    ${next}_reference_id = Column(Integer, ForeignKey("${table(next, i)}.id"), nullable=False, comment="다음 원장의 같은 순번 행")`,
        `    external_settlement_reference_code = Column(String(64), unique=True, nullable=False, comment="외부 정산 시스템의 참조 코드")`,
        `    approval_state = Column(String(20), nullable=False, default="waiting", comment="승인 상태: waiting, approved, rejected")`,
        `    adjusted_amount_including_tax = Column(Numeric(18, 4), nullable=True, comment="세금을 포함한 조정 금액")`,
        `    last_modified_by_operator_account_identifier = Column(String(80), nullable=True, comment="마지막으로 고친 운영자 계정")`,
        `    is_archived = Column(Boolean, nullable=False, default=False)`,
        `    approved_at = Column(DateTime, nullable=True)`,
        "",
      );
    }
    files[`app/${area}_ledger/__init__.py`] = "";
    files[`app/${area}_ledger/models.py`] = lines.join("\n");
    files[`app/${area}_ledger/repository.py`] = `from sqlalchemy import Column, Integer, MetaData, String, Table\n\n# 조회 조건을 임시 테이블에 담아 조인한다\n${area.toUpperCase()}_PICKED_ROWS = Table(\n    "#${area}_picked_rows",\n    MetaData(),\n    Column("row_id", Integer, primary_key=True),\n    Column("reason", String(40)),\n)\n`;
  });
  files["docs/data-layer-notes-for-the-settlement-ledgers.md"] = `# 정산 원장 데이터 구조 메모\n\n조정 이력은 [${table("settlement", 0)}](../threadline/reference/database.md#${table("settlement", 0)}) 테이블에서 시작합니다.\n`;
  return files;
}

export const BIG = { domains: DOMAINS.length, endpoints: DOMAINS.length * VERBS.length + 1, docs: Object.keys(bigRepoFiles()).filter((p) => p.startsWith("docs/")).length + 1 };

const LONG_TITLES = [
  "전체 지점의 분기별 재고 실사 결과를 한 화면에서 비교하고 차이가 큰 품목만 골라 다시 세도록 요청하는 흐름 리팩토링",
  "직원 근무 일정 변경 요청이 승인되면 급여 정산과 출결 기록에 같은 날 자동으로 반영되도록 연결",
  "환불 요청을 처리할 때 포인트와 쿠폰을 함께 되돌리고 고객에게 보낼 안내 문구를 미리 보여 주기",
];

const SPEC = (title) => `${title}

## Problem
지점마다 실사 결과를 엑셀로 따로 보내서 본사가 차이를 찾는 데 이틀이 걸립니다. \`inventory_items\`와 \`warehouse_zones\`의 수치가 서로 다를 때 어느 쪽이 맞는지 알 방법이 없습니다.

## Done when
- \`GET /inventory-items/summary/by-branch\`가 지점별 차이를 한 번에 돌려준다
- 차이가 5% 넘는 품목만 \`POST /inventory-items/bulk\`로 재실사 요청을 만든다
- 권한이 없는 직원은 \`403\`을 받는다
- 기존 \`export_csv_inventory_items\` 응답 형식은 바뀌지 않는다

## Out of scope
- 실사 앱 화면 변경

## Risks
- 대량 요청이 30초를 넘으면 예약 작업으로 넘겨야 합니다
`;

const REPLY = (n) => `${n}번째 단계를 마쳤어요.

1. \`app/inventory_items/service.py\`의 \`summarize_by_branch\`를 고쳤어요.
   - 지점이 없는 행은 건너뜁니다.
   - *(추천)* 차이 기준은 설정값으로 뺐어요.
2. 테스트 \`tests/inventory_items/test_inventory_items_service.py\`를 추가했어요.

| 지점 | 차이 | 상태 |
|---|---|---|
| 강남 1호점 | 3.2% | 통과 |
| 해운대 중앙점 | 7.9% | 재실사 |

\`\`\`sh
uv run pytest tests/inventory_items -q
\`\`\`
`;

/**
 * Opens the big repository with three long-titled features: one built over a long chat, one whose run failed, one still a draft.
 * `chat` is how many messages the person sends in the long one (each gets an answer, so 52 makes 104 messages).
 */
export async function bigRepo(t, { chat = 52, view = { name: "features" } } = {}) {
  await t.open(t.fixture("bigco", { files: bigRepoFiles() }), view);
  t.scenario([
    { match: "실패하는 요청", mode: "edit", error: true, text: "테스트를 돌리다 멈췄어요.", result: "pytest가 실패했어요." },
    {
      mode: "edit",
      text: REPLY(1),
      tools: [{ name: "Read", target: "app/inventory_items/service.py" }, { name: "Bash", target: "uv run pytest tests/inventory_items/test_inventory_items_service.py -q --maxfail=1 --disable-warnings" }],
      edits: { "app/inventory_items/notes.md": "# 재실사 메모\n" },
      result: "지점별 차이 요약을 고쳤어요.",
    },
  ]);
  const made = [];
  for (const title of LONG_TITLES) made.push(await t.rpc("feature.create", { repo: t.repo, description: SPEC(title) }));
  const [long, failed, draft] = made;
  await t.rpc("spec.approve", { repo: t.repo, id: long.id });
  for (let i = 0; i < chat; i++) {
    await t.rpc("message.send", { repo: t.repo, id: long.id, text: `${i + 1}번째 요청: \`summarize_by_branch\`에서 지점 ${i + 1}의 차이가 5%를 넘으면 재실사 대상으로 표시해 주세요.`, agent: null, allow_commands: null, attachments: [] });
    await t.idle(long.id, 60_000);
  }
  await t.rpc("spec.approve", { repo: t.repo, id: failed.id });
  await t.rpc("message.send", { repo: t.repo, id: failed.id, text: "실패하는 요청: 일정 변경을 급여 정산에 연결해 주세요.", agent: null, allow_commands: null, attachments: [] });
  await t.idle(failed.id, 60_000);
  await t.page.reload();
  return { repo: t.repo, ids: { long: long.id, failed: failed.id, draft: draft.id } };
}
