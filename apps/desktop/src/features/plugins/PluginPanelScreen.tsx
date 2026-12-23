import { useMutation, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { usePlugins, useRunPluginCommand } from "../../entities/plugin";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { PanelNodes } from "./PanelNodes";
import styles from "./Plugins.module.css";

const text: Dict<"plugins" | "loading" | "missing" | "off" | "turnOn" | "starting" | "failed" | "empty" | "updated" | "settings" | "restart"> = {
  en: {
    plugins: "Plugins",
    loading: "Loading…",
    missing: "This plugin was removed.",
    off: "This plugin is off.",
    turnOn: "Turn it on in Settings",
    starting: "Starting…",
    failed: "The plugin stopped: {error}",
    empty: "Nothing here yet.",
    updated: "Updated {when}",
    settings: "Plugin settings",
    restart: "Start again",
  },
  ko: {
    plugins: "플러그인",
    loading: "불러오는 중…",
    missing: "삭제된 플러그인",
    off: "꺼진 플러그인",
    turnOn: "설정에서 켜기",
    starting: "시작하는 중…",
    failed: "플러그인 멈춤: {error}",
    empty: "아직 내용 없음",
    updated: "{when} 업데이트",
    settings: "플러그인 설정",
    restart: "다시 시작",
  },
};

export function PluginPanelScreen({ repo, id }: { repo: RepoInfo; id: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const list = usePlugins();
  const run = useRunPluginCommand();
  const client = useQueryClient();
  const restart = useMutation({ mutationFn: () => call("plugins.enable", { id, enabled: true }), onSettled: () => void client.invalidateQueries({ queryKey: keys.plugins }) });
  const plugin = list.data?.find((p) => p.manifest.id === id);
  const panel = plugin?.panel;
  const settings = <Button kind="ghost" onClick={() => go({ name: "settings", at: "agent-tools" })}>{t("settings")}</Button>;

  return (
    <>
      <ScreenHeader crumbs={[{ label: t("plugins") }, { label: panel?.title ?? plugin?.manifest.name ?? id }]} right={settings} />
      <div className={styles.page}>
        <div className={styles.panelCard}>
          {list.isPending && <p className={styles.textMuted}>{t("loading")}</p>}
          {list.error && <Notice>{list.error.message}</Notice>}
          {list.data && !plugin && <p className={styles.textMuted}>{t("missing")}</p>}
          {plugin && !plugin.enabled && (
            <div className={styles.offState}>
              <p className={styles.textMuted}>{t("off")}</p>
              <Button onClick={() => go({ name: "settings", at: "agent-tools" })}>{t("turnOn")}</Button>
            </div>
          )}
          {plugin?.enabled && plugin.state === "failed" && (
            <>
              <Notice>{t("failed", { error: plugin.error ?? "" })}</Notice>
              <div>
                <Button onClick={() => restart.mutate()} disabled={restart.isPending}>
                  {t("restart")}
                </Button>
              </div>
            </>
          )}
          {plugin?.enabled && plugin.state === "starting" && <p className={styles.textMuted}>{t("starting")}</p>}
          {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
          {plugin?.enabled && panel && panel.nodes.length === 0 && plugin.state === "running" && <p className={styles.textMuted}>{t("empty")}</p>}
          {plugin?.enabled && panel && panel.nodes.length > 0 && (
            <PanelNodes nodes={panel.nodes} busy={run.isPending} onCommand={(command) => run.mutate({ id, command, repo: repo.path })} />
          )}
          {plugin?.enabled && panel?.updated_ms != null && <p className={styles.updated}>{t("updated", { when: ago(panel.updated_ms) })}</p>}
        </div>
      </div>
    </>
  );
}
