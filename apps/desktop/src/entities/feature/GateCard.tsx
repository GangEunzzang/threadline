import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type GateView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./GateCard.module.css";

const text: Dict<"kicker" | "note" | "addNote" | "noteLabel" | "decide" | "own" | "ownLabel" | "who" | "hint"> = {
  en: {
    kicker: "Needs your decision",
    note: "Note for the agent (optional)",
    addNote: "Add a note",
    noteLabel: "Note with the decision",
    decide: "Send decision",
    own: "Write what to do",
    ownLabel: "Your decision",
    who: "{id} · {title}",
    hint: "1–{n} picks · N adds a note",
  },
  ko: {
    kicker: "결정이 필요해요",
    note: "에이전트에게 남길 메모 (선택)",
    addNote: "메모 달기",
    noteLabel: "결정과 함께 보낼 메모",
    decide: "결정 보내기",
    own: "할 일을 적어 주세요",
    ownLabel: "내 결정",
    who: "{id} · {title}",
    hint: "1–{n} 선택 · N 메모",
  },
};

/** A decision an agent stopped for: pick an option (or write one), and the waiting agent gets it. */
export function GateCard({ repo, id, title, gate, compact = false, flat = false }: { repo: string; id: FeatureId; title?: string; gate: GateView; compact?: boolean; flat?: boolean }) {
  const t = useT(text);
  const client = useQueryClient();
  const [note, setNote] = useState("");
  const [noting, setNoting] = useState(false);
  const [own, setOwn] = useState("");
  const noteRef = useRef<HTMLInputElement>(null);
  const resolve = useMutation({
    mutationFn: (choice: string) => call("gate.resolve", { repo, id, choice, note: note.trim() || undefined }),
    onSuccess: () => client.invalidateQueries(),
  });
  const pick = (choice: string) => {
    if (!resolve.isPending && choice.trim()) resolve.mutate(choice);
  };
  const openNote = () => {
    setNoting(true);
    requestAnimationFrame(() => noteRef.current?.focus());
  };
  return (
    <section
      className={[styles.card, compact && styles.compact, flat && styles.flat].filter(Boolean).join(" ")}
      aria-label={`${t("kicker")}: ${gate.question}`}
      data-gate={id}
      onKeyDown={(e) => {
        if (e.target instanceof HTMLInputElement || e.target instanceof HTMLTextAreaElement || e.metaKey || e.ctrlKey || e.altKey) return;
        const n = /^Digit([1-6])$/.exec(e.code)?.[1];
        const option = n ? gate.options[Number(n) - 1] : undefined;
        if (option) {
          e.preventDefault();
          pick(option);
        } else if (e.code === "KeyN") {
          e.preventDefault();
          openNote();
        }
      }}
    >
      <div className={styles.head}>
        <span className={styles.icon} aria-hidden><Icon name="alert" size={14} /></span>
        <span className={styles.kicker}>{t("kicker")}</span>
        {title && <span className={styles.who} title={title}>{t("who", { id, title })}</span>}
      </div>
      <p className={styles.question}>{gate.question}</p>
      {gate.options.length > 0 ? (
        <div className={styles.options}>
          {gate.options.map((o, i) => (
            <Button key={o} disabled={resolve.isPending} onClick={() => pick(o)} aria-keyshortcuts={String(i + 1)}>
              <span className={styles.num} aria-hidden>{i + 1}</span>
              {o}
            </Button>
          ))}
          {!noting && (
            <Button kind="ghost" icon={<Icon name="comment" size={12} />} onClick={openNote} aria-keyshortcuts="N">{t("addNote")}</Button>
          )}
          <span className={styles.hint} aria-hidden>{t("hint", { n: gate.options.length })}</span>
        </div>
      ) : (
        <div className={styles.options}>
          <input
            className={styles.field}
            value={own}
            placeholder={t("own")}
            aria-label={t("ownLabel")}
            onChange={(e) => setOwn(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.shiftKey && !e.nativeEvent.isComposing) {
                e.preventDefault();
                pick(own);
              }
            }}
          />
          <Button kind="primary" disabled={!own.trim() || resolve.isPending} onClick={() => pick(own)}>{t("decide")}</Button>
        </div>
      )}
      {noting && gate.options.length > 0 && (
        <input ref={noteRef} className={styles.field} value={note} placeholder={t("note")} aria-label={t("noteLabel")} onChange={(e) => setNote(e.target.value)} />
      )}
      {resolve.error && <Notice onDismiss={() => resolve.reset()}>{resolve.error.message}</Notice>}
    </section>
  );
}
