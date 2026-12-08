import { useQuery } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { needOf } from "../../entities/feature";
import { useGuide } from "../../shared/guide";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import styles from "./Inbox.module.css";

export function InboxScreen({ repo }: { repo: RepoInfo }) {
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const go = useRoute((s) => s.go);
  const show = useGuide((s) => s.show);
  const items = (features.data ?? []).flatMap((f) => {
    const need = needOf(f);
    return need ? [{ f, need }] : [];
  });
  const order = { failed: 0, approve: 1, decide: 2, ready: 3 } as const;
  items.sort((a, b) => order[a.need.kind] - order[b.need.kind] || b.f.updated_ms - a.f.updated_ms);

  return (
    <>
      <ScreenHeader crumbs={[{ label: "Inbox" }]} />
      <div className={styles.body}>
        {features.isSuccess && items.length === 0 && (
          <div className={styles.empty}>
            <Icon name="check" size={22} color="var(--tl-ok)" />
            <p className={styles.emptyTitle}>Nothing needs you</p>
            <p>Approvals, picks, failures and features ready to ship show up here.</p>
          </div>
        )}
        <ul className={styles.list}>
          {items.map(({ f, need }) => (
            <li key={f.id} className={styles.row}>
              <span className={`${styles.mark} ${styles[need.kind]}`} aria-hidden>
                <Icon name={need.kind === "failed" ? "x" : need.kind === "ready" ? "send" : "check"} size={12} />
              </span>
              <span className={styles.text}>
                <span className={styles.reason}>{need.text}</span>
                <span className={styles.meta}>
                  {f.id} · {f.title} · {relativeTime(f.updated_ms)}
                </span>
              </span>
              <Button
                kind={need.kind === "failed" ? "primary" : "secondary"}
                onClick={() => {
                  go({ name: "feature", id: f.id });
                  show(need.tab);
                }}
              >
                {need.action}
              </Button>
            </li>
          ))}
        </ul>
      </div>
    </>
  );
}
