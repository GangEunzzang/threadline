import { call, type ReleasesView } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useDraft } from "../../shared/useDraft";
import { useReleaseAction, useReleaseDraft } from "./api";
import styles from "./Releases.module.css";

const text: Dict<
  | "title" | "from" | "featuresOne" | "features" | "none" | "drafting" | "noteLabel" | "redraft" | "cancel" | "start" | "starting" | "steps"
  | "previewTitle" | "branch" | "previewStart" | "previewHelp"
> = {
  en: {
    title: "New release",
    from: "Builds the last commit on {branch}. Uncommitted changes aren't included.",
    featuresOne: "Drafted from {n} feature shipped since the last release. Edit it as you like.",
    features: "Drafted from {n} features shipped since the last release. Edit it as you like.",
    none: "No features shipped since the last release. Write what changed, or leave it.",
    drafting: "Drafting the note from the threads…",
    noteLabel: "Release note",
    redraft: "Draft again",
    cancel: "Cancel",
    start: "Start release",
    starting: "Starting…",
    steps: "Then: {steps}",
    previewTitle: "Preview a branch",
    branch: "Branch",
    previewStart: "Deploy preview",
    previewHelp: "Builds the branch and deploys it to {env} at {url}.",
  },
  ko: {
    title: "새 릴리스",
    from: "{branch} 브랜치의 마지막 커밋을 빌드해요. 커밋하지 않은 변경은 빠져요.",
    featuresOne: "지난 릴리스 뒤로 출시한 기능 {n}개로 초안을 썼어요. 자유롭게 고쳐요.",
    features: "지난 릴리스 뒤로 출시한 기능 {n}개로 초안을 썼어요. 자유롭게 고쳐요.",
    none: "지난 릴리스 뒤로 출시한 기능이 없어요. 바뀐 점을 적거나 비워 둬요.",
    drafting: "스레드에서 노트 초안을 쓰는 중…",
    noteLabel: "릴리스 노트",
    redraft: "다시 초안 쓰기",
    cancel: "취소",
    start: "릴리스 시작",
    starting: "시작하는 중…",
    steps: "진행 순서: {steps}",
    previewTitle: "브랜치 미리보기",
    branch: "브랜치",
    previewStart: "미리보기 배포",
    previewHelp: "브랜치를 빌드해서 {env}의 {url}에 배포해요.",
  },
};

export function NewRelease({ repo, steps, onDone }: { repo: string; steps: string; onDone: () => void }) {
  const t = useT(text);
  const draft = useReleaseDraft(repo, true);
  const [note, setNote, clear] = useDraft(`release-note:${repo}`);
  const start = useReleaseAction(repo, (n: string) => call("release.start", { repo, note: n }));
  const shown = note || draft.data?.note || "";
  const count = draft.data?.features.length ?? 0;
  return (
    <section className={styles.composer} aria-label={t("title")}>
      <h2 className={styles.sectionTitle}>{t("title")}</h2>
      {draft.data && <p className={styles.hint}>{t("from", { branch: draft.data.branch })}</p>}
      {draft.isLoading ? (
        <p className={styles.hint}>{t("drafting")}</p>
      ) : (
        <>
          <p className={styles.hint}>{count > 0 ? t.plural(count, "featuresOne", "features", { n: count }) : t("none")}</p>
          <textarea className={styles.note} value={shown} spellCheck={false} aria-label={t("noteLabel")} onChange={(e) => setNote(e.target.value)} />
        </>
      )}
      <p className={styles.hint}>{t("steps", { steps })}</p>
      {(draft.error || start.error) && <Notice onDismiss={() => start.reset()}>{(draft.error ?? start.error)?.message ?? ""}</Notice>}
      <div className={styles.actions}>
        {note && (
          <Button kind="ghost" onClick={clear}>
            {t("redraft")}
          </Button>
        )}
        <span className={styles.grow} />
        <Button kind="ghost" onClick={onDone}>
          {t("cancel")}
        </Button>
        <Button
          kind="primary"
          disabled={start.isPending || draft.isLoading}
          onClick={() =>
            start.mutate(shown, {
              onSuccess: () => {
                clear();
                onDone();
              },
            })
          }
        >
          {start.isPending ? t("starting") : t("start")}
        </Button>
      </div>
    </section>
  );
}

export function PreviewBranch({ repo, view, onDone }: { repo: string; view: ReleasesView; onDone: () => void }) {
  const t = useT(text);
  const [branch, setBranch] = useState(view.branches[0] ?? "");
  const preview = useReleaseAction(repo, (b: string) => call("release.preview", { repo, branch: b }));
  const env = view.environments.find((e) => e.environment.kind === "preview")?.environment;
  const slug = branch.toLowerCase().replace(/[^a-z0-9]/g, "-").replace(/^-+|-+$/g, "") || "branch";
  return (
    <section className={styles.composer} aria-label={t("previewTitle")}>
      <h2 className={styles.sectionTitle}>{t("previewTitle")}</h2>
      {env && <p className={styles.hint}>{t("previewHelp", { env: env.name, url: env.url.replace("{branch}", slug) })}</p>}
      <select className={styles.select} value={branch} onChange={(e) => setBranch(e.target.value)} aria-label={t("branch")}>
        {view.branches.map((b) => (
          <option key={b} value={b}>
            {b}
          </option>
        ))}
      </select>
      {preview.error && <Notice onDismiss={() => preview.reset()}>{preview.error.message}</Notice>}
      <div className={styles.actions}>
        <span className={styles.grow} />
        <Button kind="ghost" onClick={onDone}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={preview.isPending || !branch} onClick={() => preview.mutate(branch, { onSuccess: onDone })}>
          {t("previewStart")}
        </Button>
      </div>
    </section>
  );
}
