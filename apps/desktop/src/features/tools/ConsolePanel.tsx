import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import type { ConsoleEntry } from "./browser";
import styles from "./Browser.module.css";

const text: Dict<"title" | "all" | "errorsOnly" | "empty" | "noErrors" | "clear" | "send" | "sending" | "filter"> = {
  en: {
    title: "Console",
    all: "All",
    errorsOnly: "Errors",
    empty: "Nothing logged yet. Logs, errors and failed requests from the preview show here.",
    noErrors: "No errors.",
    clear: "Clear",
    send: "Send errors to agent",
    sending: "Sending…",
    filter: "Show",
  },
  ko: {
    title: "콘솔",
    all: "전체",
    errorsOnly: "오류",
    empty: "아직 기록 없음. 미리보기의 로그, 오류, 실패한 요청이 여기 표시됨",
    noErrors: "오류 없음",
    clear: "지우기",
    send: "에이전트에게 오류 보내기",
    sending: "보내는 중…",
    filter: "보기",
  },
};

export function ConsolePanel({
  entries,
  onClear,
  onSend,
  sending,
  error,
  onDismissError,
}: {
  entries: ConsoleEntry[];
  onClear: () => void;
  onSend: () => void;
  sending: boolean;
  error: string | null;
  onDismissError: () => void;
}) {
  const t = useT(text);
  const [errorsOnly, setErrorsOnly] = useState(false);
  const list = useRef<HTMLOListElement>(null);
  const shown = errorsOnly ? entries.filter((e) => e.level === "error") : entries;
  const errors = entries.filter((e) => e.level === "error").length;

  useEffect(() => {
    const el = list.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [shown.length]);

  return (
    <section className={styles.console} aria-label={t("title")}>
      <div className={styles.consoleHead}>
        <strong className={styles.cardTitle}>{t("title")}</strong>
        <span className={styles.segment} role="radiogroup" aria-label={t("filter")}>
          {[false, true].map((only) => (
            <button key={String(only)} type="button" role="radio" aria-checked={errorsOnly === only} className={errorsOnly === only ? styles.segOn : styles.seg} onClick={() => setErrorsOnly(only)}>
              {only ? `${t("errorsOnly")} ${errors}` : t("all")}
            </button>
          ))}
        </span>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={onClear} disabled={entries.length === 0}>
          {t("clear")}
        </Button>
        <Button kind="secondary" icon={<Icon name="send" size={12} />} onClick={onSend} disabled={errors === 0 || sending}>
          {sending ? t("sending") : t("send")}
        </Button>
      </div>
      {error && <Notice onDismiss={onDismissError}>{error}</Notice>}
      {shown.length === 0 ? (
        <p className={styles.consoleEmpty}>{errorsOnly ? t("noErrors") : t("empty")}</p>
      ) : (
        <ol className={styles.lines} ref={list} data-selectable>
          {shown.map((e) => (
            <li key={e.n} className={`${styles.line} ${styles[e.level]}`}>
              <span className={styles.lineText}>{e.text}</span>
              {e.source && <span className={styles.lineSource}>{e.source}</span>}
            </li>
          ))}
        </ol>
      )}
    </section>
  );
}
