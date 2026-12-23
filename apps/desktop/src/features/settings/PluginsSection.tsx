import { useMutation, useQueryClient } from "@tanstack/react-query";
import { open } from "@tauri-apps/plugin-dialog";
import { call, type PluginView } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useState } from "react";
import { usePlugins } from "../../entities/plugin";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./Agents.module.css";
import settings from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

type Key =
  | "title" | "loading" | "none" | "add" | "example" | "help" | "off" | "starting" | "running" | "failed" | "toggle" | "remove" | "log" | "hideLog" | "open" | "commands" | "pick";

const text: Dict<Key> = {
  en: {
    title: "Plugins",
    loading: "Loading plugins…",
    none: "No plugins yet.",
    add: "Add a plugin…",
    example: "Add the example",
    help: "A plugin is a program Threadline starts. It talks to Threadline over the same connection the app uses, limited to the permissions it lists, and can add ⌘K commands and a sidebar panel. Add only plugins you trust: they run as you.",
    off: "Off",
    starting: "Starting…",
    running: "Running",
    failed: "Stopped",
    toggle: "Turn {name} on",
    remove: "Remove",
    log: "Show output",
    hideLog: "Hide output",
    open: "Open panel",
    commands: "⌘K: {list}",
    pick: "Choose the folder with threadline-plugin.json",
  },
  ko: {
    title: "플러그인",
    loading: "플러그인 불러오는 중…",
    none: "추가한 플러그인이 없어요.",
    add: "플러그인 추가…",
    example: "예제 추가",
    help: "플러그인은 Threadline이 실행하는 프로그램이에요. 앱과 같은 연결을 쓰지만 적어 둔 권한 안에서만 동작하고, ⌘K 명령과 사이드바 패널을 더할 수 있어요. 내 권한으로 실행되니 믿을 수 있는 플러그인만 추가해 주세요.",
    off: "꺼짐",
    starting: "시작 중…",
    running: "실행 중",
    failed: "멈춤",
    toggle: "{name} 켜기",
    remove: "삭제",
    log: "출력 보기",
    hideLog: "출력 숨기기",
    open: "패널 열기",
    commands: "⌘K: {list}",
    pick: "threadline-plugin.json이 있는 폴더 선택",
  },
};

function PluginRow({ p }: { p: PluginView }) {
  const t = useT(text);
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const [log, setLog] = useState(false);
  const enable = useMutation({ mutationFn: (enabled: boolean) => call("plugins.enable", { id: p.manifest.id, enabled }), onSettled: () => void client.invalidateQueries({ queryKey: keys.plugins }) });
  const remove = useMutation({ mutationFn: () => call("plugins.remove", { id: p.manifest.id }), onSettled: () => void client.invalidateQueries({ queryKey: keys.plugins }) });
  const state = !p.enabled ? t("off") : p.state === "running" ? t("running") : p.state === "failed" ? t("failed") : t("starting");
  return (
    <div className={styles.plugin}>
      <div className={styles.pluginHead}>
        <span className={styles.pluginText}>
          <span className={settings.rowTitle}>
            {p.manifest.name}
            {p.manifest.version && <span className={settings.rowMeta}> {p.manifest.version}</span>}
          </span>
          {p.manifest.description && <span className={settings.rowMetaWrap}>{p.manifest.description}</span>}
        </span>
        <Badge tone={!p.enabled ? "neutral" : p.state === "running" ? "ok" : p.state === "failed" ? "bad" : "accent"}>{state}</Badge>
        {p.enabled && p.panel && (
          <Button kind="ghost" onClick={() => go({ name: "plugin", id: p.manifest.id })}>
            {t("open")}
          </Button>
        )}
        <Button kind="ghost" onClick={() => remove.mutate()} disabled={remove.isPending}>
          {t("remove")}
        </Button>
        <button role="switch" aria-checked={p.enabled} aria-label={t("toggle", { name: p.manifest.name })} className={p.enabled ? settings.switchOn : settings.switch} onClick={() => enable.mutate(!p.enabled)} disabled={enable.isPending} />
      </div>
      <span className={styles.perms}>
        {p.permission_labels.map((l) => (
          <span key={l} className={styles.perm}>
            {l}
          </span>
        ))}
      </span>
      {p.manifest.commands.length > 0 && <span className={settings.rowMeta}>{t("commands", { list: p.manifest.commands.map((c) => c.title).join(", ") })}</span>}
      {p.enabled && p.error && <span className={`${settings.rowMetaWrap} ${styles.stateBad}`}>{p.error}</span>}
      {(enable.error || remove.error) && <Notice onDismiss={() => (enable.reset(), remove.reset())}>{(enable.error ?? remove.error)?.message ?? ""}</Notice>}
      {p.log && (
        <button className={styles.textLink} aria-expanded={log} onClick={() => setLog(!log)}>
          {log ? t("hideLog") : t("log")}
        </button>
      )}
      {log && <pre className={styles.log}>{p.log}</pre>}
    </div>
  );
}

export function PluginsSection() {
  const t = useT(text);
  const client = useQueryClient();
  const list = usePlugins();
  const added = () => void client.invalidateQueries({ queryKey: keys.plugins });
  const add = useMutation({
    mutationFn: async () => {
      const folder = await open({ directory: true, multiple: false, title: t("pick") });
      if (typeof folder !== "string") return null;
      return call("plugins.add", { folder });
    },
    onSuccess: added,
  });
  const example = useMutation({ mutationFn: () => call("plugins.add_example"), onSuccess: added });
  const hasExample = (list.data ?? []).some((p) => p.manifest.id === "feature-pulse");
  return (
    <section className={settings.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {(list.error || add.error || example.error) && <Notice onDismiss={() => (add.reset(), example.reset())}>{(list.error ?? add.error ?? example.error)?.message ?? ""}</Notice>}
      <div className={settings.card}>
        {list.isPending && <p className={settings.none}>{t("loading")}</p>}
        {list.data?.length === 0 && <p className={settings.none}>{t("none")}</p>}
        {list.data?.map((p) => <PluginRow key={p.manifest.id} p={p} />)}
        <div className={styles.pluginFoot}>
          <Button onClick={() => add.mutate()} disabled={add.isPending}>
            {t("add")}
          </Button>
          {!hasExample && (
            <Button kind="ghost" onClick={() => example.mutate()} disabled={example.isPending}>
              {t("example")}
            </Button>
          )}
        </div>
      </div>
      <p className={settings.help}>{t("help")}</p>
    </section>
  );
}
