import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type MapScreen as Screen, type MapScreenView, type MapView, type ReadyGoal, type RepairState } from "@threadline/api-client";
import { Badge, Button, type Tone } from "@threadline/ui";
import { ScreenUses } from "../../entities/api-links";
import { ScreenFeatures } from "../../entities/map";
import { RunsPanel } from "../../entities/run";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { canUpdateJourney, causeLabel, shownRepair } from "./living";
import { useRunViewer } from "./runViewerStore";
import { mapText } from "./mapText";
import styles from "./Map.module.css";

export type DetailTab = "journeys" | "runs";
const repairTone: Record<RepairState, Tone> = { building: "accent", checking: "accent", passed: "ok", failed: "bad" };

/** A screen's actions on the map: run it, keep or remove a gone route, update a broken journey. */
export function useScreenActions(repo: string, screen: string, onRan: () => void) {
  const client = useQueryClient();
  const done = (v: MapView) => client.setQueryData(["map", repo], v);
  const run = useMutation({
    mutationFn: () => call("map.run", { repo, screen }),
    onSuccess: (v) => {
      done(v);
      void client.invalidateQueries({ queryKey: ["mapRuns", repo, screen] });
      onRan();
    },
  });
  const resolve = useMutation({ mutationFn: (remove: boolean) => call("map.resolve_removed", { repo, screen, remove }), onSuccess: done });
  const repair = useMutation({ mutationFn: () => call("map.update_journey", { repo, screen }), onSuccess: done });
  return { run, resolve, repair };
}

type Actions = ReturnType<typeof useScreenActions>;

/** Keep / Remove, Update journey and the repair pill: what a screen's state asks of you. */
export function StateActions({ view, actions }: { view?: MapScreenView; actions: Actions }) {
  const t = useT(mapText);
  const repair = shownRepair(view);
  return (
    <>
      {repair && <Badge tone={repairTone[repair.state]}>{t(`pill_${repair.state}`)}</Badge>}
      {view?.mark === "removed" && (
        <>
          <Button kind="ghost" disabled={actions.resolve.isPending} onClick={() => actions.resolve.mutate(false)}>
            {t("keepScreen")}
          </Button>
          <Button kind="ghost" disabled={actions.resolve.isPending} onClick={() => actions.resolve.mutate(true)}>
            {t("removeScreen")}
          </Button>
        </>
      )}
      {canUpdateJourney(view) && !view?.running && (
        <Button kind="ghost" disabled={actions.repair.isPending} onClick={() => actions.repair.mutate()}>
          {actions.repair.isPending ? t("updating") : t("updateJourney")}
        </Button>
      )}
    </>
  );
}

/** Run, or Watch while a run goes. */
export function RunAction({ screen, view, actions, onWatch, gate }: { screen: Screen; view?: MapScreenView; actions: Actions; onWatch: () => void; gate: (goal: ReadyGoal, go: () => void) => void }) {
  const t = useT(mapText);
  const runnable = screen.journeys.some((j) => j.command?.trim());
  if (view?.running || view?.health === "running")
    return (
      <Button kind="ghost" onClick={onWatch}>
        {t("watch")}
      </Button>
    );
  if (!runnable || view?.mark === "removed") return null;
  return (
    <Button kind="ghost" disabled={actions.run.isPending} onClick={() => gate({ kind: "screen", screen: screen.id }, () => actions.run.mutate())}>
      {t("run")}
    </Button>
  );
}

export function ActionErrors({ actions }: { actions: Actions }) {
  const { run, resolve, repair } = actions;
  return (
    <>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {repair.error && <Notice onDismiss={() => repair.reset()}>{repair.error.message}</Notice>}
      {resolve.error && <Notice onDismiss={() => resolve.reset()}>{resolve.error.message}</Notice>}
    </>
  );
}

/** A screen's journeys, runs, what changed it and the features that touched it. */
export function ScreenDetail({ repo, screen, view, tab, onTab, onWatch, onRunAgain }: { repo: string; screen: Screen; view?: MapScreenView; tab: DetailTab; onTab: (t: DetailTab) => void; onWatch: (run: string) => void; onRunAgain: () => void }) {
  const t = useT(mapText);
  const go = useRoute((s) => s.go);
  const viewing = useRunViewer((s) => s.screen);
  const repair = shownRepair(view);
  const stale = view?.out_of_date ?? [];
  return (
    <div className={styles.detail}>
      {view?.mark === "removed" && <p className={styles.help}>{t("goneBody")}</p>}
      {repair && (
        <p className={styles.repair} role="status">
          {(repair.state === "building" || repair.state === "checking") && <span className={styles.spin} aria-hidden />}
          <button className={styles.link} onClick={() => go({ name: "feature", id: repair.feature })}>
            {t(`repair_${repair.state}`, { feature: repair.feature })}
          </button>
        </p>
      )}
      <div className={styles.tabs} role="tablist">
        <button role="tab" aria-selected={tab === "journeys"} className={styles.tab} onClick={() => onTab("journeys")}>
          {t("journeysTab")}
        </button>
        <button role="tab" aria-selected={tab === "runs"} className={styles.tab} onClick={() => onTab("runs")}>
          {t("runsTab")}
        </button>
      </div>
      {tab === "runs" && <RunsPanel repo={repo} screen={screen.id} onSent={(id: FeatureId) => go({ name: "feature", id })} onWatch={onWatch} onRunAgain={onRunAgain} blockers={viewing !== screen.id} />}
      {tab === "journeys" && screen.journeys.length === 0 && <p className={styles.help}>{t("noJourneys")}</p>}
      {tab === "journeys" &&
        screen.journeys.map((j, i) => (
          <div key={i} className={styles.journey}>
            <span className={styles.journeyName}>{j.name}</span>
            {j.steps.length > 0 && (
              <ol className={styles.steps}>
                {j.steps.map((s, k) => (
                  <li key={k}>{s}</li>
                ))}
              </ol>
            )}
            <dl className={styles.facts}>
              {j.pass_when && (
                <>
                  <dt>{t("passWhen")}</dt>
                  <dd>{j.pass_when}</dd>
                </>
              )}
              {j.watch_out && (
                <>
                  <dt>{t("watchOut")}</dt>
                  <dd>{j.watch_out}</dd>
                </>
              )}
              {j.command && (
                <>
                  <dt>{t("checkedBy")}</dt>
                  <dd>
                    <code>{j.command}</code>
                  </dd>
                </>
              )}
            </dl>
          </div>
        ))}
      {tab === "journeys" && stale.length > 0 && (
        <div className={styles.changes}>
          <span className={styles.label}>{t("changedSince")}</span>
          {stale.map((c) =>
            c.feature ? (
              <button key={`${c.commit}-${c.feature}`} className={styles.link} onClick={() => c.feature && go({ name: "feature", id: c.feature })}>
                {causeLabel(c)}
              </button>
            ) : (
              <code key={c.commit ?? c.title} className={styles.cause}>
                {causeLabel(c)}
              </code>
            ),
          )}
        </div>
      )}
      {tab === "journeys" && <ScreenUses repo={repo} screen={screen.id} />}
      {tab === "journeys" && <ScreenFeatures repo={repo} screen={screen.id} changedBy={view?.changed_by ?? []} />}
      {tab === "journeys" && view?.last_run && (
        <details className={styles.output}>
          <summary>
            {t("lastRun")}
            <code>{view.last_run.command}</code> · {view.last_run.running ? t("running") : t("exit", { code: view.last_run.exit_code ?? "?" })}
          </summary>
          <pre data-selectable>{view.last_run.output.slice(-6000) || t("noOutput")}</pre>
        </details>
      )}
    </div>
  );
}
