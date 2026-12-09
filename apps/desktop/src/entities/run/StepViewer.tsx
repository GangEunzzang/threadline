import { useMutation } from "@tanstack/react-query";
import { call, type FeatureId, type MapRun } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { duration } from "../../shared/time";
import { Shot } from "./Runs";
import { shotIndexes, stepBeside } from "./runModel";
import styles from "./StepViewer.module.css";

const text: Dict<"title" | "prev" | "next" | "close" | "of" | "sendBack" | "sending" | "noShot" | "tree" | "pass" | "fail" | "skip"> = {
  en: {
    title: "Step {n}",
    prev: "Previous step",
    next: "Next step",
    close: "Close",
    of: "{n} of {total}",
    sendBack: "Send back to the agent",
    sending: "Sending…",
    noShot: "No screenshot",
    tree: "Screen tree",
    pass: "Passed",
    fail: "Failed",
    skip: "Skipped",
  },
  ko: {
    title: "{n}단계",
    prev: "이전 단계",
    next: "다음 단계",
    close: "닫기",
    of: "{total}장 중 {n}",
    sendBack: "에이전트에게 보내기",
    sending: "보내는 중…",
    noShot: "스크린샷 없음",
    tree: "화면 구조",
    pass: "통과",
    fail: "실패",
    skip: "건너뜀",
  },
};

/** A step's screenshot at full size. ← and → move between the run's screenshots; Esc closes. */
export function StepViewer({ repo, run, start, onClose, onSent }: { repo: string; run: MapRun; start: number; onClose: () => void; onSent: (id: FeatureId) => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const [at, setAt] = useState(start);
  const list = shotIndexes(run);
  const step = run.steps[at];
  const send = useMutation({ mutationFn: () => call("map.send_back", { repo, screen: run.screen, run: run.id, step: at }), onSuccess: (f) => onSent(f.id) });
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  if (!step) return null;
  const move = (by: 1 | -1) => {
    send.reset();
    setAt(stepBeside(list, at, by));
  };
  const position = list.indexOf(at);
  return (
    <dialog
      ref={ref}
      className={styles.dialog}
      onClose={onClose}
      aria-label={step.name || t("title", { n: at + 1 })}
      onKeyDown={(e) => {
        if (e.key === "ArrowLeft") move(-1);
        if (e.key === "ArrowRight") move(1);
      }}
    >
      <div className={styles.body}>
        <Button kind="ghost" aria-label={t("prev")} disabled={list.length < 2} onClick={() => move(-1)}>
          <Icon name="back" />
        </Button>
        <div className={styles.frame}>
          {step.screenshot ? <Shot repo={repo} run={run.id} name={step.screenshot} className={styles.shot} alt={step.name} /> : <span className={styles.noShot}>{t("noShot")}</span>}
        </div>
        <Button kind="ghost" aria-label={t("next")} disabled={list.length < 2} onClick={() => move(1)}>
          <Icon name="chev" />
        </Button>
        <div className={styles.text}>
          <span className={styles.top}>
            <span className={`${styles.status} ${styles[step.status]}`}>{t(step.status)}</span>
            {position >= 0 && <span className={styles.meta}>{t("of", { n: position + 1, total: list.length })}</span>}
          </span>
          <span className={styles.name}>{step.name || t("title", { n: at + 1 })}</span>
          {step.journey && <span className={styles.meta}>{step.journey}</span>}
          {step.detail && (
            <p className={styles.detail} data-selectable>
              {step.detail}
            </p>
          )}
          {step.ms !== null && <span className={styles.meta}>{duration(step.ms)}</span>}
          {step.tree && <TreeText key={step.tree} repo={repo} run={run.id} name={step.tree} />}
          {send.error && <Notice onDismiss={() => send.reset()}>{send.error.message}</Notice>}
          <span className={styles.actions}>
            {step.status === "fail" && (
              <Button kind="primary" disabled={send.isPending} onClick={() => send.mutate()}>
                {send.isPending ? t("sending") : t("sendBack")}
              </Button>
            )}
            <Button kind="ghost" onClick={() => ref.current?.close()}>
              {t("close")}
            </Button>
          </span>
        </div>
      </div>
    </dialog>
  );
}

function TreeText({ repo, run, name }: { repo: string; run: string; name: string }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const [body, setBody] = useState<string | null>(null);
  useEffect(() => {
    if (!open || body !== null) return;
    void call("map.run_file", { repo, run, name }).then(setBody, () => setBody("—"));
  }, [open, body, repo, run, name]);
  return (
    <details className={styles.tree} onToggle={(e) => setOpen((e.target as HTMLDetailsElement).open)}>
      <summary>{t("tree")}</summary>
      <pre data-selectable>{body ?? "…"}</pre>
    </details>
  );
}
