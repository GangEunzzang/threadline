import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureMap, type Health, type MapScreen as Screen, type MapView, type RepoInfo, type MapScreenView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import styles from "./Map.module.css";

const HEALTH: Record<Health, string> = { passing: "Passing", failing: "Failing", running: "Running", changing: "Being changed", untested: "Not run yet" };

function ScreenRow({ repo, screen, view }: { repo: string; screen: Screen; view?: MapScreenView }) {
  const [open, setOpen] = useState(false);
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const run = useMutation({ mutationFn: () => call("map.run", { repo, screen: screen.id }), onSuccess: (v) => client.setQueryData(["map", repo], v) });
  const health = view?.health ?? "untested";
  const runnable = screen.journeys.some((j) => j.command?.trim());
  const active = view?.changed_by.filter((c) => !c.shipped) ?? [];
  return (
    <li className={styles.screen}>
      <div className={styles.screenRow}>
        <button className={styles.screenMain} aria-expanded={open} onClick={() => setOpen(!open)}>
          <span className={styles.chev} aria-hidden>
            <Icon name="chev" size={12} />
          </span>
          <span className={styles.screenText}>
            <span className={styles.screenName}>{screen.name}</span>
            <span className={styles.screenMeta}>
              <code>{screen.route}</code> · {screen.journeys.length} journey{screen.journeys.length === 1 ? "" : "s"}
              {active.length > 0 && ` · changed by ${active.map((c) => c.feature).join(", ")}`}
            </span>
          </span>
        </button>
        <span className={`${styles.health} ${styles[health]}`}>{HEALTH[health]}</span>
        {runnable && (
          <Button kind="ghost" disabled={health === "running" || run.isPending} onClick={() => run.mutate()}>
            Run
          </Button>
        )}
      </div>
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      {open && (
        <div className={styles.detail}>
          {screen.journeys.length === 0 && <p className={styles.help}>No journeys yet. Add them with Edit map: how to get there, the steps, when it passes and what to watch out for.</p>}
          {screen.journeys.map((j, i) => (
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
                    <dt>Pass when</dt>
                    <dd>{j.pass_when}</dd>
                  </>
                )}
                {j.watch_out && (
                  <>
                    <dt>Watch out</dt>
                    <dd>{j.watch_out}</dd>
                  </>
                )}
                {j.command && (
                  <>
                    <dt>Checked by</dt>
                    <dd>
                      <code>{j.command}</code>
                    </dd>
                  </>
                )}
              </dl>
            </div>
          ))}
          {(view?.changed_by.length ?? 0) > 0 && (
            <div className={styles.changes}>
              <span className={styles.label}>Features that changed this screen</span>
              {view?.changed_by.map((c) => (
                <button key={c.feature} className={styles.link} onClick={() => go({ name: "feature", id: c.feature })}>
                  {c.feature} · {c.title} {c.shipped ? "(shipped)" : "(in progress)"}
                </button>
              ))}
            </div>
          )}
          {view?.last_run && (
            <details className={styles.output}>
              <summary>
                Last run: <code>{view.last_run.command}</code> · {view.last_run.running ? "running" : `exit ${view.last_run.exit_code ?? "?"}`}
              </summary>
              <pre data-selectable>{view.last_run.output.slice(-6000) || "No output."}</pre>
            </details>
          )}
        </div>
      )}
    </li>
  );
}

function Editor({ repo, map, onDone }: { repo: string; map: FeatureMap; onDone: () => void }) {
  const client = useQueryClient();
  const [text, setText] = useState(() => JSON.stringify(map, null, 2));
  const [parseError, setParseError] = useState<string | null>(null);
  const save = useMutation({
    mutationFn: (m: FeatureMap) => call("map.save", { repo, map: m }),
    onSuccess: (v) => {
      client.setQueryData(["map", repo], v);
      onDone();
    },
  });
  return (
    <section className={styles.editor}>
      <p className={styles.help}>
        Edit <code>threadline/map.json</code>. Each screen has a name, route, the files that make it up, and journeys with steps, a pass condition, things to watch out for and an optional command.
      </p>
      <textarea className={styles.json} value={text} spellCheck={false} onChange={(e) => setText(e.target.value)} aria-label="Map as JSON" />
      {(parseError || save.error) && <Notice onDismiss={() => (setParseError(null), save.reset())}>{parseError ?? save.error?.message ?? ""}</Notice>}
      <span className={styles.editorActions}>
        <Button kind="ghost" onClick={onDone}>
          Cancel
        </Button>
        <Button
          kind="primary"
          disabled={save.isPending}
          onClick={() => {
            try {
              save.mutate(JSON.parse(text) as FeatureMap);
            } catch (e) {
              setParseError(`That isn’t valid JSON: ${(e as Error).message}`);
            }
          }}
        >
          Save map
        </Button>
      </span>
    </section>
  );
}

export function MapScreen({ repo }: { repo: RepoInfo }) {
  const client = useQueryClient();
  const map = useQuery({
    queryKey: ["map", repo.path],
    queryFn: () => call("map.get", { repo: repo.path }),
    refetchInterval: (q) => (q.state.data?.screens.some((s) => s.health === "running") ? 1000 : 15_000),
  });
  const [editing, setEditing] = useState<FeatureMap | null>(null);
  const draft = useMutation({ mutationFn: () => call("map.draft", { repo: repo.path }), onSuccess: (m) => setEditing(m) });
  const v: MapView | undefined = map.data;
  const all = v?.screens ?? [];
  const count = (h: Health) => all.filter((s) => s.health === h).length;

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Map" }]}
        right={
          v?.exists &&
          !editing && (
            <span className={styles.headActions}>
              <Button kind="ghost" onClick={() => draft.mutate()} disabled={draft.isPending}>
                Draft again from code
              </Button>
              <Button onClick={() => setEditing(v.map)}>Edit map</Button>
            </span>
          )
        }
      />
      <div className={styles.page}>
        {map.error && <Notice>{map.error.message}</Notice>}
        {draft.error && <Notice onDismiss={() => draft.reset()}>{draft.error.message}</Notice>}
        {editing ? (
          <Editor key={JSON.stringify(editing).length} repo={repo.path} map={editing} onDone={() => setEditing(null)} />
        ) : v && !v.exists ? (
          <div className={styles.empty}>
            <h1 className={styles.hero}>Map your app’s screens</h1>
            <p className={styles.help}>
              Threadline reads your routes and pages to list the screens, and your tests to suggest journeys for each. You review it, then it’s saved as <code>threadline/map.json</code> for the team. Each screen shows whether its journeys pass and which features changed it.
            </p>
            <Button kind="primary" onClick={() => draft.mutate()} disabled={draft.isPending}>
              {draft.isPending ? "Reading the code…" : "Draft the map from code"}
            </Button>
          </div>
        ) : (
          v && (
            <>
              <section>
                <h1 className={styles.hero}>
                  {all.length} screen{all.length === 1 ? "" : "s"}
                  {count("failing") > 0 && <span className={styles.failing}> · {count("failing")} failing</span>}
                </h1>
                <p className={styles.help}>
                  {count("passing")} passing · {count("changing")} being changed · {count("untested")} not run yet
                </p>
              </section>
              {v.map.areas.map((a) => (
                <section key={a.name} className={styles.area}>
                  <h2 className={styles.areaTitle}>{a.name}</h2>
                  <ul className={styles.card}>
                    {a.screens.map((s) => (
                      <ScreenRow key={s.id} repo={repo.path} screen={s} view={v.screens.find((x) => x.id === s.id)} />
                    ))}
                  </ul>
                </section>
              ))}
              {v.map.areas.length === 0 && (
                <div className={styles.empty}>
                  <p className={styles.help}>The map is empty.</p>
                  <Button onClick={() => void client.invalidateQueries({ queryKey: ["map", repo.path] })}>Reload</Button>
                </div>
              )}
            </>
          )
        )}
      </div>
    </>
  );
}
