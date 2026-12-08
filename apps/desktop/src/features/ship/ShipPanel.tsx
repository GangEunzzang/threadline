import type { FeatureView, ShipOptions } from "@threadline/api-client";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { useShip, useShipOptions } from "./api";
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
      <p className={styles.help}>If the agent changes the code again, QA and Ship open up again.</p>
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

function Options({ repo, feature, options }: { repo: string; feature: FeatureView; options: ShipOptions }) {
  const ship = useShip(repo, feature.id);
  const qa = feature.stages.find((s) => s.id === "qa");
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
        <dt>QA</dt>
        <dd className={qa?.status === "done" ? styles.ok : styles.warn}>{qa?.status === "done" ? qa.note : "Not checked yet"}</dd>
      </dl>
      {qa?.status !== "done" && <p className={styles.notice}>The checks haven’t passed and nobody has verified the changes. You can still ship.</p>}
      {feature.shipped?.stale && <p className={styles.notice}>You shipped an earlier version. Ship again to include the latest changes.</p>}
      <div className={styles.options}>
        <Option
          title="Merge on this machine"
          action={`Merge into ${options.target}`}
          body={`Commits the changes on ${options.branch} and merges them into ${options.target} in this repository. Nothing is pushed.`}
          blocked={options.merge_blocked}
          primary
          busy={busy && ship.variables === "merge"}
          onClick={() => ship.mutate("merge")}
        />
        <Option
          title="Open a pull request"
          action="Open pull request"
          body={`Commits and pushes ${options.branch} to origin, then opens a pull request against ${options.target} with the spec as its description.`}
          blocked={options.pull_request_blocked}
          primary={false}
          busy={busy && ship.variables === "pull_request"}
          onClick={() => ship.mutate("pull_request")}
        />
      </div>
      {ship.error && <Notice onDismiss={() => ship.reset()}>{ship.error.message}</Notice>}
    </>
  );
}

export function ShipPanel({ repo, feature }: { repo: string; feature: FeatureView }) {
  const run = feature.last_run;
  const ready = !!run && !run.running && feature.files.length > 0;
  const options = useShipOptions(repo, feature.id, feature.updated_ms, ready && !(feature.shipped && !feature.shipped.stale));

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
      {options.error && <Notice>{options.error.message}</Notice>}
      {options.data && <Options repo={repo} feature={feature} options={options.data} />}
    </div>
  );
}
