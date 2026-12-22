import type { HookPlan } from "@threadline/api-client";
import { Badge } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./HookConsent.module.css";

const text: Dict<"title" | "add" | "newFile" | "hooks" | "hooksOne" | "changes" | "diffLabel" | "foot" | "codexTrust"> = {
  en: {
    title: "Add Threadline’s hooks to your agent settings?",
    add: "Add hooks",
    newFile: "New file",
    hooks: "Adds {n} hooks, on {events}. Nothing else in the file changes.",
    hooksOne: "Adds {n} hook, on {events}. Nothing else in the file changes.",
    changes: "Updates Threadline’s own hooks. Nothing else in the file changes.",
    diffLabel: "What changes in {path}",
    foot: "Nothing is written until you agree. Take the hooks out any time in Settings, under Agent hooks.",
    codexTrust: "Codex runs a hook only once it trusts it, so Threadline also asks Codex to trust these hooks, and no others.",
  },
  ko: {
    title: "에이전트 설정에 Threadline 훅을 넣을까요?",
    add: "훅 넣기",
    newFile: "새 파일",
    hooks: "{events}에 훅 {n}개를 넣어요. 파일의 다른 내용은 그대로예요.",
    hooksOne: "{events}에 훅 {n}개를 넣어요. 파일의 다른 내용은 그대로예요.",
    changes: "Threadline의 훅만 바꿔요. 파일의 다른 내용은 그대로예요.",
    diffLabel: "{path}에서 바뀌는 내용",
    foot: "동의하기 전에는 아무것도 쓰지 않아요. 훅은 설정의 에이전트 훅에서 언제든 뺄 수 있어요.",
    codexTrust: "Codex는 신뢰한 훅만 실행해요. 그래서 이 훅만 신뢰하도록 Codex에 함께 요청해요.",
  },
};

const SIGN = { add: "+", del: "−", same: " ", gap: "⋯" } as const;

type Other = { label: string; run: () => unknown };
type Ask = { plan: HookPlan; why: ReactNode; run: (consent: string) => unknown; other?: Other };

/** Shows exactly what would be written into the agents' own settings, and writes nothing unless the person agrees. */
export function HookConsentDialog({ plan, why, busy, other, onConfirm, onClose }: { plan: HookPlan; why: ReactNode; busy?: boolean; other?: { label: string; onClick: () => void }; onConfirm: () => void; onClose: () => void }) {
  const t = useT(text);
  return (
    <ConfirmDialog title={t("title")} action={t("add")} wide busy={busy} other={other} onConfirm={onConfirm} onClose={onClose}>
      <p className={styles.lead}>{why}</p>
      {plan.files.map((f) => {
        const events = [...new Set(f.hooks.map((h) => h.event))].join(", ");
        return (
          <section key={f.path} className={styles.file} aria-label={`${f.name} · ${f.path}`}>
            <div className={styles.fileHead}>
              <span className={styles.agent}>{f.name}</span>
              <span className={styles.path} title={f.path}>
                <bdi>{f.path}</bdi>
              </span>
              {f.creates && <Badge>{t("newFile")}</Badge>}
            </div>
            <p className={styles.what}>{f.hooks.length > 0 ? t.plural(f.hooks.length, "hooksOne", "hooks", { events }) : t("changes")}</p>
            {f.agent === "codex" && <p className={styles.what}>{t("codexTrust")}</p>}
            <pre className={styles.diff} aria-label={t("diffLabel", { path: f.path })} tabIndex={0}>
              {f.diff.map((l, i) => (
                <span key={i} className={`${styles.line} ${styles[l.kind] ?? ""}`}>
                  <span className={styles.sign} aria-hidden>
                    {SIGN[l.kind]}
                  </span>
                  {l.text}
                </span>
              ))}
            </pre>
          </section>
        );
      })}
      <p className={styles.foot}>{t("foot")}</p>
    </ConfirmDialog>
  );
}

/**
 * The one way the app puts hooks into an agent's settings: `ask` reads the plan, shows it when it adds anything the person
 * hasn't agreed to before, and calls `run` with the plan's token only after they agree.
 */
export function useHookConsent() {
  const [asking, setAsking] = useState<Ask | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<Error | null>(null);
  const settle = async (work: () => unknown) => {
    setBusy(true);
    try {
      await work();
      setAsking(null);
    } catch (e) {
      setAsking(null);
      setError(e instanceof Error ? e : new Error(String(e)));
    } finally {
      setBusy(false);
    }
  };
  const ask = async ({ plan, why, run, other }: { plan: () => Promise<HookPlan | null>; why: ReactNode; run: (consent?: string) => unknown; other?: Other }) => {
    setError(null);
    setBusy(true);
    try {
      const p = await plan();
      if (p?.needs_consent) setAsking({ plan: p, why, run, other });
      else await run(undefined);
    } catch (e) {
      setError(e instanceof Error ? e : new Error(String(e)));
    } finally {
      setBusy(false);
    }
  };
  const dialog = asking && (
    <HookConsentDialog
      plan={asking.plan}
      why={asking.why}
      busy={busy}
      other={asking.other && { label: asking.other.label, onClick: () => void settle(asking.other!.run) }}
      onConfirm={() => void settle(() => asking.run(asking.plan.token))}
      onClose={() => setAsking(null)}
    />
  );
  return { ask, dialog, busy, asking: asking !== null, error, reset: () => setError(null) };
}
