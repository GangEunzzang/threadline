import type { FeatureView, PrStatus } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import styles from "./Ship.module.css";

type Item = { label: string; ok: boolean | null; note?: string };

export function checklist(f: FeatureView, pr: PrStatus | undefined): Item[] {
  const status = (id: string) => f.stages.find((s) => s.id === id)?.status;
  const design = status("design");
  const items: Item[] = [
    { label: "Spec approved", ok: f.spec_approved },
    { label: "Design picked or skipped", ok: design === "done" || design === "skipped" },
  ];
  if (f.criteria.length > 0) {
    const met = f.progress?.items.filter((i) => i.status === "done").length ?? 0;
    items.push({ label: "Every done-when item met", ok: f.progress ? met >= f.criteria.length : null, note: f.progress ? `${met} of ${f.criteria.length}` : "No report yet" });
  }
  items.push({ label: "Checks passed or verified", ok: status("qa") === "done" ? true : f.checks?.ok === false && !f.checks.stale ? false : null, note: status("qa") === "done" ? undefined : f.checks?.ok === false ? "Last run failed" : "Not run yet" });
  if (pr) {
    const failing = pr.checks.filter((c) => c.state === "fail").length;
    const pending = pr.checks.filter((c) => c.state === "pending").length;
    items.push({
      label: "CI checks on the pull request",
      ok: failing > 0 ? false : pending > 0 ? null : true,
      note: failing > 0 ? `${failing} failing` : pending > 0 ? `${pending} running` : pr.checks.length === 0 ? "None set up" : undefined,
    });
    items.push({ label: "Review comments", ok: pr.comments.length === 0 ? true : null, note: pr.comments.length > 0 ? `${pr.comments.length} to look at` : "None" });
  }
  return items;
}

export function Checklist({ items }: { items: Item[] }) {
  const done = items.filter((i) => i.ok === true).length;
  return (
    <section className={styles.card} aria-label="Ready to merge">
      <div className={styles.cardHead}>
        <h3 className={styles.cardTitle}>Ready to merge</h3>
        <span className={styles.count}>
          {done} of {items.length}
        </span>
      </div>
      <ul className={styles.checklist}>
        {items.map((i) => (
          <li key={i.label} className={styles.checkItem}>
            <span className={`${styles.mark} ${i.ok === true ? styles.markOk : i.ok === false ? styles.markBad : styles.markWait}`} aria-label={i.ok === true ? "Done" : i.ok === false ? "Not done" : "Waiting"}>
              {i.ok === true ? <Icon name="check" size={11} /> : i.ok === false ? <Icon name="x" size={10} /> : null}
            </span>
            <span className={styles.checkLabel}>{i.label}</span>
            {i.note && <span className={styles.checkNote}>{i.note}</span>}
          </li>
        ))}
      </ul>
    </section>
  );
}
