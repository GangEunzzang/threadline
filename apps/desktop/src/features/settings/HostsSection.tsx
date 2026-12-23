import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type HostTest, type HostView } from "@threadline/api-client";
import { Badge, Button, type Tone } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { hostTone, remoteKey, useHosts } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  | "title" | "help" | "add" | "address" | "addressHelp" | "test" | "testing" | "adding" | "cancel" | "none" | "found" | "noAgents"
  | "connected" | "connecting" | "installing" | "reconnecting" | "offline" | "failed" | "connect" | "disconnect" | "remove" | "open"
  | "openTitle" | "path" | "pathHelp" | "openRepo" | "recent" | "agents" | "unsupported" | "fromConfig" | "attempt" | "service"
> = {
  en: {
    title: "Remote hosts",
    help: "Run agents, terminals and checks on another machine over SSH. Threadline installs a small helper on the host the first time.",
    add: "Add host",
    address: "SSH address",
    addressHelp: "A host from ~/.ssh/config, or user@host. Uses your SSH keys and agent.",
    test: "Test",
    testing: "Testing…",
    adding: "Adding…",
    cancel: "Cancel",
    none: "No hosts yet.",
    found: "Agents found on the host",
    noAgents: "No agents found on the host. Install Claude Code or Codex there.",
    connected: "Connected",
    connecting: "Connecting",
    installing: "Installing helper",
    reconnecting: "Reconnecting",
    offline: "Disconnected",
    failed: "Can't connect",
    connect: "Connect",
    disconnect: "Disconnect",
    remove: "Remove",
    open: "Open repository…",
    openTitle: "Open a repository on {host}",
    path: "Folder on the host",
    pathHelp: "The repository's full path, for example /home/me/code/api.",
    openRepo: "Open",
    recent: "Opened on this host",
    agents: "Agents",
    unsupported: "This build can't run its helper on {platform}.",
    fromConfig: "From ~/.ssh/config",
    attempt: "try {n}",
    service: "Helper {version}",
  },
  ko: {
    title: "원격 호스트",
    help: "SSH로 다른 컴퓨터에서 에이전트·터미널·점검을 실행해요. 처음 연결할 때 호스트에 작은 도우미를 설치해요.",
    add: "호스트 추가",
    address: "SSH 주소",
    addressHelp: "~/.ssh/config의 호스트 또는 user@host. SSH 키와 에이전트를 그대로 써요.",
    test: "테스트",
    testing: "테스트 중…",
    adding: "추가 중…",
    cancel: "취소",
    none: "추가한 호스트가 없어요.",
    found: "호스트에서 찾은 에이전트",
    noAgents: "호스트에 에이전트가 없어요. Claude Code나 Codex를 설치해 주세요.",
    connected: "연결됨",
    connecting: "연결 중",
    installing: "도우미 설치 중",
    reconnecting: "다시 연결 중",
    offline: "연결 끊김",
    failed: "연결 실패",
    connect: "연결",
    disconnect: "연결 끊기",
    remove: "삭제",
    open: "저장소 열기…",
    openTitle: "{host}의 저장소 열기",
    path: "호스트의 폴더",
    pathHelp: "저장소 전체 경로. 예: /home/me/code/api",
    openRepo: "열기",
    recent: "이 호스트에서 연 저장소",
    agents: "에이전트",
    unsupported: "이 빌드는 {platform}에서 도우미를 실행할 수 없어요.",
    fromConfig: "~/.ssh/config에서",
    attempt: "{n}번째 시도",
    service: "도우미 {version}",
  },
};

const TONES: Record<ReturnType<typeof hostTone>, Tone> = { ok: "ok", busy: "accent", bad: "bad", off: "neutral" };

function StateBadge({ host }: { host: HostView }) {
  const t = useT(text);
  const label = t(host.state);
  const extra = host.state === "connected" && host.latency_ms != null ? ` · ${host.latency_ms} ms` : host.state === "reconnecting" && host.attempts > 1 ? ` · ${t("attempt", { n: host.attempts })}` : "";
  return (
    <span role="status">
      <Badge tone={TONES[hostTone(host.state)]}>
        {label}
        {extra}
      </Badge>
    </span>
  );
}

function OpenRepo({ host, onClose }: { host: string; onClose: () => void }) {
  const t = useT(text);
  const setRepo = useRoute((s) => s.setRepo);
  const [path, setPath] = useState("");
  const recent = useQuery({ queryKey: ["host-recent", host], queryFn: () => call("remote.recent", { alias: host }) });
  const open = useMutation({ mutationFn: (key: string) => call("repo.open", { path: key }), onSuccess: (info) => setRepo(info) });
  return (
    <div className={styles.form}>
      <span className={styles.subTitle}>{t("openTitle", { host })}</span>
      {(recent.data ?? []).length > 0 && (
        <div className={styles.chips} aria-label={t("recent")}>
          {(recent.data ?? []).map((r) => (
            <Button key={r.path} kind="ghost" disabled={open.isPending} onClick={() => open.mutate(r.path)}>
              {r.name}
            </Button>
          ))}
        </div>
      )}
      <label className={styles.field}>
        {t("path")}
        <input className={styles.input} value={path} placeholder="/home/me/code/api" spellCheck={false} onChange={(e) => setPath(e.target.value)} onKeyDown={(e) => e.key === "Enter" && !e.nativeEvent.isComposing && path.trim() && open.mutate(remoteKey(host, path))} />
      </label>
      {open.error && <Notice onDismiss={() => open.reset()}>{open.error.message}</Notice>}
      <div className={styles.formFoot}>
        <p className={styles.help}>{t("pathHelp")}</p>
        <Button kind="ghost" onClick={onClose}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={!path.trim() || open.isPending} onClick={() => open.mutate(remoteKey(host, path))}>
          {t("openRepo")}
        </Button>
      </div>
    </div>
  );
}

function HostRow({ host }: { host: HostView }) {
  const t = useT(text);
  const client = useQueryClient();
  const [opening, setOpening] = useState(false);
  const act = useMutation({
    mutationFn: (what: "connect" | "disconnect" | "remove") =>
      what === "connect" ? call("remote.connect", { alias: host.alias }) : what === "disconnect" ? call("remote.disconnect", { alias: host.alias }) : call("remote.remove", { alias: host.alias }),
    onSettled: () => void client.invalidateQueries({ queryKey: keys.remoteHosts }),
  });
  const live = host.state !== "offline" && host.state !== "failed";
  const agents = host.agents.map((a) => (a.version ? `${a.label} ${a.version}` : a.label)).join(", ");
  const meta = [host.address, host.platform, host.version ? t("service", { version: host.version }) : null].filter(Boolean).join(" · ");
  return (
    <div className={styles.block}>
      <div className={styles.row}>
        <span className={styles.rowText}>
          <span className={styles.rowTitle}>{host.alias}</span>
          <span className={styles.rowMeta} title={meta}>
            {meta}
          </span>
          {host.error && host.state !== "connected" && <span className={`${styles.rowMetaWrap} ${styles.rowBad}`}>{host.error}</span>}
          {host.state === "connected" && <span className={styles.rowMeta}>{agents ? `${t("agents")}: ${agents}` : t("noAgents")}</span>}
        </span>
        <StateBadge host={host} />
        {host.state === "connected" && (
          <Button kind="ghost" onClick={() => setOpening((o) => !o)}>
            {t("open")}
          </Button>
        )}
        <Button kind="ghost" disabled={act.isPending} onClick={() => act.mutate(live ? "disconnect" : "connect")}>
          {live ? t("disconnect") : t("connect")}
        </Button>
        <Button kind="ghost" disabled={act.isPending} onClick={() => act.mutate("remove")}>
          {t("remove")}
        </Button>
      </div>
      {act.error && <Notice onDismiss={() => act.reset()}>{act.error.message}</Notice>}
      {opening && host.state === "connected" && <OpenRepo host={host.alias} onClose={() => setOpening(false)} />}
    </div>
  );
}

function AddHost({ suggestions, onDone }: { suggestions: string[]; onDone: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const [alias, setAlias] = useState(suggestions[0] ?? "");
  const [tested, setTested] = useState<{ alias: string; result: HostTest } | null>(null);
  const test = useMutation({ mutationFn: (a: string) => call("remote.test", { alias: a }), onSuccess: (result, a) => setTested({ alias: a, result }) });
  const add = useMutation({
    mutationFn: (a: string) => call("remote.add", { alias: a }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: keys.remoteHosts });
      onDone();
    },
  });
  const result = tested?.alias === alias.trim() ? tested.result : null;
  return (
    <div className={styles.form}>
      <label className={styles.field}>
        {t("address")}
        <input className={styles.input} list="tl-ssh-hosts" value={alias} placeholder="build-box" spellCheck={false} autoCapitalize="off" onChange={(e) => setAlias(e.target.value)} />
        <datalist id="tl-ssh-hosts">
          {suggestions.map((s) => (
            <option key={s} value={s}>
              {t("fromConfig")}
            </option>
          ))}
        </datalist>
      </label>
      <p className={styles.help}>{t("addressHelp")}</p>
      {result?.ok && (
        <div className={styles.found}>
          <span className={styles.subTitle}>{t("found")}</span>
          {result.agents.length === 0 ? (
            <p className={styles.help}>{t("noAgents")}</p>
          ) : (
            <ul className={styles.notes}>
              {result.agents.map((a) => (
                <li key={a.label}>
                  {a.label} {a.version ?? ""}
                </li>
              ))}
            </ul>
          )}
          <p className={styles.help}>
            {[result.platform, result.latency_ms != null ? `${result.latency_ms} ms` : null].filter(Boolean).join(" · ")}
          </p>
          {!result.supported && <p className={`${styles.rowMetaWrap} ${styles.rowBad}`}>{t("unsupported", { platform: result.platform ?? "" })}</p>}
        </div>
      )}
      {result && !result.ok && result.error && <Notice onDismiss={() => setTested(null)}>{result.error}</Notice>}
      {(test.error || add.error) && <Notice onDismiss={() => (test.reset(), add.reset())}>{(test.error ?? add.error)?.message ?? ""}</Notice>}
      <div className={styles.formFoot}>
        <span className={styles.help} />
        <Button kind="ghost" onClick={onDone}>
          {t("cancel")}
        </Button>
        <Button disabled={!alias.trim() || test.isPending} onClick={() => test.mutate(alias.trim())}>
          {test.isPending ? t("testing") : t("test")}
        </Button>
        <Button kind="primary" disabled={!alias.trim() || add.isPending || (result != null && !result.ok)} onClick={() => add.mutate(alias.trim())}>
          {add.isPending ? t("adding") : t("add")}
        </Button>
      </div>
    </div>
  );
}

export function HostsSection() {
  const t = useT(text);
  const hosts = useHosts();
  const [adding, setAdding] = useState(false);
  const list = hosts.data?.hosts ?? [];
  const suggestions = (hosts.data?.suggestions ?? []).map((s) => s.alias);
  return (
    <section className={styles.section}>
      <div className={styles.sectionHead}>
        <SectionTitle>{t("title")}</SectionTitle>
        {!adding && <Button onClick={() => setAdding(true)}>{t("add")}</Button>}
      </div>
      <p className={styles.help}>{t("help")}</p>
      {hosts.error && <Notice>{hosts.error.message}</Notice>}
      <div className={styles.card}>
        {hosts.isPending && <div className={styles.skeleton} aria-hidden />}
        {!hosts.isPending && list.length === 0 && !adding && <p className={styles.none}>{t("none")}</p>}
        {list.map((h) => (
          <HostRow key={h.alias} host={h} />
        ))}
        {adding && <AddHost key={suggestions.join(",")} suggestions={suggestions} onDone={() => setAdding(false)} />}
      </div>
    </section>
  );
}
