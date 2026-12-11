import { useMutation } from "@tanstack/react-query";
import { call, type CheckoutView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Blocker.module.css";

const text: Dict<"behindOne" | "behindMany" | "detached" | "onBranch" | "dirty" | "offline" | "update" | "updating" | "runAnyway" | "notNow"> = {
  en: {
    behindOne: "The code here is {n} commit behind {against}",
    behindMany: "The code here is {n} commits behind {against}",
    detached: "This checkout isn’t on a branch. A run now tests old code.",
    onBranch: "{branch} is behind. A run now tests old code.",
    dirty: "There are uncommitted changes here, so Threadline won’t update it. Commit or stash them, or run anyway.",
    offline: "Couldn’t reach the remote; counted from the last fetch.",
    update: "Update to latest",
    updating: "Updating…",
    runAnyway: "Run anyway",
    notNow: "Not now",
  },
  ko: {
    behindOne: "코드가 {against}보다 커밋 {n}개 뒤처짐",
    behindMany: "코드가 {against}보다 커밋 {n}개 뒤처짐",
    detached: "브랜치 없이 체크아웃된 상태. 지금 실행하면 옛 코드를 점검함",
    onBranch: "{branch} 브랜치가 뒤처짐. 지금 실행하면 옛 코드를 점검함",
    dirty: "커밋하지 않은 변경이 있어 업데이트하지 않음. 커밋이나 stash 후 업데이트, 또는 그대로 실행",
    offline: "원격 연결 실패. 마지막으로 받아온 기준",
    update: "최신으로 업데이트",
    updating: "업데이트 중…",
    runAnyway: "그대로 실행",
    notNow: "나중에",
  },
};

/** Before a map run: the checkout is behind its upstream, so the run would test old code. Shown when it can't catch up by itself. */
export function CheckoutCard({ repo, view, error, onUpdated, onRunAnyway, onDismiss }: { repo: string; view: CheckoutView; error?: string | null; onUpdated: () => void; onRunAnyway: () => void; onDismiss: () => void }) {
  const t = useT(text);
  const update = useMutation({ mutationFn: () => call("map.update_checkout", { repo }), onSuccess: (v) => v.behind === 0 && onUpdated() });
  const against = view.against ?? "";
  const title = t.plural(view.behind, "behindOne", "behindMany", { against });
  return (
    <section className={styles.card} aria-label={title} role="alert">
      <div className={styles.head}>
        <span className={styles.icon} aria-hidden>
          <Icon name="clock" size={14} />
        </span>
        <span className={styles.text}>
          <h4 className={styles.title}>{title}</h4>
          <p className={styles.detail}>{view.branch ? t("onBranch", { branch: view.branch }) : t("detached")}</p>
          {view.dirty && <p className={styles.detail}>{t("dirty")}</p>}
          {view.offline && <p className={styles.detail}>{t("offline")}</p>}
        </span>
      </div>
      <div className={styles.actions}>
        {!view.dirty && (
          <Button kind="primary" disabled={update.isPending} onClick={() => update.mutate()}>
            {update.isPending ? t("updating") : t("update")}
          </Button>
        )}
        <Button kind={view.dirty ? "primary" : "secondary"} disabled={update.isPending} onClick={onRunAnyway}>
          {t("runAnyway")}
        </Button>
        <Button kind="ghost" disabled={update.isPending} onClick={onDismiss}>
          {t("notNow")}
        </Button>
      </div>
      {update.error ? <Notice onDismiss={() => update.reset()}>{update.error.message}</Notice> : error && <Notice>{error}</Notice>}
    </section>
  );
}
