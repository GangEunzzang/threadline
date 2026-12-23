self.addEventListener("install", () => self.skipWaiting());
self.addEventListener("activate", (event) => event.waitUntil(self.clients.claim()));

const copy = {
  en: {
    run_done: "The agent finished. Take a look.",
    run_failed: "The agent’s run failed.",
    run_interrupted: "Threadline stopped the agent’s run.",
    run_ended: "The agent’s run ended early.",
    asked: "The agent asked: {question}",
    blocked: "The agent needs permission to run {what}.",
    spec_question: "The agent asked {n} question about the spec.",
    spec_questions: "The agent asked {n} questions about the spec.",
    checks_failed: "Checks failed.",
    screen_failed: "The {name} screen check failed.",
    ci_failed: "CI checks failed on the pull request: {names}.",
    pr_merged: "Pull request merged. The feature is shipped.",
    pr_closed: "Pull request closed without merging.",
    designs_ready_one: "{n} design is ready to pick.",
    designs_ready: "{n} designs are ready to pick.",
    no_designs: "No designs came back.",
    checks_passed: "Checks passed.",
    merged: "Merged into {target}.",
    pr_opened: "Pull request opened.",
    docs_ready: "Doc changes are ready to review.",
    auto_question: "Needs you · a question",
    auto_checks_failed: "Needs you · checks failed",
    auto_pr: "Opened a PR",
    auto_pr_number: "Opened PR #{n}",
    auto_nothing: "Done · nothing to change",
    auto_files_one: "Done · {n} file",
    auto_files: "Done · {n} files",
    auto_failed: "Failed · {reason}",
    auto_missed: "Skipped · Mac was off or asleep",
    auto_near_limit: "Skipped · near the plan limit",
    auto_still_running: "Skipped · last run still going",
    test: "Notifications work on this phone.",
  },
  ko: {
    run_done: "에이전트 작업 완료",
    run_failed: "에이전트 작업 실패",
    run_interrupted: "Threadline이 에이전트 작업을 멈춤",
    run_ended: "에이전트 작업이 중간에 끝남",
    asked: "에이전트 질문: {question}",
    blocked: "{what} 실행 권한 요청",
    spec_question: "스펙 질문 {n}개",
    spec_questions: "스펙 질문 {n}개",
    checks_failed: "점검 실패",
    screen_failed: "{name} 화면 점검 실패",
    ci_failed: "PR CI 점검 실패: {names}",
    pr_merged: "PR 병합, 출시 완료",
    pr_closed: "PR이 병합되지 않고 닫힘",
    designs_ready_one: "디자인 시안 {n}개 선택 가능",
    designs_ready: "디자인 시안 {n}개 선택 가능",
    no_designs: "디자인 시안 없음",
    checks_passed: "점검 통과",
    merged: "{target}에 병합",
    pr_opened: "PR 열림",
    docs_ready: "검토할 문서 변경 있음",
    auto_question: "내 차례 · 질문",
    auto_checks_failed: "내 차례 · 점검 실패",
    auto_pr: "PR 열림",
    auto_pr_number: "PR #{n} 열림",
    auto_nothing: "완료 · 변경 없음",
    auto_files_one: "완료 · 파일 {n}개",
    auto_files: "완료 · 파일 {n}개",
    auto_failed: "실패 · {reason}",
    auto_missed: "건너뜀 · Mac 꺼짐 또는 잠자기",
    auto_near_limit: "건너뜀 · 한도 임박",
    auto_still_running: "건너뜀 · 이전 실행 진행 중",
    test: "이 휴대폰에서 알림 수신 가능",
  },
};

/** The daemon sends a code and values; the phone writes the sentence in its own language. */
function sayText(say, lang) {
  if (!say || !say.code) return "";
  const dict = (lang || self.navigator.language || "en").toLowerCase().startsWith("ko") ? copy.ko : copy.en;
  const vars = say.vars || {};
  const one = vars.n === "1" && ["spec_questions", "designs_ready", "auto_files"].includes(say.code);
  const code = one ? (say.code === "spec_questions" ? "spec_question" : `${say.code}_one`) : say.code;
  const text = dict[code] || copy.en[code] || "";
  return text.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? vars[k] : m));
}

self.addEventListener("push", (event) => {
  let data = {};
  try {
    data = event.data ? event.data.json() : {};
  } catch {
    data = { body: event.data ? event.data.text() : "" };
  }
  const title = data.title || "Threadline";
  event.waitUntil(
    self.registration.showNotification(title, {
      body: sayText(data.say, data.lang) || data.body || "",
      tag: data.tag,
      data: { url: data.url || "/" },
      icon: "/icon-192.png",
      badge: "/icon-192.png",
    }),
  );
});

self.addEventListener("notificationclick", (event) => {
  event.notification.close();
  const url = new URL(event.notification.data?.url || "/", self.location.origin).href;
  event.waitUntil(
    self.clients.matchAll({ type: "window", includeUncontrolled: true }).then((windows) => {
      const open = windows.find((w) => w.url.startsWith(self.location.origin));
      if (open) return open.navigate(url).then((w) => (w || open).focus());
      return self.clients.openWindow(url);
    }),
  );
});
