import { useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type PlanAction, type PublishKind } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT, type Dict } from "../i18n";
import { Notice } from "../Notice";
import { notionKeys, useNotionActions } from "./api";
import { NotionIssueCard } from "./NotionIssueCard";
import { NotionPicker } from "./NotionPicker";
import styles from "./Notion.module.css";

const text: Dict<
  | "title" | "help" | "loading" | "doc" | "does" | "blocks" | "goes" | "create" | "update" | "unchanged" | "skip" | "sumCreate" | "sumUpdate" | "sumSame" | "sumSkip" | "nothing" | "none"
  | "cancel" | "publish" | "publishOne" | "requests" | "linkInstead" | "linkTitle" | `kind_${PublishKind}`
> = {
  en: {
    title: "Publish to Notion",
    help: "This is what will be written. Pages Threadline made before are edited in place, so comments on blocks that don’t change stay. No other page is touched.",
    loading: "Working out the plan…",
    doc: "Doc",
    does: "Does",
    blocks: "Blocks",
    goes: "Goes to",
    create: "Create",
    update: "Update",
    unchanged: "Unchanged",
    skip: "Skip",
    sumCreate: "to create",
    sumUpdate: "to update",
    sumSame: "unchanged",
    sumSkip: "skipped",
    nothing: "Everything is already in Notion as it is here.",
    none: "No kind of doc is switched on yet. Switch one on under Publish to Notion.",
    cancel: "Cancel",
    publish: "Publish {n} pages",
    publishOne: "Publish 1 page",
    requests: "About {n} requests to Notion, paced to its rate limit.",
    linkInstead: "Use an existing page",
    linkTitle: "Pick the page “{title}” should update",
    kind_docs: "Docs",
    kind_reference: "Generated reference",
    kind_decisions: "Decisions",
    kind_reports: "Reports",
    kind_wiki: "Wiki",
  },
  ko: {
    title: "Notion에 게시",
    help: "아래 내용이 그대로 쓰여요. Threadline이 만든 문서는 제자리에서 수정해서, 바뀌지 않는 블록의 댓글은 남아요. 다른 문서는 건드리지 않아요.",
    loading: "계획을 세우는 중…",
    doc: "문서",
    does: "동작",
    blocks: "블록",
    goes: "보낼 곳",
    create: "새로 만들기",
    update: "수정",
    unchanged: "변경 없음",
    skip: "건너뜀",
    sumCreate: "새로 만들기",
    sumUpdate: "수정",
    sumSame: "변경 없음",
    sumSkip: "건너뜀",
    nothing: "모든 문서가 이미 여기와 같은 내용으로 Notion에 있어요.",
    none: "아직 켜진 문서 종류가 없어요. Notion에 게시에서 켜 주세요.",
    cancel: "취소",
    publish: "{n}개 문서 게시",
    publishOne: "1개 문서 게시",
    requests: "Notion 요청 약 {n}회 · 속도 제한에 맞춰 보내요.",
    linkInstead: "기존 문서 사용",
    linkTitle: "“{title}”이(가) 수정할 문서 고르기",
    kind_docs: "문서",
    kind_reference: "생성된 레퍼런스",
    kind_decisions: "결정 기록",
    kind_reports: "리포트",
    kind_wiki: "위키",
  },
};

const LABEL: Record<PlanAction, "create" | "update" | "unchanged" | "skip"> = { create: "create", update: "update", unchanged: "unchanged", skip: "skip" };

/** The plan before anything is written: each doc, what happens to it, how big it is and where it goes. Publishing starts only from here. */
export function PublishPreview({ repo, paths, onClose }: { repo: string; paths: string[] | null; onClose: () => void }) {
  const t = useT(text);
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  const client = useQueryClient();
  const key = notionKeys.plan(repo, paths);
  const plan = useQuery({ queryKey: key, queryFn: () => call("notion.plan", { repo, paths: paths ?? undefined }), gcTime: 0, retry: false });
  const { publish, link } = useNotionActions(repo);
  const [linking, setLinking] = useState<{ path: string; title: string } | null>(null);
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const items = plan.data?.items ?? [];
  const going = items.filter((i) => i.action === "create" || i.action === "update");
  const requests = going.reduce((n, i) => n + i.requests, 0);
  return (
    <>
    <dialog ref={ref} className={`${styles.dialog} ${styles.dialogWide}`} onClose={(e) => e.target === e.currentTarget && onClose()} aria-labelledby={id}>
      <div className={styles.dialogHead}>
        <h2 id={id} className={styles.dialogTitle}>
          {t("title")}
        </h2>
        <p className={styles.help}>{t("help")}</p>
      </div>
      <div className={styles.dialogBody}>
        {plan.isPending && <p className={styles.empty}>{t("loading")}</p>}
        {plan.error && <Notice>{plan.error.message}</Notice>}
        {publish.error && <Notice onDismiss={() => publish.reset()}>{publish.error.message}</Notice>}
        {link.error && <Notice onDismiss={() => link.reset()}>{link.error.message}</Notice>}
        {plan.data?.issue && <NotionIssueCard issue={plan.data.issue} onConnect={() => ref.current?.close()} onRetry={() => void plan.refetch()} busy={plan.isFetching} />}
        {plan.data && (
          <p className={styles.summary} role="status">
            <span>
              <b>{plan.data.creates}</b> {t("sumCreate")}
            </span>
            <span>
              <b>{plan.data.updates}</b> {t("sumUpdate")}
            </span>
            <span>
              <b>{plan.data.unchanged}</b> {t("sumSame")}
            </span>
            {plan.data.skipped > 0 && (
              <span>
                <b>{plan.data.skipped}</b> {t("sumSkip")}
              </span>
            )}
          </p>
        )}
        {plan.data && items.length === 0 && !plan.data.issue && <p className={styles.empty}>{t("none")}</p>}
        {items.length > 0 && (
          <table className={styles.table}>
            <thead>
              <tr>
                <th scope="col">{t("doc")}</th>
                <th scope="col">{t("does")}</th>
                <th scope="col" className={styles.num}>
                  {t("blocks")}
                </th>
                <th scope="col">{t("goes")}</th>
              </tr>
            </thead>
            <tbody>
              {items.map((i) => (
                <tr key={i.path} data-path={i.path}>
                  <td>
                    <span className={styles.cellTitle}>{i.title}</span>
                    <code className={styles.cellPath}>{i.path}</code>
                    {i.note && <span className={styles.cellNote}>{i.note}</span>}
                    {i.action === "create" && (
                      <button className={styles.textLink} onClick={() => setLinking({ path: i.path, title: i.title })}>
                        {t("linkInstead")}
                      </button>
                    )}
                  </td>
                  <td>
                    <span className={`${styles.act} ${styles[`act_${i.action}`] ?? ""}`}>{t(LABEL[i.action])}</span>
                  </td>
                  <td className={styles.num}>{i.blocks}</td>
                  <td>{i.place || t(`kind_${i.kind}`)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </div>
      <div className={styles.dialogFoot}>
        <span className={`${styles.help} ${styles.grow}`}>{going.length > 0 ? t("requests", { n: requests }) : plan.data && items.length > 0 ? t("nothing") : ""}</span>
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={going.length === 0 || !!plan.data?.issue || publish.isPending} onClick={() => publish.mutate(going.map((i) => i.path), { onSuccess: () => ref.current?.close() })}>
          {t.plural(going.length, "publishOne", "publish")}
        </Button>
      </div>
    </dialog>
      {linking && (
        <NotionPicker
          title={t("linkTitle", { title: linking.title })}
          onClose={() => setLinking(null)}
          onPick={([place]) => {
            if (place) link.mutate({ path: linking.path, page: place.id }, { onSuccess: () => void client.invalidateQueries({ queryKey: key }) });
          }}
        />
      )}
    </>
  );
}
