import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type BotActivity, type BotPending, type BotSettings, type BotsView, type FeatureId, type RepoInfo } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { BotCard } from "./BotCard";
import { text, type Key } from "./copy";
import { KINDS, LIMITS, NAME, outcomeTone, repoName, withBot } from "./model";
import styles from "./Bots.module.css";

export function BotsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const client = useQueryClient();
  const bots = useQuery({ queryKey: keys.bots, queryFn: () => call("bots.get") });
  const agents = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const known = useRoute((s) => s.repos);
  const save = useMutation({
    mutationFn: (settings: BotSettings) => call("bots.save", { settings }),
    onMutate: (settings) => {
      const prev = client.getQueryData<BotsView>(keys.bots);
      if (prev) client.setQueryData(keys.bots, { ...prev, settings });
      return prev;
    },
    onError: (_e, _s, prev) => prev && client.setQueryData(keys.bots, prev),
    onSuccess: (view) => client.setQueryData(keys.bots, view),
  });
  const view = bots.data;
  const settings = view?.settings;
  const set = (next: BotSettings) => save.mutate(next);
  const header = (
    <ScreenHeader
      crumbs={[{ label: t("settings"), to: { name: "settings" } }, { label: t("bots") }]}
      right={
        settings && (
          <label className={styles.inline}>
            {t("botsOn")}
            <button role="switch" aria-checked={settings.on} aria-label={t("botsOn")} className={settings.on ? styles.switchOn : styles.switch} onClick={() => set({ ...settings, on: !settings.on })} />
          </label>
        )
      }
    />
  );
  if (!view || !settings) {
    return (
      <>
        {header}
        <div className={styles.page}>
          {bots.error ? (
            <div className={styles.section}>
              <Notice>{t("loadFailed")}</Notice>
              <span>
                <Button onClick={() => void bots.refetch()}>{t("retry")}</Button>
              </span>
            </div>
          ) : (
            <p className={styles.none} role="status">
              {t("loading")}
            </p>
          )}
        </div>
      </>
    );
  }
  const repos = [repo.path, ...known.map((r) => r.path).filter((p) => p !== repo.path)];
  const installed = (agents.data ?? []).filter((a) => a.installed);
  return (
    <>
      {header}
      <div className={styles.page}>
        <p className={styles.intro}>{t("intro")}</p>
        {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
        {view.pending.length > 0 && <Pending items={view.pending} />}
        <section className={styles.section}>
          <div className={styles.sectionHead}>
            <h2 className={styles.sectionTitle}>{t("list")}</h2>
            {view.following > 0 && <span className={styles.rowMeta}>{t("following", { n: view.following })}</span>}
          </div>
          <div className={styles.card}>
            {KINDS.map((kind) => {
              const bot = settings.bots.find((b) => b.kind === kind);
              if (!bot) return null;
              return (
                <BotCard
                  key={kind}
                  bot={bot}
                  health={view.health.find((h) => h.kind === kind)}
                  manifest={view.manifest}
                  repos={repos}
                  current={repo.path}
                  busy={save.isPending}
                  onChange={(b) => set(withBot(settings, kind, () => b))}
                />
              );
            })}
          </div>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("rules")}</h2>
          <div className={styles.card}>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("askFirst")}</span>
                <span className={styles.rowMeta}>{t("askFirstHelp")}</span>
              </span>
              <button role="switch" aria-checked={settings.ask_first} aria-label={t("askFirst")} className={settings.ask_first ? styles.switchOn : styles.switch} onClick={() => set({ ...settings, ask_first: !settings.ask_first })} />
            </div>
            <div className={styles.row}>
              <span className={styles.rowTitle}>{t("agent")}</span>
              <select className={styles.select} aria-label={t("agent")} value={settings.agent ?? ""} onChange={(e) => set({ ...settings, agent: e.target.value || null })}>
                <option value="">{t("repoDefault")}</option>
                {installed.map((a) => (
                  <option key={a.agent} value={a.agent}>
                    {a.label}
                  </option>
                ))}
              </select>
            </div>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("limit")}</span>
                <span className={styles.rowMeta}>{t("limitHelp")}</span>
              </span>
              <span className={styles.segment} role="radiogroup" aria-label={t("limit")}>
                {LIMITS.map((n) => (
                  <button key={n} role="radio" aria-checked={settings.limit === n} className={settings.limit === n ? styles.segOn : styles.seg} onClick={() => set({ ...settings, limit: n })}>
                    {t("atOnce", { n })}
                  </button>
                ))}
              </span>
            </div>
          </div>
        </section>
        <section className={styles.section}>
          <h2 className={styles.sectionTitle}>{t("activity")}</h2>
          <div className={styles.card}>
            {view.activity.length === 0 && <p className={styles.none}>{t("noActivity")}</p>}
            {view.activity.map((a, i) => (
              <ActivityRow key={`${a.at_ms}-${i}`} item={a} repo={repo.path} />
            ))}
          </div>
        </section>
      </div>
    </>
  );
}

function Pending({ items }: { items: BotPending[] }) {
  const t = useT(text);
  const client = useQueryClient();
  const decide = useMutation({
    mutationFn: ({ id, start }: { id: string; start: boolean }) => call("bots.decide", { id, start }),
    onSuccess: (view) => client.setQueryData(keys.bots, view),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.bots }),
  });
  return (
    <section className={styles.section}>
      <div className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{t("waiting")}</h2>
        <span className={styles.rowMeta}>{t("waitingHelp")}</span>
      </div>
      {decide.error && <Notice onDismiss={() => decide.reset()}>{decide.error.message}</Notice>}
      <div className={styles.card}>
        {items.map((p) => (
          <div key={p.id} className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowMeta}>
                {NAME[p.inbound.place.kind]} · {t("askedIn", { who: p.inbound.who.name || p.inbound.who.id, place: p.inbound.place.label })} · {repoName(p.repo)} · {relativeTime(p.at_ms)}
              </span>
              <span className={styles.quote}>{p.inbound.topic ? `${p.inbound.topic.key} ${p.inbound.topic.title}${p.inbound.text ? ` · ${p.inbound.text}` : ""}` : p.inbound.text}</span>
            </span>
            <span className={styles.actions}>
              <Button kind="ghost" disabled={decide.isPending} onClick={() => decide.mutate({ id: p.id, start: false })}>
                {t("decline")}
              </Button>
              <Button kind="primary" disabled={decide.isPending} onClick={() => decide.mutate({ id: p.id, start: true })}>
                {t("start")}
              </Button>
            </span>
          </div>
        ))}
      </div>
    </section>
  );
}

function ActivityRow({ item, repo }: { item: BotActivity; repo: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const feature: FeatureId | null = item.feature && item.repo === repo ? item.feature : null;
  const url = item.url;
  return (
    <div className={styles.activity}>
      <span className={styles.activityText}>
        <span className={styles.activityHead}>
          <span>
            {NAME[item.kind]} · {t("askedIn", { who: item.who, place: item.place })}
            {item.feature ? ` · ${item.feature}` : ""}
          </span>
          <Badge tone={outcomeTone(item.outcome)}>{t(`o_${item.outcome}` as Key)}</Badge>
        </span>
        {item.text && <span className={styles.quote}>{item.text}</span>}
        {item.note && <span className={styles.note}>{item.note}</span>}
        {(feature || url) && (
          <span className={styles.links}>
            {feature && (
              <button className={styles.textLink} onClick={() => go({ name: "feature", id: feature })}>
                {t("openFeature", { id: feature })}
              </button>
            )}
            {url && (
              <button className={styles.textLink} onClick={() => void openUrl(url)}>
                {t("openThread", { name: NAME[item.kind] })}
              </button>
            )}
          </span>
        )}
      </span>
      <span className={styles.time}>{relativeTime(item.at_ms)}</span>
    </div>
  );
}
