import type { SharedFolder } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./SharedFolders.module.css";

const text: Dict<"label" | "add" | "clone" | "link" | "how" | "remove" | "cloneMeta" | "linkMeta"> = {
  en: {
    label: "Heavy folders to share with each feature folder",
    add: "Add",
    clone: "Clone",
    link: "Link",
    how: "How {path} reaches each feature folder",
    remove: "Stop sharing {path}",
    cloneMeta: "Each feature folder gets its own copy, taking no extra space until a file changes.",
    linkMeta: "Every feature folder uses this one folder. Changes in one show in all.",
  },
  ko: {
    label: "기능 폴더와 나눠 쓸 무거운 폴더",
    add: "추가",
    clone: "복제",
    link: "링크",
    how: "{path}을(를) 기능 폴더에 넣는 방식",
    remove: "{path} 나눠 쓰기 그만하기",
    cloneMeta: "기능 폴더마다 자기 사본을 가져요. 파일이 바뀌기 전까지는 공간을 더 쓰지 않아요.",
    linkMeta: "모든 기능 폴더가 이 폴더 하나를 같이 써요. 한 곳에서 바꾸면 모두 바뀌어요.",
  },
};

/** Adds `typed` (comma-separated) to the list, skipping paths already there. */
export function addShared(list: SharedFolder[], typed: string): SharedFolder[] {
  const next = [...list];
  for (const raw of typed.split(",")) {
    const path = raw.trim().replace(/\/+$/, "");
    if (path && !next.some((f) => f.path === path)) next.push({ path, link: false });
  }
  return next;
}

export function SharedFolders({ value, onChange }: { value: SharedFolder[]; onChange: (next: SharedFolder[]) => void }) {
  const t = useT(text);
  const [typed, setTyped] = useState("");
  const add = () => {
    onChange(addShared(value, typed));
    setTyped("");
  };
  return (
    <div className={styles.box}>
      {value.map((f) => (
        <div key={f.path} className={styles.row}>
          <code className={styles.path} title={f.path}>
            {f.path}
          </code>
          <span className={styles.meta}>{f.link ? t("linkMeta") : t("cloneMeta")}</span>
          <span className={styles.segment} role="radiogroup" aria-label={t("how", { path: f.path })}>
            {[false, true].map((link) => (
              <button
                key={String(link)}
                type="button"
                role="radio"
                aria-checked={f.link === link}
                className={f.link === link ? styles.segOn : styles.seg}
                onClick={() => onChange(value.map((x) => (x.path === f.path ? { ...x, link } : x)))}
              >
                {link ? t("link") : t("clone")}
              </button>
            ))}
          </span>
          <button type="button" className={styles.remove} aria-label={t("remove", { path: f.path })} onClick={() => onChange(value.filter((x) => x.path !== f.path))}>
            <Icon name="x" size={12} />
          </button>
        </div>
      ))}
      <span className={styles.addRow}>
        <input
          className={styles.input}
          value={typed}
          onChange={(e) => setTyped(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && !e.nativeEvent.isComposing) {
              e.preventDefault();
              add();
            }
          }}
          placeholder="node_modules, .venv"
          spellCheck={false}
          aria-label={t("label")}
        />
        <Button onClick={add} disabled={!typed.trim()}>
          {t("add")}
        </Button>
      </span>
    </div>
  );
}
