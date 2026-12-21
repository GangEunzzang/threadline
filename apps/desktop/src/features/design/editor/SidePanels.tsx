import type { DesignEdit, EditView } from "@threadline/api-client";
import { Button, Icon, Kbd } from "@threadline/ui";
import { useStore } from "zustand";
import { useT, type Dict } from "../../../shared/i18n";
import { keyCaps } from "../../../shared/keymap";
import type { Editor } from "./editor";
import { shown } from "./model/describe";
import { tokenLabel } from "./model/tokens";
import styles from "./Panels.module.css";

const text: Dict<
  | "history" | "undo" | "redo" | "now" | "stepsUndone" | "noEdits" | "noEditsHint" | "toSend" | "toSendOne" | "notInCode" | "notInCodeHint" | "notInCodeOne" | "sendHint" | "sendHintBuild"
  | "send" | "sendOne" | "sending" | "sent" | "sentList" | "element" | "before" | "after" | "token" | "earlier" | "queued" | "wait"
> = {
  en: {
    history: "History",
    undo: "Undo",
    redo: "Redo",
    now: "Now",
    stepsUndone: "Undone steps stay here until you make a new change.",
    noEdits: "No edits yet",
    noEditsHint: "Every change you make here is listed in plain words, ready to send to the agent.",
    toSend: "{n} edits to send",
    toSendOne: "{n} edit to send",
    notInCode: "{n} edits not in code yet",
    notInCodeOne: "{n} edit not in code yet",
    notInCodeHint: "This design was built before you made them. Send them and the agent changes the code to match.",
    sendHint: "The agent gets each change with its element, the before and after, and the token to use, and keeps them in the next version.",
    sendHintBuild: "The agent gets each change with its element, the before and after, and the token to use, and applies exactly these to the code.",
    send: "Send {n} edits to the agent",
    sendOne: "Send {n} edit to the agent",
    sending: "Sending…",
    sent: "Sent to the agent. The note is in the chat.",
    sentList: "Sent to the agent · {n}",
    element: "Element",
    before: "Before",
    after: "After",
    token: "Token",
    earlier: "From an earlier version",
    queued: "The agent is working. Your edits go to it as its next turn.",
    wait: "Saving the latest change first…",
  },
  ko: {
    history: "기록",
    undo: "실행 취소",
    redo: "다시 실행",
    now: "현재",
    stepsUndone: "취소한 단계는 새로 고치기 전까지 여기에 남아요.",
    noEdits: "아직 수정 없음",
    noEditsHint: "여기서 고친 내용이 쉬운 말로 쌓이고, 에이전트에게 그대로 보낼 수 있어요.",
    toSend: "보낼 수정 {n}개",
    toSendOne: "보낼 수정 {n}개",
    notInCode: "코드에 아직 없는 수정 {n}개",
    notInCodeOne: "코드에 아직 없는 수정 {n}개",
    notInCodeHint: "이 디자인을 빌드한 뒤에 고친 내용이에요. 보내면 에이전트가 코드를 맞춰요.",
    sendHint: "에이전트가 요소, 전후 값, 쓸 토큰과 함께 받아 다음 버전에 그대로 유지해요.",
    sendHintBuild: "에이전트가 요소, 전후 값, 쓸 토큰과 함께 받아 코드에 그대로 적용해요.",
    send: "수정 {n}개 에이전트에 보내기",
    sendOne: "수정 {n}개 에이전트에 보내기",
    sending: "보내는 중…",
    sent: "에이전트에게 보냈어요. 채팅에 메모가 있어요.",
    sentList: "에이전트에 보냄 · {n}",
    element: "요소",
    before: "전",
    after: "후",
    token: "토큰",
    earlier: "이전 버전의 수정",
    queued: "에이전트가 작업 중이에요. 수정은 다음 차례에 전달돼요.",
    wait: "마지막 변경을 먼저 저장하는 중…",
  },
};

export function HistoryPanel({ editor }: { editor: Editor }) {
  const t = useT(text);
  const history = useStore(editor.store, (s) => s.history);
  return (
    <div className={styles.history}>
      <div className={styles.historyBar}>
        <Button kind="ghost" icon={<Icon name="undo" size={14} />} disabled={history.index === 0} onClick={editor.undo}>
          {t("undo")}
          <span className={styles.keys}>{keyCaps("Mod+Z").map((k, i) => <Kbd key={i}>{k}</Kbd>)}</span>
        </Button>
        <Button kind="ghost" icon={<Icon name="redo" size={14} />} disabled={history.index >= history.entries.length - 1} onClick={editor.redo}>
          {t("redo")}
          <span className={styles.keys}>{keyCaps("Mod+Shift+Z").map((k, i) => <Kbd key={i}>{k}</Kbd>)}</span>
        </Button>
      </div>
      <ol className={styles.steps} aria-label={t("history")}>
        {history.entries.map((entry, i) => (
          <li key={i}>
            <button className={`${styles.stepRow} ${i === history.index ? styles.stepNow : ""} ${i > history.index ? styles.stepUndone : ""}`} aria-current={i === history.index ? "step" : undefined} onClick={() => editor.jump(i)}>
              <span className={styles.stepDot} aria-hidden />
              <span className={styles.stepLabel} title={entry.label}>
                {entry.label}
              </span>
              {i === history.index && <span className={styles.stepTag}>{t("now")}</span>}
            </button>
          </li>
        ))}
      </ol>
      {history.index < history.entries.length - 1 && <p className={styles.quiet}>{t("stepsUndone")}</p>}
    </div>
  );
}

function EditRow({ edit, earlier }: { edit: DesignEdit; earlier?: string }) {
  const t = useT(text);
  const value = (s: string) => {
    const at = s.indexOf(": ");
    return at > 0 && !s.startsWith("<") ? `${s.slice(0, at + 2)}${shown(s.slice(at + 2))}` : s;
  };
  return (
    <li className={styles.edit}>
      <details>
        <summary className={styles.editSummary}>
          <span className={styles.editText}>{edit.summary}</span>
          {edit.token && <span className={styles.chip}>{tokenLabel(edit.token)}</span>}
        </summary>
        <dl className={styles.editDetail}>
          {earlier && (
            <>
              <dt />
              <dd className={styles.quietText}>{earlier}</dd>
            </>
          )}
          <dt>{t("element")}</dt>
          <dd>
            <code>{edit.selector}</code>
          </dd>
          <dt>{t("before")}</dt>
          <dd>
            <code>{edit.before ? value(edit.before) : "—"}</code>
          </dd>
          <dt>{t("after")}</dt>
          <dd>
            <code>{edit.after || "—"}</code>
          </dd>
          {edit.token && (
            <>
              <dt>{t("token")}</dt>
              <dd>
                <code>{edit.token}</code>
              </dd>
            </>
          )}
        </dl>
      </details>
    </li>
  );
}

export type SendState = { pending: boolean; done: boolean; error: string | null; running: boolean; saving: boolean };

/** The running list of hand edits in plain words, and the button that hands them to the agent. */
export function EditsPanel({ current, earlier, sent, built, state, onSend }: { current: DesignEdit[]; earlier: EditView[]; sent: EditView[]; built: boolean; state: SendState; onSend: () => void }) {
  const t = useT(text);
  const n = current.length + earlier.length;
  return (
    <div className={styles.edits}>
      {n === 0 && !state.done && (
        <div className={styles.nothing}>
          <strong>{t("noEdits")}</strong>
          <span>{t("noEditsHint")}</span>
        </div>
      )}
      {n > 0 && (
        <>
          <div className={styles.editsHead}>
            <span className={styles.editsCount}>
              {built && <span className={styles.youDot} aria-hidden />}
              {built ? t.plural(n, "notInCodeOne", "notInCode", { n }) : t.plural(n, "toSendOne", "toSend", { n })}
            </span>
            {built && <span className={styles.quietText}>{t("notInCodeHint")}</span>}
          </div>
          <ol className={styles.editList}>
            {earlier.map((e, i) => (
              <EditRow key={`e${i}`} edit={e} earlier={t("earlier")} />
            ))}
            {current.map((e, i) => (
              <EditRow key={`c${i}`} edit={e} />
            ))}
          </ol>
          <div className={styles.sendBox}>
            <Button icon={<Icon name="send" size={13} />} disabled={state.pending} onClick={onSend}>
              {state.pending ? t("sending") : t.plural(n, "sendOne", "send", { n })}
            </Button>
            <span className={styles.quietText}>{state.saving ? t("wait") : state.running ? t("queued") : built ? t("sendHintBuild") : t("sendHint")}</span>
          </div>
        </>
      )}
      {state.done && n === 0 && (
        <p className={styles.sentNote} role="status">
          <Icon name="check" size={13} />
          {t("sent")}
        </p>
      )}
      {sent.length > 0 && (
        <details className={styles.sentList}>
          <summary>{t("sentList", { n: sent.length })}</summary>
          <ol className={styles.editList}>
            {sent.map((e, i) => (
              <EditRow key={i} edit={e} />
            ))}
          </ol>
        </details>
      )}
    </div>
  );
}
