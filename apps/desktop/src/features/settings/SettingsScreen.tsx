import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type WorktreeInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { muteKey, useNotifyPrefs } from "../../shared/notifyPrefs";
import { Notice } from "../../shared/Notice";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useSetupDialog } from "../../shared/setupDialog";
import { useTheme, type Theme } from "../../shared/theme";
import { relativeTime } from "../../shared/time";
import { Integrations } from "./Integrations";
import styles from "./Settings.module.css";

const ALLOW_KEY = "threadline.allowCommands";

function Toggle({ on, onChange, label }: { on: boolean; onChange: (v: boolean) => void; label: string }) {
  return <button role="switch" aria-checked={on} aria-label={label} className={on ? styles.switchOn : styles.switch} onClick={() => onChange(!on)} />;
}

function Folders({ repo }: { repo: RepoInfo }) {
  const client = useQueryClient();
  const key = ["worktrees", repo.path];
  const list = useQuery({ queryKey: key, queryFn: () => call("worktrees.list", { repo: repo.path }) });
  const keep = useMutation({ mutationFn: (w: WorktreeInfo) => call("worktrees.keep", { repo: repo.path, id: w.feature, keep: !w.kept }), onSuccess: () => void client.invalidateQueries({ queryKey: key }) });
  const remove = useMutation({
    mutationFn: async (ids: string[]) => {
      for (const id of ids) await call("worktrees.remove", { repo: repo.path, id });
    },
    onSuccess: () => void client.invalidateQueries({ queryKey: key }),
  });
  const present = (list.data ?? []).filter((w) => w.exists);
  const removable = present.filter((w) => w.shipped && !w.kept && !w.running);
  return (
    <section className={styles.section}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>Feature folders · {repo.name}</h2>
        {removable.length > 0 && (
          <Button onClick={() => remove.mutate(removable.map((w) => w.feature))} disabled={remove.isPending}>
            Remove {removable.length} shipped
          </Button>
        )}
      </div>
      <p className={styles.help}>Each feature works in its own folder. Removing one keeps its branch and history; the folder comes back when the agent runs again.</p>
      {(remove.error || keep.error) && <Notice onDismiss={() => (remove.reset(), keep.reset())}>{(remove.error ?? keep.error)?.message ?? ""}</Notice>}
      <div className={styles.card}>
        {present.length === 0 && <p className={styles.none}>No feature folders right now.</p>}
        {present.map((w) => (
          <div key={w.feature} className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>
                {w.feature} · {w.title}
              </span>
              <span className={styles.rowMeta}>
                {w.running ? "In use" : w.shipped ? "Shipped" : "In progress"} · {w.branch} · {relativeTime(w.updated_ms)}
              </span>
            </span>
            <label className={styles.inline}>
              Keep
              <Toggle on={w.kept} onChange={() => keep.mutate(w)} label={`Keep the folder for ${w.feature}`} />
            </label>
            <Button kind="ghost" disabled={w.kept || w.running || remove.isPending} onClick={() => remove.mutate([w.feature])}>
              Remove
            </Button>
          </div>
        ))}
      </div>
    </section>
  );
}

export function SettingsScreen({ repo }: { repo: RepoInfo }) {
  const theme = useTheme((s) => s.theme);
  const setTheme = useTheme((s) => s.setTheme);
  const prefs = useNotifyPrefs();
  const openSetup = useSetupDialog((s) => s.setOpen);
  const features = useQuery({ queryKey: ["features", repo.path], queryFn: () => call("features.list", { repo: repo.path }) });
  const mutedHere = (features.data ?? []).filter((f) => prefs.muted.includes(muteKey(repo.path, f.id)));
  const allow = localStorage.getItem(ALLOW_KEY) !== "false";

  return (
    <>
      <ScreenHeader crumbs={[{ label: "Settings" }]} />
      <div className={styles.page}>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>Appearance</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowTitle}>Theme</span>
              <span className={styles.segment} role="radiogroup" aria-label="Theme">
                {(["system", "light", "dark"] as Theme[]).map((t) => (
                  <button key={t} role="radio" aria-checked={theme === t} className={theme === t ? styles.segOn : styles.seg} onClick={() => setTheme(t)}>
                    {t === "system" ? "Match the system" : t === "light" ? "Light" : "Dark"}
                  </button>
                ))}
              </span>
            </div>
          </div>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>Notifications</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>Notify me when I’m in another app</span>
                <span className={styles.rowMeta}>When an agent finishes, designs are ready, checks finish or a feature ships.</span>
              </span>
              <Toggle on={prefs.enabled} onChange={(v) => prefs.update({ enabled: v })} label="Notifications" />
            </div>
            <div className={styles.row}>
              <span className={styles.rowTitle}>Play a sound</span>
              <Toggle on={prefs.sound} onChange={(v) => prefs.update({ sound: v })} label="Notification sound" />
            </div>
            {mutedHere.map((f) => (
              <div key={f.id} className={styles.row}>
                <span className={styles.rowText}>
                  <span className={styles.rowTitle}>
                    {f.id} · {f.title}
                  </span>
                  <span className={styles.rowMeta}>Muted</span>
                </span>
                <Button kind="ghost" onClick={() => prefs.toggleMute(muteKey(repo.path, f.id))}>
                  Unmute
                </Button>
              </div>
            ))}
          </div>
          <p className={styles.help}>Mute a single feature with Mute at the top of its screen.</p>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>Agents</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>New chats can run commands</span>
                <span className={styles.rowMeta}>Tests, builds and other commands in the feature’s folder. You can still switch it per message.</span>
              </span>
              <Toggle
                on={allow}
                onChange={(v) => {
                  localStorage.setItem(ALLOW_KEY, String(v));
                  void features.refetch();
                }}
                label="Allow commands by default"
              />
            </div>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>Default agent, checks, preview and folder setup</span>
                <span className={styles.rowMeta}>Saved for your team in threadline/config.json.</span>
              </span>
              <Button onClick={() => openSetup(true)}>Repository setup</Button>
            </div>
          </div>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>Privacy</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>Threadline sends no usage data</span>
                <span className={styles.rowMeta}>No analytics and no crash uploads. Your code, specs and chats stay on this Mac and in your repository.</span>
              </span>
            </div>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>Crash logs</span>
                <span className={styles.rowMeta} data-selectable>
                  Kept on this Mac in ~/Library/Application Support/dev.threadline/logs. Attach them to a bug report if you like.
                </span>
              </span>
            </div>
          </div>
        </section>
        <Integrations repo={repo} />
        <Folders repo={repo} />
      </div>
    </>
  );
}
