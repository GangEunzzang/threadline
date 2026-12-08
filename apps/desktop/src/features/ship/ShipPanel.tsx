import type { FeatureView, ShipOptions } from "@threadline/api-client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { useState } from "react";
import { useDraft, usePrStatus, useShip, useShipOptions } from "./api";
import { Checklist, checklist } from "./Checklist";
import { PrPanel } from "./PrPanel";
import { Timeline } from "./Timeline";
import styles from "./Ship.module.css";

function Shipped({ feature }: { feature: FeatureView }) {
  const s = feature.shipped;
  if (!s || s.stale) return null;
  return (
    <section className={styles.shipped} aria-label="Shipped">
      <p className={styles.shippedTitle}>
        <Icon name="check" size={14} />
        {s.method === "merge" ? `Merged into ${s.target}` : `Pull request opened against ${s.target}`}
      </p>
      <p className={styles.help}>
        {s.method === "merge" ? (
          <>
            Merge commit <code data-selectable>{s.commit.slice(0, 7)}</code> · {ago(s.at_ms)}. Nothing was pushed.
          </>
        ) : (
          <>Pushed {ago(s.at_ms)}. Review and merge it on GitHub.</>
        )}
      </p>
      {s.url && (
        <span>
          <Button icon={<Icon name="branch" size={13} />} onClick={() => void openUrl(s.url!)}>
            Open the pull request
          </Button>
        </span>
      )}
      <p className={styles.help}>If the agent changes the code again, Ship opens up again{s.url ? " and pushes to the same pull request" : ""}.</p>
    </section>
  );
}

function Option({
  title,
  action,
  body,
  blocked,
  primary,
  busy,
  onClick,
}: {
  title: string;
  action: string;
  body: string;
  blocked: string | null;
  primary: boolean;
  busy: boolean;
  onClick: () => void;
}) {
  return (
    <div className={styles.option}>
      <div className={styles.optionText}>
        <p className={styles.optionTitle}>{title}</p>
        <p className={styles.help}>{body}</p>
        {blocked && <p className={styles.blocked}>{blocked}</p>}
      </div>
      <Button kind={primary ? "primary" : "secondary"} disabled={!!blocked || busy} onClick={onClick}>
        {busy ? "Shipping…" : action}
      </Button>
    </div>
  );
}

function PrText({ feature, title, body, setTitle, setBody }: { feature: FeatureView; title: string; body: string; setTitle: (t: string) => void; setBody: (b: string) => void }) {
  return (
    <details className={styles.prText}>
      <summary>Pull request text</summary>
      <label className={styles.field}>
        <span>Title</span>
        <input className={styles.input} value={title} onChange={(e) => setTitle(e.target.value)} aria-label="Pull request title" />
      </label>
      <label className={styles.field}>
        <span>Description</span>
        <textarea className={styles.textarea} value={body} rows={10} onChange={(e) => setBody(e.target.value)} aria-label="Pull request description" />
      </label>
      <p className={styles.help}>
        Drafted from the agent’s summary, the done-when progress, decisions and checks. {feature.id} is added to the title, and the spec is linked from the description.
      </p>
    </details>
  );
}

function Options({ repo, feature, options }: { repo: string; feature: FeatureView; options: ShipOptions }) {
  const ship = useShip(repo, feature.id);
  const reopen = feature.shipped?.url ?? null;
  const draft = useDraft(repo, feature.id, feature.updated_ms, !reopen);
  const [edits, setEdits] = useState<{ title?: string; body?: string }>({});
  const title = edits.title ?? draft.data?.title ?? "";
  const body = edits.body ?? draft.data?.body ?? "";
  const setTitle = (t: string) => setEdits((e) => ({ ...e, title: t }));
  const setBody = (b: string) => setEdits((e) => ({ ...e, body: b }));
  const added = feature.files.reduce((n, f) => n + f.added, 0);
  const removed = feature.files.reduce((n, f) => n + f.removed, 0);
  const busy = ship.isPending;
  return (
    <>
      <dl className={styles.summary}>
        <dt>Branch</dt>
        <dd data-selectable>
          {options.branch} <span className={styles.arrow}>→</span> {options.target}
        </dd>
        <dt>Changes</dt>
        <dd>
          {feature.files.length} file{feature.files.length === 1 ? "" : "s"} · <span className={styles.add}>+{added}</span>{" "}
          <span className={styles.del}>−{removed}</span>
        </dd>
      </dl>
      {feature.shipped?.stale && <p className={styles.notice}>You shipped an earlier version. Ship again to include the latest changes.</p>}
      <div className={styles.options}>
        <Option
          title="Merge on this machine"
          action={`Merge into ${options.target}`}
          body={`Commits the changes on ${options.branch} and merges them into ${options.target} in this repository. Nothing is pushed.`}
          blocked={options.merge_blocked}
          primary
          busy={busy && ship.variables?.method === "merge"}
          onClick={() => ship.mutate({ method: "merge" })}
        />
        <Option
          title={reopen ? "Update the pull request" : "Open a pull request"}
          action={reopen ? "Push changes" : "Open pull request"}
          body={reopen ? `Commits the new changes on ${options.branch} and pushes them to the open pull request.` : `Commits and pushes ${options.branch} to origin, then opens a pull request against ${options.target}.`}
          blocked={options.pull_request_blocked}
          primary={!!reopen}
          busy={busy && ship.variables?.method === "pull_request"}
          onClick={() => ship.mutate({ method: "pull_request", text: reopen ? undefined : { title, body } })}
        />
      </div>
      {!reopen && !options.pull_request_blocked && <PrText feature={feature} title={title} body={body} setTitle={setTitle} setBody={setBody} />}
      {ship.error && <Notice onDismiss={() => ship.reset()}>{ship.error.message}</Notice>}
    </>
  );
}

export function ShipPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const run = feature.last_run;
  const ready = !!run && !run.running && feature.files.length > 0;
  const options = useShipOptions(repo, feature.id, feature.updated_ms, ready && !(feature.shipped && !feature.shipped.stale));
  const pr = usePrStatus(repo, feature.id, feature.shipped?.url ?? null);

  if (!ready) {
    return (
      <div className={styles.empty}>
        <Icon name="branch" size={20} color="var(--tl-muted)" />
        <p>{run?.running ? "The agent is still working. You can ship when it finishes." : "Nothing to ship yet. Ship opens once the agent has changed something."}</p>
      </div>
    );
  }
  return (
    <div className={styles.panel}>
      <Shipped feature={feature} />
      <PrPanel repo={repo} feature={feature} status={pr.data} loading={pr.isFetching} error={pr.error} onRefresh={() => void pr.refetch()} />
      <Checklist items={checklist(feature, pr.data)} />
      {options.error && <Notice>{options.error.message}</Notice>}
      {options.data && <Options repo={repo} feature={feature} options={options.data} />}
      <Timeline repo={repo} id={feature.id} />
    </div>
  );
}
