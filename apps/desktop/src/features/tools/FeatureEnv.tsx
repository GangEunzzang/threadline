import type { FeatureId } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { useFeatureEnv, useFeatureFiles } from "./api";
import styles from "./Browser.module.css";

const text: Dict<"env" | "envCount" | "title" | "files" | "noFiles" | "own" | "useDefault" | "vars" | "none" | "hidden" | "setup" | "restart" | "loading"> = {
  en: {
    env: "Env",
    envCount: "Env · {n}",
    title: "Environment for this feature",
    files: ".env files to load",
    noFiles: "No .env files in this feature’s folder.",
    own: "This feature picks its own files.",
    useDefault: "Use the repository’s files",
    vars: "Variables",
    none: "No variables set.",
    hidden: "hidden",
    setup: "Set variables and secrets",
    restart: "Restart the preview to use changes.",
    loading: "Loading…",
  },
  ko: {
    env: "환경",
    envCount: "환경 · {n}",
    title: "이 기능의 환경 변수",
    files: "불러올 .env 파일",
    noFiles: "이 기능 폴더에 .env 파일 없음",
    own: "이 기능만의 파일 선택",
    useDefault: "저장소 기본 파일 쓰기",
    vars: "변수",
    none: "설정한 변수 없음",
    hidden: "숨김",
    setup: "변수와 비밀 값 설정",
    restart: "바꾼 내용은 미리보기를 다시 시작하면 적용",
    loading: "불러오는 중…",
  },
};

export function FeatureEnv({ repo, id, onSetup }: { repo: string; id: FeatureId; onSetup: () => void }) {
  const t = useT(text);
  const [open, setOpen] = useState(false);
  const env = useFeatureEnv(repo, id, true);
  const files = useFeatureFiles(repo, id);
  const wrap = useRef<HTMLDivElement>(null);
  const v = env.data;

  useEffect(() => {
    if (!open) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setOpen(false);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setOpen(false);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [open]);

  const toggle = (name: string, on: boolean) => {
    if (!v) return;
    files.mutate(v.files.filter((f) => (f.name === name ? on : f.on)).map((f) => f.name));
  };
  const count = v?.rows.filter((r) => !r.replaced).length ?? 0;

  return (
    <div className={styles.wrap} ref={wrap}>
      <Button kind="ghost" aria-haspopup="dialog" aria-expanded={open} onClick={() => setOpen(!open)}>
        {count ? t("envCount", { n: count }) : t("env")}
      </Button>
      {open && (
        <div className={`${styles.card} ${styles.envCard}`} role="dialog" aria-label={t("title")}>
          <strong className={styles.cardTitle}>{t("title")}</strong>
          {env.error && <Notice>{env.error.message}</Notice>}
          {!v && !env.error && <span className={styles.itemMeta}>{t("loading")}</span>}
          {v && (
            <>
              <span className={styles.cardLabel}>{t("files")}</span>
              {v.files.length === 0 && <span className={styles.itemMeta}>{t("noFiles")}</span>}
              {v.files.map((f) => (
                <label key={f.name} className={styles.checkRow}>
                  <input type="checkbox" checked={f.on} onChange={(e) => toggle(f.name, e.target.checked)} />
                  <code>{f.name}</code>
                </label>
              ))}
              {v.own_files && (
                <span className={styles.ownRow}>
                  <span className={styles.itemMeta}>{t("own")}</span>
                  <Button kind="ghost" onClick={() => files.mutate(null)}>
                    {t("useDefault")}
                  </Button>
                </span>
              )}
              <span className={styles.cardLabel}>{t("vars")}</span>
              {v.rows.length === 0 && <span className={styles.itemMeta}>{t("none")}</span>}
              <ul className={styles.vars}>
                {v.rows
                  .filter((r) => !r.replaced)
                  .map((r) => (
                    <li key={r.name} className={styles.varRow}>
                      <code className={styles.varName}>{r.name}</code>
                      <code className={styles.varValue}>{r.secret ? `•••• ${t("hidden")}` : r.shown}</code>
                    </li>
                  ))}
              </ul>
              {files.error && <Notice onDismiss={() => files.reset()}>{files.error.message}</Notice>}
              <span className={styles.itemMeta}>{t("restart")}</span>
              <span className={styles.cardActions}>
                <Button kind="ghost" icon={<Icon name="lock" size={12} />} onClick={() => (setOpen(false), onSetup())}>
                  {t("setup")}
                </Button>
              </span>
            </>
          )}
        </div>
      )}
    </div>
  );
}
