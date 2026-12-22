import { openUrl } from "@tauri-apps/plugin-opener";
import type { NotionView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../i18n";
import { relativeTime } from "../time";
import { NotionDiffDialog } from "./NotionDiffDialog";
import { PublishPreview } from "./PublishPreview";
import styles from "./Notion.module.css";

const text: Dict<
  | "from" | "synced" | "open" | "hereTitle" | "hereBody" | "goneTitle" | "goneBody" | "theirsTitle" | "theirsBody" | "see" | "update"
  | "pubTitle" | "pubBody" | "pubHereTitle" | "pubHereBody" | "pubGoneTitle" | "pubGoneBody"
> = {
  en: {
    from: "From Notion",
    synced: "Synced {when}. Edits made in Notion come in with the next sync.",
    open: "Open in Notion",
    hereTitle: "From Notion · changed here",
    hereBody: "This copy differs from the page in Notion. Syncing won’t replace it; publish the update to send it back.",
    goneTitle: "From Notion · the page is gone",
    goneBody: "It was deleted in Notion or is no longer shared. This copy stays because it was changed here.",
    theirsTitle: "Changed in Notion",
    theirsBody: "Someone edited the page in Notion and this copy differs. Compare them and pick one.",
    see: "See the difference",
    update: "Publish update",
    pubTitle: "In Notion",
    pubBody: "Published {when}. The page there matches this doc.",
    pubHereTitle: "In Notion · changed here since",
    pubHereBody: "This doc changed after it was published {when}. Review the plan to update the page in place.",
    pubGoneTitle: "In Notion · the page is gone",
    pubGoneBody: "It was deleted in Notion or is no longer shared. Publishing creates it again.",
  },
  ko: {
    from: "Notion에서 가져옴",
    synced: "{when} 동기화. Notion에서 수정하면 다음 동기화 때 반영돼요.",
    open: "Notion에서 열기",
    hereTitle: "Notion에서 가져옴 · 여기서 수정됨",
    hereBody: "이 사본이 Notion의 문서와 달라요. 동기화해도 덮어쓰지 않아요. 수정을 게시하면 Notion으로 보내요.",
    goneTitle: "Notion에서 가져옴 · 문서가 사라짐",
    goneBody: "Notion에서 삭제됐거나 더 이상 공유되지 않아요. 여기서 수정했기 때문에 이 사본은 남아 있어요.",
    theirsTitle: "Notion에서 바뀜",
    theirsBody: "누군가 Notion에서 문서를 수정했고 이 사본과 달라요. 비교하고 하나를 골라 주세요.",
    see: "차이 보기",
    update: "수정 게시",
    pubTitle: "Notion에 있음",
    pubBody: "{when} 게시. Notion의 문서가 이 문서와 같아요.",
    pubHereTitle: "Notion에 있음 · 그 뒤 여기서 바뀜",
    pubHereBody: "{when} 게시한 뒤 이 문서가 바뀌었어요. 계획을 검토하면 그 문서를 제자리에서 수정해요.",
    pubGoneTitle: "Notion에 있음 · 문서가 사라짐",
    pubGoneBody: "Notion에서 삭제됐거나 더 이상 공유되지 않아요. 게시하면 다시 만들어요.",
  },
};

/** Above a doc that lives in Notion too, read from it or published to it: where it stands and the one thing to do about it. */
export function NotionDocCard({ repo, view, path }: { repo: string; view: NotionView | undefined; path: string }) {
  const t = useT(text);
  const [dialog, setDialog] = useState<"diff" | "publish" | null>(null);
  const doc = view?.docs.find((d) => d.path === path);
  const pub = doc ? undefined : view?.published.find((p) => p.path === path && p.published_ms > 0);
  const state = doc?.state ?? pub?.state;
  if (!state) return null;
  const url = doc?.url ?? pub?.url ?? "";
  const when = relativeTime(doc?.synced_ms ?? pub?.published_ms ?? 0);
  const [title, body] =
    state === "changed_in_notion"
      ? [t("theirsTitle"), t("theirsBody")]
      : doc
        ? state === "changed_here"
          ? [t("hereTitle"), t("hereBody")]
          : state === "gone"
            ? [t("goneTitle"), t("goneBody")]
            : [t("from"), t("synced", { when })]
        : state === "changed_here"
          ? [t("pubHereTitle"), t("pubHereBody", { when })]
          : state === "gone"
            ? [t("pubGoneTitle"), t("pubGoneBody")]
            : [t("pubTitle"), t("pubBody", { when })];
  return (
    <section className={styles.docCard} aria-label={doc ? t("from") : t("pubTitle")}>
      <span className={`${styles.docCardIcon} ${state === "current" ? "" : styles.youIcon}`} aria-hidden>
        <Icon name="globe" size={14} />
      </span>
      <div className={styles.docCardText}>
        <span className={styles.docCardTitle}>{title}</span>
        <span className={styles.docCardBody}>{body}</span>
      </div>
      <div className={styles.docCardActions}>
        {state !== "gone" && url && (
          <Button kind="ghost" onClick={() => void openUrl(url).catch(() => undefined)}>
            {t("open")}
          </Button>
        )}
        {state === "changed_in_notion" && (
          <Button kind="primary" onClick={() => setDialog("diff")}>
            {t("see")}
          </Button>
        )}
        {(state === "changed_here" || (state === "gone" && !doc)) && (
          <Button kind="primary" disabled={view?.publishing} onClick={() => setDialog("publish")}>
            {t("update")}
          </Button>
        )}
      </div>
      {dialog === "diff" && <NotionDiffDialog repo={repo} path={path} onClose={() => setDialog(null)} />}
      {dialog === "publish" && <PublishPreview repo={repo} paths={[path]} onClose={() => setDialog(null)} />}
    </section>
  );
}
