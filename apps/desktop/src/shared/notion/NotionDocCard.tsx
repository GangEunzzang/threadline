import { openUrl } from "@tauri-apps/plugin-opener";
import type { NotionView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../i18n";
import { relativeTime } from "../time";
import styles from "./Notion.module.css";

const text: Dict<"from" | "synced" | "open" | "hereTitle" | "hereBody" | "goneTitle" | "goneBody"> = {
  en: {
    from: "From Notion",
    synced: "Synced {when}. Edits made in Notion come in with the next sync.",
    open: "Open in Notion",
    hereTitle: "From Notion · changed here",
    hereBody: "This copy differs from the page in Notion. Syncing won’t replace it.",
    goneTitle: "From Notion · the page is gone",
    goneBody: "It was deleted in Notion or is no longer shared. This copy stays because it was changed here.",
  },
  ko: {
    from: "Notion에서 가져옴",
    synced: "{when} 동기화. Notion에서 수정하면 다음 동기화 때 반영돼요.",
    open: "Notion에서 열기",
    hereTitle: "Notion에서 가져옴 · 여기서 수정됨",
    hereBody: "이 사본이 Notion의 문서와 달라요. 동기화해도 덮어쓰지 않아요.",
    goneTitle: "Notion에서 가져옴 · 문서가 사라짐",
    goneBody: "Notion에서 삭제됐거나 더 이상 공유되지 않아요. 여기서 수정했기 때문에 이 사본은 남아 있어요.",
  },
};

/** Above a doc that came from Notion: where it lives there and when it was last read. */
export function NotionDocCard({ view, path }: { view: NotionView | undefined; path: string }) {
  const t = useT(text);
  const doc = view?.docs.find((d) => d.path === path);
  if (!doc || doc.state === "changed_in_notion") return null;
  const title = doc.state === "changed_here" ? t("hereTitle") : doc.state === "gone" ? t("goneTitle") : t("from");
  const body = doc.state === "changed_here" ? t("hereBody") : doc.state === "gone" ? t("goneBody") : t("synced", { when: relativeTime(doc.synced_ms) });
  return (
    <section className={styles.docCard} aria-label={t("from")}>
      <span className={styles.docCardIcon} aria-hidden>
        <Icon name="globe" size={14} />
      </span>
      <div className={styles.docCardText}>
        <span className={styles.docCardTitle}>{title}</span>
        <span className={styles.docCardBody}>{body}</span>
      </div>
      <div className={styles.docCardActions}>
        {doc.state !== "gone" && (
          <Button kind="ghost" onClick={() => void openUrl(doc.url).catch(() => undefined)}>
            {t("open")}
          </Button>
        )}
      </div>
    </section>
  );
}
