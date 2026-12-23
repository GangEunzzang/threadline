import { useMutation } from "@tanstack/react-query";
import { call, type ChangelogStyle, type NoteKind } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./ReleaseNotes.module.css";
import page from "./Releases.module.css";

const text: Dict<
  | "title" | "help" | "since" | "sinceHint" | "draft" | "drafting" | "again" | "from" | "fromStart" | "counts" | "nothing" | "nothingSince" | "notes" | "write" | "writeNew" | "writing" | "written" | "discard"
  | "style_keep_a_changelog" | "style_conventional" | "style_plain" | "kind_added" | "kind_changed" | "kind_fixed"
> = {
  en: {
    title: "Release notes",
    help: "Drafted from what shipped since the last tag. You review them before anything is written.",
    since: "Since tag",
    sinceHint: "Newest tag",
    draft: "Draft notes",
    drafting: "Drafting…",
    again: "Draft again",
    from: "Since {tag}",
    fromStart: "Everything so far (no tag yet)",
    counts: "{added} added · {changed} changed · {fixed} fixed",
    nothing: "Nothing to note yet.",
    nothingSince: "Nothing to note since {tag}.",
    notes: "Notes to add",
    write: "Add to {path}",
    writeNew: "Create {path}",
    writing: "Writing…",
    written: "Added under Unreleased in {path}. Review and commit it.",
    discard: "Discard",
    style_keep_a_changelog: "Keep a Changelog",
    style_conventional: "Conventional sections",
    style_plain: "This repository’s own style",
    kind_added: "Added",
    kind_changed: "Changed",
    kind_fixed: "Fixed",
  },
  ko: {
    title: "릴리스 노트",
    help: "마지막 태그 뒤에 출시된 것으로 초안을 만들어요. 쓰기 전에 확인할 수 있어요.",
    since: "기준 태그",
    sinceHint: "가장 최근 태그",
    draft: "노트 만들기",
    drafting: "만드는 중…",
    again: "다시 만들기",
    from: "{tag} 뒤",
    fromStart: "지금까지 전부 (태그 없음)",
    counts: "추가 {added} · 변경 {changed} · 수정 {fixed}",
    nothing: "아직 적을 변경이 없어요.",
    nothingSince: "{tag} 뒤로 적을 변경이 없어요.",
    notes: "추가할 노트",
    write: "{path}에 추가",
    writeNew: "{path} 만들기",
    writing: "쓰는 중…",
    written: "{path}의 Unreleased 아래에 추가했어요. 확인하고 커밋해 주세요.",
    discard: "버리기",
    style_keep_a_changelog: "Keep a Changelog",
    style_conventional: "컨벤셔널 섹션",
    style_plain: "이 저장소의 방식",
    kind_added: "추가",
    kind_changed: "변경",
    kind_fixed: "수정",
  },
};

const KINDS: NoteKind[] = ["added", "changed", "fixed"];

/** Release notes drafted from shipped work, edited here and written to the changelog only when asked. */
export function ReleaseNotes({ repo }: { repo: string }) {
  const t = useT(text);
  const [since, setSince] = useState("");
  const [notes, setNotes] = useState<string | null>(null);
  const draft = useMutation({ mutationFn: () => call("release.notes", { repo, since: since.trim() || undefined }), onSuccess: (d) => (setNotes(d.text), write.reset()) });
  const write = useMutation({ mutationFn: () => call("release.notes_write", { repo, notes: notes ?? "" }), onSuccess: () => setNotes(null) });
  const d = draft.data;
  const count = (k: NoteKind) => d?.items.filter((i) => i.kind === k).length ?? 0;
  const error = draft.error ?? write.error;
  return (
    <section className={page.card} aria-label={t("title")}>
      <div className={page.cardHead}>
        <span className={page.cardText}>
          <h2 className={page.cardTitle}>{t("title")}</h2>
          <p className={page.cardHelp}>{t("help")}</p>
        </span>
        <span className={page.cardTools}>
          <input className={styles.since} value={since} placeholder={t("sinceHint")} aria-label={t("since")} spellCheck={false} onChange={(e) => setSince(e.target.value)} />
          <Button disabled={draft.isPending} onClick={() => draft.mutate()}>
            {draft.isPending ? t("drafting") : d ? t("again") : t("draft")}
          </Button>
        </span>
      </div>
      {error && <Notice onDismiss={() => (draft.reset(), write.reset())}>{error.message}</Notice>}
      {write.data && notes === null && (
        <p className={styles.done} role="status">
          <Icon name="check" size={12} />
          {t("written", { path: write.data.path })}
        </p>
      )}
      {d && notes !== null && d.items.length === 0 && <p className={styles.hint}>{d.since ? t("nothingSince", { tag: d.since }) : t("nothing")}</p>}
      {d && notes !== null && d.items.length > 0 && (
        <>
          <p className={styles.meta}>
            <span>{d.since ? t("from", { tag: d.since }) : t("fromStart")}</span>
            <span>{t("counts", { added: count("added"), changed: count("changed"), fixed: count("fixed") })}</span>
            <span>{t(`style_${d.style as ChangelogStyle}`)}</span>
          </p>
          <ul className={styles.items}>
            {KINDS.flatMap((k) =>
              d.items
                .filter((i) => i.kind === k)
                .map((i) => (
                  <li key={`${k}-${i.from}-${i.text}`} className={styles.item}>
                    <span className={styles.kind}>{t(`kind_${k}`)}</span>
                    <span className={styles.itemText}>{i.text}</span>
                    <code className={styles.from}>{i.from}</code>
                  </li>
                )),
            )}
          </ul>
          <textarea className={styles.text} value={notes} rows={Math.min(14, Math.max(5, notes.split("\n").length + 1))} aria-label={t("notes")} spellCheck={false} onChange={(e) => setNotes(e.target.value)} />
          <div className={styles.actions}>
            <Button kind="ghost" onClick={() => (setNotes(null), draft.reset())}>
              {t("discard")}
            </Button>
            <Button kind="primary" disabled={write.isPending || !notes.trim()} onClick={() => write.mutate()}>
              {write.isPending ? t("writing") : t(d.exists ? "write" : "writeNew", { path: d.path })}
            </Button>
          </div>
        </>
      )}
    </section>
  );
}
