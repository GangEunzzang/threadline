import type { Event, FeatureId } from "@threadline/api-client";
import { ago } from "../../shared/time";
import { useThreadEvents } from "./api";
import styles from "./Ship.module.css";

type Step = { key: string; at: number; text: string };

export function steps(events: Event[]): Step[] {
  const out: Step[] = [];
  let runs = 0;
  let cost = 0;
  let firstRun = 0;
  for (const e of events) {
    const k = e.kind;
    const push = (text: string) => out.push({ key: `${e.seq}`, at: e.at_ms, text });
    switch (k.type) {
      case "feature_created":
        push("Feature created");
        break;
      case "spec_questions":
        if (k.questions.length > 0) push(`Agent asked ${k.questions.length} question${k.questions.length === 1 ? "" : "s"} about the spec`);
        break;
      case "spec_approved":
        push("Spec approved");
        break;
      case "design_round_finished":
        if (k.variants.length > 0) push(`${k.variants.length} designs drafted (round ${k.round})`);
        break;
      case "design_approved":
        push(`Design ${k.key} approved`);
        break;
      case "design_skipped":
        push("Design skipped");
        break;
      case "run_started":
        if (k.purpose === "build") {
          runs += 1;
          if (!firstRun) firstRun = e.at_ms;
        }
        break;
      case "run_finished":
        cost += k.cost_usd ?? 0;
        break;
      case "checks_finished":
        push(k.ok ? "Checks passed" : "Checks failed");
        break;
      case "qa_verified":
        push("Verified by hand");
        break;
      case "criteria_report": {
        const met = k.items.filter((i) => i.status === "done").length;
        if (k.purpose === "verify") push(`Agent checked the spec: ${met} of ${k.items.length} met`);
        break;
      }
      case "shipped":
        push(k.method === "merge" ? `Merged into ${k.target}` : "Pull request opened or updated");
        break;
      default:
        break;
    }
  }
  if (runs > 0) {
    out.push({ key: "runs", at: firstRun, text: `Agent built it over ${runs} run${runs === 1 ? "" : "s"}${cost > 0 ? ` · $${cost.toFixed(2)}` : ""}` });
    out.sort((a, b) => a.at - b.at);
  }
  return out;
}

export function Timeline({ repo, id }: { repo: string; id: FeatureId }) {
  const thread = useThreadEvents(repo, id);
  const list = steps(thread.data ?? []);
  if (list.length === 0) return null;
  return (
    <section className={styles.card} aria-label="How this feature got here">
      <h3 className={styles.cardTitle}>How it got here</h3>
      <ol className={styles.timeline}>
        {list.map((s) => (
          <li key={s.key} className={styles.tlItem}>
            <span className={styles.tlDot} aria-hidden />
            <span className={styles.tlText}>{s.text}</span>
            <span className={styles.tlWhen}>{ago(s.at)}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
