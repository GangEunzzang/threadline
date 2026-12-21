import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type Committed, type RecordMode, type RecordView } from "@threadline/api-client";
import { useState } from "react";
import { ConfirmDialog } from "../../shared/ConfirmDialog";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRecord } from "../../shared/recordPlace";
import styles from "./Setup.module.css";

const text: Dict<
  | "inRepo"
  | "onMac"
  | "where"
  | "repoBody"
  | "macBody"
  | "macKept"
  | "others"
  | "left"
  | "moveTitle"
  | "moveBody"
  | "moveBodyOne"
  | "keep"
  | "remove"
  | "more"
> = {
  en: {
    inRepo: "In the repository",
    onMac: "On this Mac",
    where: "Where the record is kept",
    repoBody: "The map, docs index, specs and these settings are saved in threadline/ in this repository and shared through git.",
    macBody: "The map, docs index, specs and these settings stay on this Mac. Nothing is written into this repository or committed to it.",
    macKept: "Kept in",
    others: "This repository belongs to {owner}, not to an account signed in on this Mac. Keep the record here so nothing of Threadline's ends up in it.",
    left: "{n} committed Threadline files were left in the repository as they were. Threadline no longer reads or changes them.",
    moveTitle: "Keep the record on this Mac?",
    moveBody: "{n} Threadline files are committed in this repository. They are copied to this Mac either way.",
    moveBodyOne: "{n} Threadline file is committed in this repository. It is copied to this Mac either way.",
    keep: "Leave them committed",
    remove: "Remove them in a commit",
    more: "and {n} more",
  },
  ko: {
    inRepo: "저장소에",
    onMac: "이 Mac에만",
    where: "기록 보관 위치",
    repoBody: "지도, 문서 인덱스, 스펙, 이 설정을 저장소의 threadline/에 저장하고 git으로 공유해요.",
    macBody: "지도, 문서 인덱스, 스펙, 이 설정을 이 Mac에만 저장해요. 저장소에는 아무것도 쓰거나 커밋하지 않아요.",
    macKept: "보관 위치",
    others: "이 저장소는 {owner} 소유이고, 이 Mac에 로그인한 계정의 것이 아니에요. 기록을 이 Mac에만 두면 저장소에 Threadline 파일이 남지 않아요.",
    left: "커밋된 Threadline 파일 {n}개는 저장소에 그대로 뒀어요. Threadline은 더 이상 읽거나 바꾸지 않아요.",
    moveTitle: "기록을 이 Mac에만 둘까요?",
    moveBody: "이 저장소에 Threadline 파일 {n}개가 커밋돼 있어요. 어느 쪽을 고르든 이 Mac으로 복사해요.",
    moveBodyOne: "이 저장소에 Threadline 파일 {n}개가 커밋돼 있어요. 어느 쪽을 고르든 이 Mac으로 복사해요.",
    keep: "커밋된 채로 두기",
    remove: "커밋으로 지우기",
    more: "외 {n}개",
  },
};

export function recordNeedsYou(record: RecordView | undefined): boolean {
  return Boolean(record?.suggested);
}

const SHOWN = 4;

/** Where the repository's `threadline/` record lives, with the switch between the repository and this Mac. */
export function RecordPlace({ repo, onMoved }: { repo: string; onMoved: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const record = useRecord(repo);
  const [asking, setAsking] = useState(false);
  const move = useMutation({
    mutationFn: (to: { mode: RecordMode; committed?: Committed }) => call("record.set", { repo, ...to }),
    onSettled: () => setAsking(false),
    onSuccess: (view) => {
      client.setQueryData(keys.record(repo), view);
      onMoved();
    },
  });
  const view = record.data;
  if (!view) return null;
  const pick = (mode: RecordMode) => {
    if (mode === view.mode || move.isPending) return;
    if (mode === "private" && view.committed.length > 0) setAsking(true);
    else move.mutate({ mode });
  };
  const options: { mode: RecordMode; label: string }[] = [
    { mode: "repo", label: t("inRepo") },
    { mode: "private", label: t("onMac") },
  ];
  return (
    <>
      <span>{view.mode === "private" ? t("macBody") : t("repoBody")}</span>
      <span className={styles.segment} role="radiogroup" aria-label={t("where")}>
        {options.map((o) => (
          <button key={o.mode} type="button" role="radio" aria-checked={view.mode === o.mode} className={view.mode === o.mode ? styles.segOn : styles.seg} disabled={move.isPending} onClick={() => pick(o.mode)}>
            {o.label}
          </button>
        ))}
      </span>
      {view.suggested && view.owner && <span className={styles.hint}>{t("others", { owner: view.owner })}</span>}
      {view.mode === "private" && (
        <span className={styles.hint}>
          {t("macKept")} <code>{view.private_dir}</code>
        </span>
      )}
      {view.mode === "private" && view.committed.length > 0 && <span className={styles.hint}>{t("left", { n: view.committed.length })}</span>}
      {move.error && <Notice onDismiss={() => move.reset()}>{move.error.message}</Notice>}
      {asking && (
        <ConfirmDialog
          title={t("moveTitle")}
          action={t("remove")}
          danger
          busy={move.isPending}
          other={{ label: t("keep"), onClick: () => move.mutate({ mode: "private", committed: "keep" }) }}
          onConfirm={() => move.mutate({ mode: "private", committed: "remove" })}
          onClose={() => setAsking(false)}
        >
          <p className={styles.dialogLine}>{t.plural(view.committed.length, "moveBodyOne", "moveBody")}</p>
          <ul className={styles.fileList}>
            {view.committed.slice(0, SHOWN).map((f) => (
              <li key={f}>
                <code>{f}</code>
              </li>
            ))}
            {view.committed.length > SHOWN && <li>{t("more", { n: view.committed.length - SHOWN })}</li>}
          </ul>
        </ConfirmDialog>
      )}
    </>
  );
}
