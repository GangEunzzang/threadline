import { useMutation, useQueryClient } from "@tanstack/react-query";
import type { FeatureView } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import type { ReactNode } from "react";
import { call } from "./api";
import { useT, type Dict } from "./i18n";
import type { Need } from "./model";
import { href } from "./route";
import { sayText } from "./say";
import ui from "./ui.module.css";

const text: Dict<
  | "needsYou" | "open" | "approveTitle" | "approve" | "asked" | "reply" | "permission" | "limit" | "limitAt" | "failed_design" | "failed_build"
  | "failed_qa" | "failed_ship" | "decide_design" | "decide_build" | "decide_qa" | "ready" | "answerInChat" | "moreQuestions"
> = {
  en: {
    needsYou: "{title} needs you",
    open: "Open",
    approveTitle: "The spec is ready. Approve it to start building.",
    approve: "Approve spec",
    asked: "{text}",
    reply: "Reply",
    permission: "Wants to run {text}",
    limit: "Hit the plan limit.",
    limitAt: "Hit the plan limit. Goes on at {time}.",
    failed_design: "No designs came back.",
    failed_build: "The agent’s run failed.",
    failed_qa: "Checks failed.",
    failed_ship: "CI checks failed on the pull request.",
    decide_design: "Pick a design or skip it on the Mac.",
    decide_build: "Tell the agent what to build.",
    decide_qa: "Run checks on the Mac.",
    ready: "Ready to ship from the Mac.",
    answerInChat: "Answer",
    moreQuestions: "+{n} more",
  },
  ko: {
    needsYou: "{title} 확인 필요",
    open: "열기",
    approveTitle: "스펙 준비 완료. 승인하면 구현 시작",
    approve: "스펙 승인",
    asked: "{text}",
    reply: "답하기",
    permission: "{text} 실행 권한 요청",
    limit: "사용 한도 도달",
    limitAt: "사용 한도 도달. {time}에 이어서 진행",
    failed_design: "디자인 시안이 오지 않았어요.",
    failed_build: "에이전트 작업 실패",
    failed_qa: "점검 실패",
    failed_ship: "PR CI 점검 실패",
    decide_design: "Mac에서 시안 선택 또는 건너뛰기",
    decide_build: "에이전트에게 만들 내용 전달",
    decide_qa: "Mac에서 점검 실행",
    ready: "Mac에서 출시 가능",
    answerInChat: "답하기",
    moreQuestions: "+{n}개 더",
  },
};

export function NeedCard({ repo, feature, need, inChat = false }: { repo: string; feature: FeatureView; need: Need; inChat?: boolean }) {
  const t = useT(text);
  const client = useQueryClient();
  const done = (f: FeatureView) => {
    client.setQueryData(["feature", repo, f.id], f);
    void client.invalidateQueries({ queryKey: ["features", repo] });
    void client.invalidateQueries({ queryKey: ["thread", repo, f.id] });
  };
  const answer = useMutation({ mutationFn: (p: { question: string; answer: string }) => call("spec.answer", { repo, id: feature.id, ...p }), onSuccess: done });
  const approve = useMutation({ mutationFn: () => call("spec.approve", { repo, id: feature.id }), onSuccess: done });
  const chat = href({ name: "feature", repo, id: feature.id, view: "chat" });
  const busy = answer.isPending || approve.isPending;
  const failure = (answer.error ?? approve.error)?.message;

  let body: string;
  let actions: ReactNode = null;
  let mono = false;
  switch (need.kind) {
    case "questions": {
      const q = need.questions[0];
      body = q ? q.question : "";
      actions = q && (
        <span className={ui.actions}>
          {q.options.length > 0 ? (
            q.options.map((o, i) => (
              <button key={o} className={i === 0 ? ui.primary : ui.secondary} disabled={busy} onClick={() => answer.mutate({ question: q.id, answer: o })}>
                {o}
              </button>
            ))
          ) : (
            <a className={ui.primary} href={chat}>
              {t("answerInChat")}
            </a>
          )}
        </span>
      );
      if (need.questions.length > 1) body = `${body} · ${t("moreQuestions", { n: need.questions.length - 1 })}`;
      break;
    }
    case "approve":
      body = t("approveTitle");
      actions = (
        <span className={ui.actions}>
          <button className={ui.primary} disabled={busy} onClick={() => approve.mutate()}>
            {t("approve")}
          </button>
        </span>
      );
      break;
    case "asked":
      body = need.text;
      if (!inChat) actions = <span className={ui.actions}><a className={ui.primary} href={chat}>{t("reply")}</a></span>;
      break;
    case "permission":
      body = t("permission", { text: need.text });
      mono = true;
      break;
    case "limit":
      body = need.resets ? t("limitAt", { time: new Date(need.resets).toLocaleTimeString([], { hour: "numeric", minute: "2-digit" }) }) : t("limit");
      break;
    case "failed":
      body = t(`failed_${need.stage}` as "failed_build");
      break;
    case "decide":
      body = (need.stage === "build" && sayText(need.say)) || t(`decide_${need.stage}` as "decide_build");
      break;
    case "ready":
      body = t("ready");
      break;
  }

  const bad = need.kind === "failed" || need.kind === "limit";
  return (
    <div className={inChat ? `${ui.card} ${ui.cardLine}` : ui.card} role="group" aria-label={t("needsYou", { title: feature.title })}>
      <span className={bad ? `${ui.cardHead} ${ui.bad}` : ui.cardHead}>
        <Icon name={need.kind === "permission" ? "lock" : "inbox"} size={15} />
        {t("needsYou", { title: feature.title })}
        {!inChat && <a href={chat}>{t("open")}</a>}
      </span>
      <span className={mono ? ui.mono : ui.cardText}>{body}</span>
      {actions}
      {failure && <span className={ui.bad}>{failure}</span>}
    </div>
  );
}
