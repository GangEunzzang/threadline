import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { isThin, needOf } from "../../entities/feature";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRecordOnMac } from "../../shared/recordPlace";
import { useT, type Dict } from "../../shared/i18n";
import { ago } from "../../shared/time";
import styles from "./Spec.module.css";
import { Questions } from "./Questions";
import { SpecDoc } from "./SpecDoc";
import { useApproveSpec } from "./useApproveSpec";

const text: Dict<
  | "spec" | "saved" | "saving" | "editing" | "reviewing" | "reviewAgain" | "askReview" | "approving" | "approve"
  | "approved" | "approvedOnMac" | "readingSpec" | "answerFirst" | "help" | "noMore" | "document" | "edit" | "view" | "wider" | "narrower"
  | "draftTitle" | "draftBody" | "draft" | "drafting" | "draftingBody" | "writeMyself" | "metaApproved" | "metaDraft"
> = {
  en: {
    spec: "Spec",
    saved: "Saved",
    saving: "Saving…",
    editing: "Editing",
    reviewing: "Reviewing…",
    reviewAgain: "Review again",
    askReview: "Ask the agent to review",
    approving: "Approving…",
    approve: "Approve spec",
    approved: "Approved. Designs and the build follow this, and it is committed as {path} when you ship.",
    approvedOnMac: "Approved. Designs and the build follow this. It is kept on this Mac and never committed.",
    readingSpec: "The agent is reading the spec and the code. Its questions appear here.",
    answerFirst: "Answer the questions below to approve.",
    help: "Write what it should do and how you’ll know it’s done. Ask the agent to review it for gaps, then approve to let it start.",
    noMore: "The agent had no more questions.",
    document: "Document",
    edit: "Edit",
    view: "Spec view",
    wider: "Wider",
    narrower: "Show chat",
    draftTitle: "Let the agent write the spec",
    draftBody: "From your request it fills in the problem, done-when, screens, journeys and risks, and asks what only you can decide.",
    draft: "Draft the spec",
    drafting: "Drafting the spec…",
    draftingBody: "The agent is reading the code and the map. You’ll only need to edit.",
    writeMyself: "Write it myself",
    metaApproved: "{id} · Approved · updated {when}",
    metaDraft: "{id} · Draft · updated {when}",
  },
  ko: {
    spec: "스펙",
    saved: "저장됨",
    saving: "저장 중…",
    editing: "고치는 중",
    reviewing: "검토 중…",
    reviewAgain: "다시 검토",
    askReview: "에이전트에게 검토 요청",
    approving: "승인 중…",
    approve: "스펙 승인",
    approved: "승인했어요. 디자인과 빌드가 이 스펙을 따르고, 출시할 때 {path} 파일로 커밋돼요.",
    approvedOnMac: "승인했어요. 디자인과 빌드가 이 스펙을 따라요. 이 Mac에만 저장되고 커밋되지 않아요.",
    readingSpec: "에이전트가 스펙과 코드를 읽고 있어요. 질문이 생기면 여기에 나와요.",
    answerFirst: "아래 질문에 답하면 승인할 수 있어요.",
    help: "무엇을 해야 하는지, 언제 다 됐다고 볼지 적어 주세요. 에이전트에게 빠진 곳을 검토받은 뒤 승인하면 작업을 시작해요.",
    noMore: "에이전트의 질문이 더 없어요.",
    document: "문서",
    edit: "편집",
    view: "스펙 보기",
    wider: "넓게",
    narrower: "채팅 보기",
    draftTitle: "에이전트가 스펙 쓰기",
    draftBody: "요청을 바탕으로 문제, 완료 조건, 화면, 사용 흐름, 위험을 채우고 직접 정할 것만 질문",
    draft: "스펙 초안 쓰기",
    drafting: "스펙 초안 쓰는 중…",
    draftingBody: "에이전트가 코드와 지도를 읽는 중. 고치기만 하면 됨",
    writeMyself: "직접 쓰기",
    metaApproved: "{id} · 승인됨 · {when} 수정",
    metaDraft: "{id} · 초안 · {when} 수정",
  },
};

function Skeleton() {
  return (
    <div className={styles.skeleton} aria-hidden>
      {[70, 40, 90, 85, 60, 40, 75].map((w, i) => (
        <span key={i} className={styles.skelLine} data-w={w} />
      ))}
    </div>
  );
}

const pending = new Map<string, () => Promise<void>>();

/** Saves what is typed in the open spec editor right away, so approving never misses the last keystrokes. */
export function flushSpec(id: string): Promise<void> {
  return pending.get(id)?.() ?? Promise.resolve();
}

export function SpecPanel({ repo, feature, wide, onWide }: { repo: string; feature: FeatureView; wide?: boolean; onWide?: (wide: boolean) => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const onMac = useRecordOnMac(repo);
  const [body, setBody] = useState(feature.spec);
  const [state, setState] = useState<"saved" | "editing" | "saving">("saved");
  const [mode, setMode] = useState<"doc" | "edit">("doc");
  const timer = useRef<number | undefined>(undefined);
  const approve = useApproveSpec(repo, feature.id);
  const [synced, setSynced] = useState(feature.spec);
  if (feature.spec !== synced && state === "saved") {
    setSynced(feature.spec);
    setBody(feature.spec);
  }
  const put = (view: FeatureView) => client.setQueryData(keys.feature(repo, feature.id), view);
  const review = useMutation({ mutationFn: () => call("spec.review", { repo, id: feature.id }), onSuccess: put });
  const draft = useMutation({ mutationFn: () => call("spec.draft", { repo, id: feature.id }), onSuccess: put });
  const openQuestions = feature.questions.filter((q) => !q.answer).length;
  const blocked = openQuestions > 0 || feature.reviewing;
  const thin = !feature.spec_approved && isThin(body);
  const drafting = feature.reviewing && thin;

  const latest = useRef(feature.spec);
  const save = useMutation({
    mutationFn: (text: string) => call("spec.edit", { repo, id: feature.id, body: text, base: synced }),
    onMutate: () => setState("saving"),
    onSuccess: (view, text) => {
      put(view);
      setSynced(text);
      setState(latest.current === text ? "saved" : "editing");
    },
    onError: () => setState("editing"),
  });

  useEffect(() => () => window.clearTimeout(timer.current), []);

  const onChange = (text: string) => {
    latest.current = text;
    setBody(text);
    setState("editing");
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => save.mutate(text), 600);
  };

  const flush = async () => {
    window.clearTimeout(timer.current);
    if (body !== feature.spec) await save.mutateAsync(body);
  };
  const flushRef = useRef(flush);
  useEffect(() => {
    flushRef.current = flush;
  });
  useEffect(() => {
    const id = feature.id;
    const run = () => flushRef.current();
    pending.set(id, run);
    return () => {
      if (pending.get(id) === run) pending.delete(id);
    };
  }, [feature.id]);

  const flushAndApprove = async () => {
    await flush();
    approve.mutate();
  };

  const specPath = `threadline/specs/${feature.id}.md`;
  const approvedText = t("approved", { path: "\u0000" }).split("\u0000");

  const editing = !feature.spec_approved && (mode === "edit" || (thin && !drafting && mode !== "doc"));
  const showDraftCard = thin && !feature.reviewing && mode === "doc";

  return (
    <div className={styles.panel}>
      <div className={styles.head}>
        {!feature.spec_approved ? (
          <span className={styles.seg} role="tablist" aria-label={t("view")}>
            <button role="tab" aria-selected={mode === "doc"} className={styles.segItem} onClick={() => setMode("doc")}>
              {t("document")}
            </button>
            <button role="tab" aria-selected={mode === "edit"} className={styles.segItem} onClick={() => setMode("edit")}>
              {t("edit")}
            </button>
          </span>
        ) : (
          <h2 className={styles.title}>{t("spec")}</h2>
        )}
        {!feature.spec_approved && (
          <span className={styles.saved} aria-live="polite">
            {state === "saved" ? t("saved") : state === "saving" ? t("saving") : t("editing")}
          </span>
        )}
        <span className={styles.grow} />
        {onWide && (
          <Button kind="ghost" aria-pressed={!!wide} icon={<Icon name={wide ? "comment" : "splitRight"} size={14} />} onClick={() => onWide(!wide)}>
            {wide ? t("narrower") : t("wider")}
          </Button>
        )}
        {!feature.spec_approved && (
          <Button
            icon={<Icon name="agents" size={13} />}
            disabled={feature.reviewing || review.isPending || !!feature.last_run?.running}
            onClick={() => {
              window.clearTimeout(timer.current);
              const pending = body !== feature.spec ? save.mutateAsync(body) : Promise.resolve(null);
              void pending.then(() => review.mutate());
            }}
          >
            {feature.reviewing ? t("reviewing") : feature.questions.length > 0 ? t("reviewAgain") : t("askReview")}
          </Button>
        )}
        {!feature.spec_approved && (
          <Button kind={needOf(feature)?.approve ? "primary" : "secondary"} icon={<Icon name="check" size={14} />} onClick={() => void flushAndApprove()} disabled={approve.isPending || !body.trim() || blocked}>
            {approve.isPending ? t("approving") : t("approve")}
          </Button>
        )}
      </div>
      {feature.spec_approved ? (
        <div className={styles.approved}>
          <Icon name="check" size={14} />
          {onMac ? (
            <span>{t("approvedOnMac")}</span>
          ) : (
            <span>
              {approvedText[0]}
              <code className={styles.path}>{specPath}</code>
              {approvedText[1]}
            </span>
          )}
        </div>
      ) : drafting ? null : feature.reviewing ? (
        <span className={styles.reviewing} role="status">
          <span className={styles.pulse} />
          {t("readingSpec")}
        </span>
      ) : openQuestions > 0 ? (
        <span className={styles.help}>{t("answerFirst")}</span>
      ) : null}
      {!feature.spec_approved && <Questions repo={repo} feature={feature} />}
      {feature.questions.length > 0 && openQuestions === 0 && !feature.spec_approved && !feature.reviewing && feature.last_run && <span className={styles.help}>{t("noMore")}</span>}
      {drafting && (
        <div className={styles.drafting} role="status">
          <span className={styles.draftingHead}>
            <span className={styles.pulse} />
            <strong>{t("drafting")}</strong>
          </span>
          <span className={styles.help}>{t("draftingBody")}</span>
          <Skeleton />
        </div>
      )}
      {showDraftCard && (
        <div className={styles.draftCard}>
          <span className={styles.tile}>
            <Icon name="agents" size={20} />
          </span>
          <h3 className={styles.draftTitle}>{t("draftTitle")}</h3>
          <p className={styles.draftRequest}>“{body.split("\n")[0]}”</p>
          <p className={styles.help}>{t("draftBody")}</p>
          <span className={styles.draftActions}>
            <Button kind="primary" icon={<Icon name="agents" size={14} />} disabled={draft.isPending || !!feature.last_run?.running} onClick={() => draft.mutate()}>
              {t("draft")}
            </Button>
            <Button onClick={() => setMode("edit")}>{t("writeMyself")}</Button>
          </span>
        </div>
      )}
      {editing && (
        <>
          <label htmlFor="spec-body" className="tl-sr-only">
            {t("spec")}
          </label>
          <textarea id="spec-body" className={styles.editor} value={body} onChange={(e) => onChange(e.target.value)} />
        </>
      )}
      {!editing && !drafting && !showDraftCard && <SpecDoc repo={repo} feature={feature} meta={t(feature.spec_approved ? "metaApproved" : "metaDraft", { id: feature.id, when: ago(feature.updated_ms) })} />}
      {(save.error || approve.error || review.error || draft.error) && <Notice>{(save.error ?? approve.error ?? review.error ?? draft.error)?.message ?? ""}</Notice>}
    </div>
  );
}
