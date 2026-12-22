import { useQuery } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useId, useRef } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { notionKeys, useNotionActions } from "./api";
import { body, sideBySide, type DiffLine } from "./diff";
import styles from "./Notion.module.css";

const text: Dict<"title" | "help" | "mine" | "theirs" | "open" | "keep" | "take" | "close" | "loading" | "keepHelp"> = {
  en: {
    title: "“{title}” changed in Notion",
    help: "Someone edited the page in Notion while the copy here differs. Pick which one stays.",
    mine: "Here",
    theirs: "In Notion",
    open: "Open in Notion",
    keep: "Keep mine",
    take: "Take their version",
    close: "Close",
    loading: "Reading both versions…",
    keepHelp: "Keep mine leaves Notion as it is until you publish; the next publish replaces their edit.",
  },
  ko: {
    title: "“{title}”이(가) Notion에서 바뀌었어요",
    help: "여기 사본이 다른 동안 누군가 Notion에서 문서를 수정했어요. 어느 쪽을 남길지 골라 주세요.",
    mine: "여기",
    theirs: "Notion",
    open: "Notion에서 열기",
    keep: "내 것 유지",
    take: "Notion 버전 가져오기",
    close: "닫기",
    loading: "두 버전을 읽는 중…",
    keepHelp: "내 것 유지는 게시하기 전까지 Notion을 그대로 둬요. 다음 게시 때 그쪽 수정을 덮어써요.",
  },
};

export function Side({ label, lines }: { label: string; lines: DiffLine[] }) {
  return (
    <div className={styles.diffSide}>
      <span className={styles.diffLabel}>{label}</span>
      <pre className={styles.diffText} aria-label={label}>
        {lines.map((l, i) => (
          <span key={i} className={`${styles.diffLine} ${l.kind === "gone" ? styles.diffGone : l.kind === "new" ? styles.diffNew : ""}`} data-kind={l.kind}>
            {l.text || " "}
          </span>
        ))}
      </pre>
    </div>
  );
}

/** Both versions of a doc whose page changed in Notion, and the three ways out. */
export function NotionDiffDialog({ repo, path, onClose }: { repo: string; path: string; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const diff = useQuery({ queryKey: notionKeys.diff(repo, path), queryFn: () => call("notion.diff", { repo, path }), retry: false, gcTime: 0 });
  const { resolve } = useNotionActions(repo);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const sides = diff.data ? sideBySide(body(diff.data.mine), body(diff.data.theirs)) : null;
  const settle = (how: "mine" | "theirs") => resolve.mutate({ path, how }, { onSuccess: () => ref.current?.close() });
  return (
    <dialog ref={ref} className={`${styles.dialog} ${styles.dialogWide}`} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {t("title", { title: diff.data?.title ?? path })}
        </h2>
        <p className={styles.help}>{t("help")}</p>
      </div>
      <div className={styles.dialogBody}>
        {diff.isPending && <p className={styles.empty}>{t("loading")}</p>}
        {diff.error && <Notice>{diff.error.message}</Notice>}
        {resolve.error && <Notice onDismiss={() => resolve.reset()}>{resolve.error.message}</Notice>}
        {sides && (
          <div className={styles.diff}>
            <Side label={t("mine")} lines={sides.mine} />
            <Side label={t("theirs")} lines={sides.theirs} />
          </div>
        )}
        <p className={styles.help}>{t("keepHelp")}</p>
      </div>
      <div className={styles.dialogFoot}>
        {diff.data?.url && (
          <Button kind="ghost" onClick={() => void openUrl(diff.data.url).catch(() => undefined)}>
            {t("open")}
          </Button>
        )}
        <span className={styles.grow} />
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("close")}
        </Button>
        <Button disabled={!diff.data || resolve.isPending} onClick={() => settle("mine")}>
          {t("keep")}
        </Button>
        <Button kind="primary" disabled={!diff.data || resolve.isPending} onClick={() => settle("theirs")}>
          {t("take")}
        </Button>
      </div>
    </dialog>
  );
}
