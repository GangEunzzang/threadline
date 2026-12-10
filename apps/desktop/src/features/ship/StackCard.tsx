import type { CheckState, FeatureView, StackEntry, StackState } from "@threadline/api-client";
import { Icon, type IconName } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { prNumber } from "../../shared/hosts";
import { useRoute } from "../../shared/route";
import { useStack } from "./api";
import { badgeOf, stackNote, type Badge } from "./stack";
import styles from "./Ship.module.css";

type Key = "title" | "sub" | "on" | "thisOne" | StackState | "draft" | "auto" | "checksPass" | "checksFail" | "checksRun" | "parentMerges" | "thisMerges" | "failed";

const text: Dict<Key> = {
  en: {
    title: "Stacked pull requests",
    sub: "each one builds on the one below",
    on: "on {base}",
    thisOne: "this one",
    not_shipped: "Not shipped",
    open: "Open",
    merged: "Merged",
    closed: "Closed",
    draft: "Draft",
    auto: "Auto-merge on",
    checksPass: "checks passed",
    checksFail: "checks failing",
    checksRun: "checks running",
    parentMerges: "When {parent} merges, this one moves onto {base} by itself and its checks run again.",
    thisMerges: "When this one merges, {child} moves onto {base} by itself and its checks run again.",
    failed: "Couldn’t read the stack.",
  },
  ko: {
    title: "쌓인 PR",
    sub: "아래 것 위에 하나씩 쌓임",
    on: "{base} 위",
    thisOne: "이 기능",
    not_shipped: "출시 전",
    open: "열림",
    merged: "병합됨",
    closed: "닫힘",
    draft: "초안",
    auto: "자동 병합 켜짐",
    checksPass: "점검 통과",
    checksFail: "점검 실패",
    checksRun: "점검 중",
    parentMerges: "{parent} 병합 시 이 기능도 {base} 위로 자동 이동, 점검 다시 실행",
    thisMerges: "이 기능 병합 시 {child}도 {base} 위로 자동 이동, 점검 다시 실행",
    failed: "스택을 못 읽었어요.",
  },
};

const muted = styles.stackMuted ?? "";
const open = styles.stackOpen ?? "";
const TONE: Record<Badge, string> = { not_shipped: muted, open, draft: muted, auto: open, merged: styles.stackMerged ?? "", closed: muted };
const CHECKS: Record<CheckState, { key: "checksPass" | "checksFail" | "checksRun"; icon: IconName; tone: string } | null> = {
  pass: { key: "checksPass", icon: "check", tone: styles.stackMerged ?? "" },
  fail: { key: "checksFail", icon: "x", tone: styles.bad ?? "" },
  pending: { key: "checksRun", icon: "stop", tone: muted },
  skipped: null,
};

function Checks({ state }: { state: CheckState | null }) {
  const t = useT(text);
  const c = state ? CHECKS[state] : null;
  if (!c) return null;
  return (
    <span className={`${styles.stackChecks} ${c.tone}`}>
      {" · "}
      <Icon name={c.icon} size={11} />
      {t(c.key)}
    </span>
  );
}

function name(e: StackEntry): string {
  return prNumber(e.url) ?? e.id;
}

export function StackCard({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const stack = useStack(repo, feature.id, feature.updated_ms);
  if (stack.error) return <p className={styles.help}>{t("failed")}</p>;
  const list = stack.data ?? [];
  if (list.length === 0) return null;
  const byId = new Map(list.map((e) => [e.id as string, e]));
  const label = (on: string) => {
    const below = byId.get(on);
    return below ? name(below) : on;
  };
  const note = stackNote(list);
  return (
    <section className={styles.card} aria-label={t("title")}>
      <div className={styles.cardHead}>
        <Icon name="stack" size={14} color="var(--tl-muted)" />
        <h3 className={styles.cardTitle}>{t("title")}</h3>
        <span className={styles.count}>{t("sub")}</span>
      </div>
      <ol className={styles.stack}>
        {list.map((e) => (
          <li key={e.id}>
            <button className={e.current ? styles.stackRowOn : styles.stackRow} disabled={e.current} onClick={() => go({ name: "feature", id: e.id })}>
              <span className={`${styles.stackDot} ${TONE[badgeOf(e)]}`} aria-hidden="true" />
              <span className={styles.stackText}>
                <span className={styles.stackName}>
                  {name(e)} · {e.title}
                </span>
                <span className={styles.stackOn}>
                  {t("on", { base: label(e.on) })}
                  {e.current ? ` · ${t("thisOne")}` : ""}
                  <Checks state={e.checks} />
                </span>
              </span>
              <span className={`${styles.stackBadge} ${TONE[badgeOf(e)]}`}>{t(badgeOf(e))}</span>
            </button>
          </li>
        ))}
      </ol>
      {note && <p className={styles.help}>{note.kind === "parent" ? t("parentMerges", { parent: label(note.parent), base: note.base }) : t("thisMerges", { child: label(note.child), base: note.base })}</p>}
    </section>
  );
}
