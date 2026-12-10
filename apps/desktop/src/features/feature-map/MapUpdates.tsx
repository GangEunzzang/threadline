import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type ChangeCause, type MapChangeKind, type MapUpdate, type MapView } from "@threadline/api-client";
import { Badge, Button, Icon, type Tone } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { causeLabel, changeCounts } from "./living";
import styles from "./MapUpdates.module.css";

const text: Dict<
  | "updatedOne" | "updatedMany" | "fromCommitOne" | "fromCommitMany" | "fromFeature" | "review" | "hide" | "undo" | "undoing" | "dismiss"
  | "added" | "removed" | "out_of_date" | "sumNew" | "sumGone" | "sumStale" | "changes" | "fromOne"
> = {
  en: {
    updatedOne: "Map updated · {n} change",
    updatedMany: "Map updated · {n} changes",
    fromCommitOne: "from {n} commit · {when}",
    fromCommitMany: "from {n} commits · {when}",
    fromFeature: "from {feature} · {when}",
    review: "Review",
    hide: "Hide",
    undo: "Undo",
    undoing: "Undoing…",
    dismiss: "Dismiss",
    added: "New",
    removed: "Route gone",
    out_of_date: "Out of date",
    sumNew: "{n} new",
    sumGone: "{n} gone",
    sumStale: "{n} out of date",
    fromOne: "from {cause} · {when}",
    changes: "Changes",
  },
  ko: {
    updatedOne: "지도 갱신 · 변경 {n}개",
    updatedMany: "지도 갱신 · 변경 {n}개",
    fromCommitOne: "커밋 {n}개 · {when}",
    fromCommitMany: "커밋 {n}개 · {when}",
    fromFeature: "{feature} · {when}",
    review: "검토",
    hide: "접기",
    undo: "되돌리기",
    undoing: "되돌리는 중…",
    dismiss: "닫기",
    added: "새 화면",
    removed: "사라진 경로",
    out_of_date: "변경 후 미확인",
    sumNew: "새 화면 {n}",
    sumGone: "사라진 경로 {n}",
    sumStale: "변경 후 미확인 {n}",
    fromOne: "{cause} · {when}",
    changes: "변경 내용",
  },
};

export const kindTone: Record<MapChangeKind, Tone> = { added: "accent", removed: "bad", out_of_date: "you" };

function Causes({ causes }: { causes: ChangeCause[] }) {
  if (causes.length === 0) return null;
  return <span className={styles.causes}>{causes.map(causeLabel).join(" · ")}</span>;
}

function Update({ repo, update }: { repo: string; update: MapUpdate }) {
  const t = useT(text);
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const done = (v: MapView) => client.setQueryData(["map", repo], v);
  const undo = useMutation({ mutationFn: () => call("map.undo_update", { repo, id: update.id }), onSuccess: done });
  const seen = useMutation({ mutationFn: () => call("map.seen_update", { repo, id: update.id }), onSuccess: done });
  const n = update.changes.length;
  const counts = changeCounts(update.changes);
  const commits = update.causes.filter((c) => c.commit).length;
  const when = ago(Number(update.at_ms));
  const one = update.causes.length === 1 ? update.causes[0] : undefined;
  const from = one ? t("fromOne", { cause: causeLabel(one), when }) : commits > 0 ? t.plural(commits, "fromCommitOne", "fromCommitMany", { when }) : t("fromFeature", { feature: update.causes[0]?.feature ?? "", when });
  const summary = [
    counts.added > 0 && t("sumNew", { n: counts.added }),
    counts.removed > 0 && t("sumGone", { n: counts.removed }),
    counts.stale > 0 && t("sumStale", { n: counts.stale }),
  ].filter(Boolean).join(" · ");
  return (
    <section className={styles.note} aria-label={t.plural(n, "updatedOne", "updatedMany")}>
      <div className={styles.head}>
        <Icon name="reload" size={14} />
        <span className={styles.title}>
          <b>{t.plural(n, "updatedOne", "updatedMany")}</b>
          <span className={styles.meta}>{from}</span>
        </span>
        <Button kind="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t("hide") : t("review")}
        </Button>
        <Button kind="ghost" disabled={undo.isPending} onClick={() => undo.mutate()}>
          {undo.isPending ? t("undoing") : t("undo")}
        </Button>
        <button className={styles.close} aria-label={t("dismiss")} disabled={seen.isPending} onClick={() => seen.mutate()}>
          <Icon name="x" size={14} />
        </button>
      </div>
      <p className={styles.meta}>{summary}</p>
      {open && (
        <ul className={styles.list} aria-label={t("changes")}>
          {update.changes.map((c) => (
            <li key={`${c.kind}-${c.screen}`} className={styles.item}>
              <Badge tone={kindTone[c.kind]}>{t(c.kind)}</Badge>
              <span className={styles.name}>{c.name}</span>
              <code className={styles.route}>{c.route}</code>
              {update.causes.length > 1 && <Causes causes={c.causes} />}
            </li>
          ))}
        </ul>
      )}
      {undo.error && <Notice onDismiss={() => undo.reset()}>{undo.error.message}</Notice>}
      {seen.error && <Notice onDismiss={() => seen.reset()}>{seen.error.message}</Notice>}
    </section>
  );
}

/** The map's own updates from the code, newest first, until each is dismissed or undone. */
export function MapUpdates({ repo, view }: { repo: string; view: MapView }) {
  const open = view.living.updates.filter((u) => !u.seen);
  if (open.length === 0) return null;
  return (
    <>
      {open.map((u) => (
        <Update key={u.id} repo={repo} update={u} />
      ))}
    </>
  );
}
