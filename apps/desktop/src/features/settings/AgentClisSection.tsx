import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type AgentCliView, type AgentSpec, type AgentUpdate, type AgentUpdateRun } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { ago } from "../../shared/time";
import { AddAgentForm } from "./AddAgentForm";
import styles from "./Agents.module.css";
import settings from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";
import { Path } from "../../shared/ui";

type Key =
  | "title" | "checked" | "checking" | "checkNow" | "loading" | "none" | "out" | "upToDate" | "unknown" | "update" | "updating" | "updated" | "updateFailed"
  | "generic" | "custom" | "edit" | "remove" | "reset" | "addAnother" | "customCommand" | "install" | "installHelp" | "docs" | "checkAgain" | "notFound" | "help" | "output";

const text: Dict<Key> = {
  en: {
    title: "Agent CLIs",
    checked: "Checked {when}",
    checking: "Checking for updates…",
    checkNow: "Check now",
    loading: "Looking for agents…",
    none: "No agent CLI found on this Mac yet.",
    out: "{version} is out",
    upToDate: "Up to date",
    unknown: "Can’t check",
    update: "Update",
    updating: "Updating…",
    updated: "{label} is now {version}.",
    updateFailed: "{label} didn’t update.",
    generic: "Generic driver",
    custom: "Added",
    edit: "Edit",
    remove: "Remove",
    reset: "Reset",
    addAnother: "Add another agent",
    customCommand: "Custom command…",
    install: "Install {label}",
    installHelp: "Run this in a terminal, then check again.",
    docs: "Docs",
    checkAgain: "Check again",
    notFound: "{command} isn’t on this Mac.",
    help: "The generic driver runs any CLI in the feature folder. Threadline reads its output as a chat; you get preview, diff and review as usual.",
    output: "Output",
  },
  ko: {
    title: "에이전트 CLI",
    checked: "{when} 확인",
    checking: "업데이트 확인 중…",
    checkNow: "지금 확인",
    loading: "에이전트 찾는 중…",
    none: "이 Mac에서 찾은 에이전트 CLI가 없어요.",
    out: "{version} 출시",
    upToDate: "최신",
    unknown: "확인 불가",
    update: "업데이트",
    updating: "업데이트 중…",
    updated: "{label} {version}(으)로 업데이트 완료",
    updateFailed: "{label} 업데이트 실패",
    generic: "범용 드라이버",
    custom: "추가함",
    edit: "편집",
    remove: "삭제",
    reset: "기본값으로",
    addAnother: "다른 에이전트 추가",
    customCommand: "직접 명령 입력…",
    install: "{label} 설치",
    installHelp: "터미널에서 실행한 뒤 다시 확인해 주세요.",
    docs: "문서",
    checkAgain: "다시 확인",
    notFound: "이 Mac에 {command} 없음",
    help: "범용 드라이버는 어떤 CLI든 기능 폴더에서 실행해요. 출력은 대화에 보이고 미리보기, 변경 비교, 리뷰는 그대로 쓸 수 있어요.",
    output: "출력",
  },
};

function UpdateState({ u, onUpdate, busy }: { u: AgentUpdate | undefined; onUpdate: () => void; busy: boolean }) {
  const t = useT(text);
  if (!u) return null;
  if (u.outdated)
    return (
      <span className={styles.updateCell}>
        <span className={styles.out}>{t("out", { version: u.latest ?? "" })}</span>
        {u.command && (
          <Button onClick={onUpdate} disabled={busy} title={u.command}>
            {busy ? t("updating") : t("update")}
          </Button>
        )}
      </span>
    );
  if (u.latest) return <span className={styles.ok}>{t("upToDate")}</span>;
  return (
    <span className={styles.muted} title={u.error ?? undefined}>
      {t("unknown")}
    </span>
  );
}

export function AgentClisSection({ repo }: { repo?: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const clis = useQuery({ queryKey: keys.agentClis, queryFn: () => call("agents.clis"), staleTime: 60_000 });
  const updates = useQuery({ queryKey: keys.agentUpdates, queryFn: () => call("agents.updates", {}), staleTime: 10 * 60_000 });
  const [form, setForm] = useState<{ base: AgentSpec | null; editing: string | null } | null>(null);
  const [picked, setPicked] = useState<string | null>(null);
  const [result, setResult] = useState<{ agent: string; run: AgentUpdateRun } | null>(null);
  const refresh = useMutation({ mutationFn: () => call("agents.updates", { refresh: true }), onSuccess: (list) => client.setQueryData(keys.agentUpdates, list) });
  const recheck = useMutation({
    mutationFn: () => call("agents.clis"),
    onSuccess: (list) => {
      client.setQueryData(keys.agentClis, list);
      void client.invalidateQueries({ queryKey: keys.agents });
    },
  });
  const update = useMutation({
    mutationFn: (agent: string) => call("agents.update", { agent }).then((run) => ({ agent, run })),
    onSuccess: (r) => {
      setResult(r);
      void client.invalidateQueries({ queryKey: keys.agentClis });
      void client.invalidateQueries({ queryKey: keys.agentUpdates });
      void client.invalidateQueries({ queryKey: keys.agents });
    },
  });
  const remove = useMutation({
    mutationFn: (agent: string) => call("agents.remove", { agent }),
    onSuccess: (list) => {
      client.setQueryData(keys.agentClis, list);
      void client.invalidateQueries({ queryKey: keys.agents });
    },
  });

  const list = clis.data ?? [];
  const installed = list.filter((a) => a.installed);
  const missing = list.filter((a) => !a.installed);
  const chosen = missing.find((a) => a.agent === picked) ?? null;
  const checkedMs = Math.max(0, ...(updates.data ?? []).map((u) => u.checked_ms));
  const label = (agent: string) => list.find((a) => a.agent === agent)?.label ?? agent;
  const error = clis.error ?? updates.error ?? update.error ?? remove.error ?? recheck.error;

  const row = (a: AgentCliView) => (
    <div key={a.agent} className={settings.row}>
      <span className={settings.rowText}>
        <span className={styles.rowTitle}>
          {a.label}
          {a.origin !== "native" && <Badge>{a.origin === "custom" ? t("custom") : t("generic")}</Badge>}
        </span>
        <span className={styles.where}>
          {a.version && <span className={settings.rowMeta}>{a.version}</span>}
          {a.path && <Path value={a.path} />}
        </span>
      </span>
      <UpdateState u={updates.data?.find((u) => u.agent === a.agent)} busy={update.isPending && update.variables === a.agent} onUpdate={() => update.mutate(a.agent)} />
      {a.spec && (
        <Button kind="ghost" onClick={() => setForm({ base: a.spec, editing: a.agent })}>
          {t("edit")}
        </Button>
      )}
      {a.origin === "custom" && (
        <Button kind="ghost" onClick={() => remove.mutate(a.agent)} disabled={remove.isPending}>
          {a.changes_preset ? t("reset") : t("remove")}
        </Button>
      )}
    </div>
  );

  return (
    <section className={settings.section}>
      <SectionTitle
        aside={
          <span className={styles.headRight}>
            {!(updates.isFetching || refresh.isPending) && checkedMs > 0 && <span className={settings.rowMeta}>{t("checked", { when: ago(checkedMs) })}</span>}
            <Button onClick={() => refresh.mutate()} disabled={refresh.isPending || updates.isFetching}>
              {updates.isFetching || refresh.isPending ? t("checking") : t("checkNow")}
            </Button>
          </span>
        }
      >
        {t("title")}
      </SectionTitle>
      {error && <Notice onDismiss={() => (update.reset(), remove.reset(), recheck.reset())}>{error.message}</Notice>}
      {result && (
        <Notice tone={result.run.ok ? "info" : "error"} onDismiss={() => setResult(null)}>
          {result.run.ok ? t("updated", { label: label(result.agent), version: result.run.version ?? "" }) : `${t("updateFailed", { label: label(result.agent) })} ${result.run.output.split("\n").slice(-3).join(" ")}`}
        </Notice>
      )}
      <div className={settings.card}>
        {clis.isPending && <p className={settings.none}>{t("loading")}</p>}
        {clis.data && installed.length === 0 && <p className={settings.none}>{t("none")}</p>}
        {installed.map(row)}
        <div className={styles.addRow}>
          <span className={styles.addTitle}>{t("addAnother")}</span>
          <span className={styles.chips}>
            {missing.map((a) => (
              <button key={a.agent} className={picked === a.agent ? styles.chipOn : styles.chip} aria-expanded={picked === a.agent} onClick={() => setPicked(picked === a.agent ? null : a.agent)}>
                {a.label}
              </button>
            ))}
            <button className={styles.chip} onClick={() => setForm({ base: null, editing: null })}>
              {t("customCommand")}
            </button>
          </span>
        </div>
        {chosen && (
          <div className={styles.install}>
            <span className={styles.installTitle}>{t("install", { label: chosen.label })}</span>
            <span className={settings.rowMeta}>{t("notFound", { command: chosen.command })}</span>
            {chosen.install && (
              <code className={styles.command} data-selectable>
                {chosen.install}
              </code>
            )}
            <span className={settings.help}>{[t("installHelp"), chosen.setup_note].filter(Boolean).join(" ")}</span>
            <span className={styles.installActions}>
              <Button onClick={() => recheck.mutate()} disabled={recheck.isPending}>
                {t("checkAgain")}
              </Button>
              {chosen.spec && (
                <Button kind="ghost" onClick={() => setForm({ base: chosen.spec, editing: chosen.agent })}>
                  {t("edit")}
                </Button>
              )}
              {chosen.docs && (
                <Button kind="ghost" onClick={() => void openUrl(chosen.docs ?? "")}>
                  {t("docs")}
                </Button>
              )}
            </span>
          </div>
        )}
        {form && <AddAgentForm key={form.editing ?? "new"} base={form.base} editing={form.editing} repo={repo} onDone={() => setForm(null)} />}
      </div>
      <p className={settings.help}>{t("help")}</p>
    </section>
  );
}
