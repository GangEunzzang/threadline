import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { duration } from "../../shared/time";
import { useComputerAnswer } from "./api";
import type { ComputerAskItem, ComputerStepView } from "./timeline";
import styles from "./Computer.module.css";

const text: Dict<
  | "used" | "kind" | "actionsOne" | "actions" | "replay" | "step" | "noShot" | "close" | "prev" | "next" | "failed"
  | "askTitle" | "askBody" | "once" | "always" | "deny" | "allowedOnce" | "allowedAlways" | "denied" | "loading"
> = {
  en: {
    used: "Used {app}",
    kind: "computer use",
    actionsOne: "{n} action",
    actions: "{n} actions",
    replay: "Watch replay",
    step: "{n} · {name}",
    noShot: "No screenshot",
    close: "Close",
    prev: "Previous step",
    next: "Next step",
    failed: "Failed",
    askTitle: "Use {app}?",
    askBody: "The agent wants to click and type in {app} on this Mac. Each action is shown here with a screenshot.",
    once: "Allow for this feature",
    always: "Always in this repository",
    deny: "Don’t allow",
    allowedOnce: "Allowed for this feature",
    allowedAlways: "Always allowed",
    denied: "Not allowed",
    loading: "Loading…",
  },
  ko: {
    used: "{app} 사용",
    kind: "컴퓨터 사용",
    actionsOne: "동작 {n}개",
    actions: "동작 {n}개",
    replay: "다시 보기",
    step: "{n} · {name}",
    noShot: "스크린샷 없음",
    close: "닫기",
    prev: "이전 단계",
    next: "다음 단계",
    failed: "실패",
    askTitle: "{app} 사용 허용",
    askBody: "에이전트가 이 Mac의 {app}에서 클릭·입력하려고 해요. 동작마다 스크린샷과 함께 여기 표시돼요.",
    once: "이 기능에서 허용",
    always: "이 저장소에서 항상 허용",
    deny: "허용 안 함",
    allowedOnce: "이 기능에서 허용함",
    allowedAlways: "항상 허용함",
    denied: "허용 안 함",
    loading: "불러오는 중…",
  },
};

function Shot({ repo, run, name, alt, large }: { repo: string; run: string; name: string | null; alt: string; large?: boolean }) {
  const t = useT(text);
  const image = useQuery({
    queryKey: ["computer-shot", repo, run, name],
    queryFn: () => call("map.run_file", { repo, run, name: name ?? "" }),
    enabled: !!name,
    staleTime: Infinity,
  });
  const cls = large ? styles.shotLarge : styles.shot;
  if (!name) return <span className={`${cls} ${styles.shotEmpty}`}>{t("noShot")}</span>;
  if (image.isError) return <span className={`${cls} ${styles.shotEmpty}`}>{t("noShot")}</span>;
  if (!image.data) return <span className={`${cls} ${styles.shotEmpty}`}>{t("loading")}</span>;
  return <img className={cls} src={image.data} alt={alt} />;
}

function Replay({ repo, run, steps, start, onClose }: { repo: string; run: string; steps: ComputerStepView[]; start: number; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const [at, setAt] = useState(start);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const step = steps[at];
  const go = (d: number) => setAt((n) => Math.min(steps.length - 1, Math.max(0, n + d)));
  if (!step) return null;
  return (
    <dialog
      ref={ref}
      className={styles.replay}
      onClose={onClose}
      aria-label={t("replay")}
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") go(-1);
        if (e.key === "ArrowRight") go(1);
      }}
    >
      <div className={styles.replayHead}>
        <span className={styles.replayTitle}>{t("step", { n: at + 1, name: step.name })}</span>
        <span className={styles.replayNav}>
          <Button kind="ghost" aria-label={t("prev")} icon={<Icon name="back" size={14} />} disabled={at === 0} onClick={() => go(-1)} />
          <span className={styles.count}>
            {at + 1} / {steps.length}
          </span>
          <Button kind="ghost" aria-label={t("next")} icon={<Icon name="chev" size={14} />} disabled={at === steps.length - 1} onClick={() => go(1)} />
          <Button onClick={() => ref.current?.close()} autoFocus>
            {t("close")}
          </Button>
        </span>
      </div>
      <Shot repo={repo} run={run} name={step.shot} alt={step.name} large />
      {(step.detail || !step.ok) && <p className={step.ok ? styles.detail : styles.detailBad}>{step.detail || t("failed")}</p>}
    </dialog>
  );
}

/** One app the agent drove during a run: a strip of its steps with screenshots, and a full-size replay. */
export function ComputerCard({ repo, run, app, steps }: { repo: string; run: string; app: string; steps: ComputerStepView[] }) {
  const t = useT(text);
  const [open, setOpen] = useState<number | null>(null);
  const total = steps.reduce((sum, s) => sum + s.ms, 0);
  const shown = steps.filter((s) => s.shot || !s.ok).slice(-3);
  return (
    <div className={styles.card}>
      <div className={styles.head}>
        <Icon name="pointer" size={13} color="var(--tl-accent)" />
        <span className={styles.app}>{t("used", { app })}</span>
        <span className={styles.meta}>
          {t("kind")} · {t.plural(steps.length, "actionsOne", "actions")} · {duration(total)}
        </span>
        <Button kind="ghost" icon={<Icon name="play" size={12} />} onClick={() => setOpen(0)}>
          {t("replay")}
        </Button>
      </div>
      {shown.length > 0 && (
        <ul className={styles.strip}>
          {shown.map((s) => {
            const n = steps.indexOf(s);
            return (
              <li key={n}>
                <button className={s.ok ? styles.thumb : styles.thumbBad} onClick={() => setOpen(n)} title={s.detail || s.name}>
                  <Shot repo={repo} run={run} name={s.shot} alt={s.name} />
                  <span className={styles.caption}>{t("step", { n: n + 1, name: s.name })}</span>
                </button>
              </li>
            );
          })}
        </ul>
      )}
      <p className={styles.summary}>{steps.map((s) => s.name).join(" · ")}</p>
      {open != null && <Replay repo={repo} run={run} steps={steps} start={open} onClose={() => setOpen(null)} />}
    </div>
  );
}

/** The agent asking to drive an app; the run waits on this answer. */
export function ComputerAskCard({ repo, feature, item }: { repo: string; feature: FeatureId; item: ComputerAskItem }) {
  const t = useT(text);
  const answer = useComputerAnswer(repo, feature);
  if (item.answer)
    return (
      <div className={styles.answered}>
        <Icon name={item.answer === "deny" ? "x" : "check"} size={12} />
        {t("askTitle", { app: item.app })} · {t(item.answer === "deny" ? "denied" : item.answer === "always" ? "allowedAlways" : "allowedOnce")}
      </div>
    );
  return (
    <div className={styles.ask} role="group" aria-label={t("askTitle", { app: item.app })}>
      <span className={styles.askTitle}>
        <Icon name="pointer" size={12} />
        {t("askTitle", { app: item.app })}
      </span>
      <span className={styles.askBody}>{t("askBody", { app: item.app })}</span>
      <span className={styles.askActions}>
        <Button kind="primary" disabled={answer.isPending} onClick={() => answer.mutate({ app: item.app, answer: "once" })}>
          {t("once")}
        </Button>
        <Button disabled={answer.isPending} onClick={() => answer.mutate({ app: item.app, answer: "always" })}>
          {t("always")}
        </Button>
        <Button kind="ghost" disabled={answer.isPending} onClick={() => answer.mutate({ app: item.app, answer: "deny" })}>
          {t("deny")}
        </Button>
      </span>
      {answer.error && <span className={styles.error}>{answer.error.message}</span>}
    </div>
  );
}
