import { Kbd } from "@threadline/ui";
import { useEffect, useRef } from "react";
import { useT, type Dict } from "../shared/i18n";
import styles from "./ShortcutsDialog.module.css";

type Key = "jump" | "newFeature" | "all" | "back" | "open" | "send" | "newLine" | "recall" | "mention" | "prompt" | "find" | "spec" | "file" | "save" | "list";

const text: Dict<Key | "title" | "done"> = {
  en: {
    jump: "Jump to anything",
    newFeature: "New feature",
    all: "All features",
    back: "Go back",
    open: "Open a repository",
    send: "Send a message",
    newLine: "New line in a message",
    recall: "Bring back an earlier message",
    mention: "Mention a file",
    prompt: "Insert a saved prompt",
    find: "Find in the chat",
    spec: "Start a spec",
    file: "Open a file in the feature",
    save: "Save the file",
    list: "Show this list",
    title: "Keyboard shortcuts",
    done: "Done",
  },
  ko: {
    jump: "어디로든 바로 가기",
    newFeature: "새 기능",
    all: "모든 기능",
    back: "뒤로 가기",
    open: "저장소 열기",
    send: "메시지 보내기",
    newLine: "메시지 줄 바꾸기",
    recall: "이전 메시지 다시 쓰기",
    mention: "파일 언급",
    prompt: "저장한 프롬프트 넣기",
    find: "대화에서 찾기",
    spec: "스펙 시작",
    file: "기능 파일 열기",
    save: "파일 저장",
    list: "이 목록 보기",
    title: "키보드 단축키",
    done: "완료",
  },
};

const SHORTCUTS: [Key, string[]][] = [
  ["jump", ["⌘", "K"]],
  ["newFeature", ["⌘", "N"]],
  ["all", ["⌘", "1"]],
  ["back", ["⌘", "["]],
  ["open", ["⌘", "O"]],
  ["send", ["Enter"]],
  ["newLine", ["Shift", "Enter"]],
  ["recall", ["↑"]],
  ["mention", ["@"]],
  ["prompt", ["/"]],
  ["find", ["⌘", "F"]],
  ["spec", ["⌘", "Enter"]],
  ["file", ["⌘", "P"]],
  ["save", ["⌘", "S"]],
  ["list", ["⌘", "/"]],
];

export function ShortcutsDialog({ onClose }: { onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby="shortcuts-title">
      <h2 id="shortcuts-title" className={styles.title}>
        {t("title")}
      </h2>
      <dl className={styles.list}>
        {SHORTCUTS.map(([label, keys]) => (
          <div key={label} className={styles.row}>
            <dt>{t(label)}</dt>
            <dd>
              {keys.map((k) => (
                <Kbd key={k}>{k}</Kbd>
              ))}
            </dd>
          </div>
        ))}
      </dl>
      <form method="dialog" className={styles.foot}>
        <button className={styles.done}>{t("done")}</button>
      </form>
    </dialog>
  );
}
