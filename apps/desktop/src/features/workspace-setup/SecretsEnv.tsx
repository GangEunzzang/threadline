import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type EnvRow, type EnvSource, type RunEnvView } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { TestAccountForm } from "../../entities/test-account";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./SecretsEnv.module.css";

const text: Dict<
  | "intro" | "files" | "noFiles" | "fileVars" | "useFile" | "onePassword" | "opReady" | "opSignedOut" | "opMissing"
  | "vars" | "none" | "name" | "value" | "secretValue" | "reference" | "add" | "keychain" | "plain" | "op" | "file"
  | "remove" | "replaced" | "missing" | "markSecret" | "markPlain" | "hidden" | "never" | "loading" | "keep" | "source" | "newVar"
  | "doppler" | "dopplerReady" | "dopplerSignedOut" | "dopplerMissing" | "dopplerRef" | "agents" | "giveAgents" | "keepAgents" | "testAccount" | "testAccountHelp"
> = {
  en: {
    intro: "Variables for the preview, checks, journeys and deploys Threadline runs. Agents get only the ones marked for them.",
    files: ".env files",
    noFiles: "No .env files at the top of the repository.",
    fileVars: "{n} variables",
    useFile: "Load {name}",
    onePassword: "1Password",
    opReady: "Signed in. op:// references are read when a command starts.",
    opSignedOut: "Installed, not signed in. Run op signin in a terminal.",
    opMissing: "Install the 1Password CLI (op) to use op:// references.",
    vars: "Variables",
    none: "No variables yet.",
    name: "Name",
    value: "Value",
    secretValue: "Secret value",
    reference: "op://vault/item/field",
    add: "Add",
    keychain: "Keychain",
    plain: "Plain",
    op: "1Password",
    file: ".env",
    remove: "Remove {name}",
    replaced: "replaced",
    missing: "missing",
    markSecret: "Hide {name}",
    markPlain: "Show {name}",
    hidden: "hidden",
    never: "Secrets are masked in run logs, deploy logs, the terminal and chat.",
    loading: "Loading…",
    keep: "Leave empty to keep the stored value",
    source: "Kept in",
    newVar: "Add a variable",
    doppler: "Doppler",
    dopplerReady: "Signed in. doppler:// references are read when a command starts.",
    dopplerSignedOut: "Installed, not signed in. Run doppler login in a terminal.",
    dopplerMissing: "Install the Doppler CLI to use doppler:// references.",
    dopplerRef: "doppler://project/config/NAME",
    agents: "Agents",
    giveAgents: "Give {name} to agents",
    keepAgents: "Keep {name} from agents",
    testAccount: "Test account",
    testAccountHelp: "Threadline signs in to your web app with it when it takes photos for the Map.",
  },
  ko: {
    intro: "Threadline이 실행하는 미리보기, 점검, 사용 흐름, 배포에 넣을 변수예요. 에이전트에는 표시한 것만 전달해요.",
    files: ".env 파일",
    noFiles: "저장소 맨 위에 .env 파일이 없어요.",
    fileVars: "변수 {n}개",
    useFile: "{name} 불러오기",
    onePassword: "1Password",
    opReady: "로그인돼 있어요. 명령을 시작할 때 op:// 참조를 읽어요.",
    opSignedOut: "설치돼 있지만 로그인하지 않았어요. 터미널에서 op signin을 실행해 주세요.",
    opMissing: "op:// 참조를 쓰려면 1Password CLI(op)를 설치해 주세요.",
    vars: "변수",
    none: "아직 변수가 없어요.",
    name: "이름",
    value: "값",
    secretValue: "비밀 값",
    reference: "op://vault/item/field",
    add: "추가",
    keychain: "키체인",
    plain: "일반",
    op: "1Password",
    file: ".env",
    remove: "{name} 지우기",
    replaced: "대체됨",
    missing: "값 없음",
    markSecret: "{name} 숨기기",
    markPlain: "{name} 보이기",
    hidden: "숨김",
    never: "비밀 값은 실행 로그, 배포 로그, 터미널, 채팅에서 가려져요.",
    loading: "불러오는 중…",
    keep: "비워 두면 저장된 값을 그대로 써요",
    source: "보관 위치",
    newVar: "변수 추가",
    doppler: "Doppler",
    dopplerReady: "로그인돼 있어요. 명령을 시작할 때 doppler:// 참조를 읽어요.",
    dopplerSignedOut: "설치돼 있지만 로그인하지 않았어요. 터미널에서 doppler login을 실행해 주세요.",
    dopplerMissing: "doppler:// 참조를 쓰려면 Doppler CLI를 설치해 주세요.",
    dopplerRef: "doppler://project/config/NAME",
    agents: "에이전트",
    giveAgents: "{name} 에이전트에 전달",
    keepAgents: "{name} 에이전트에 전달 안 함",
    testAccount: "테스트 계정",
    testAccountHelp: "지도에 쓸 실제 화면을 찍을 때 Threadline이 이 계정으로 웹에 로그인해요.",
  },
};

const SOURCES: EnvSource[] = ["keychain", "plain", "one_password", "doppler"];

export function sourceLabel(t: (k: "keychain" | "plain" | "op" | "file" | "doppler") => string, s: EnvSource) {
  return s === "keychain" ? t("keychain") : s === "plain" ? t("plain") : s === "one_password" ? t("op") : s === "doppler" ? t("doppler") : t("file");
}

export function SecretsEnv({ repo }: { repo: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const key = ["env", repo, null] as const;
  const view = useQuery({ queryKey: key, queryFn: () => call("env.get", { repo }) });
  const put = (v: RunEnvView) => client.setQueryData(key, v);
  const change = useMutation({
    mutationFn: (f: () => Promise<RunEnvView>) => f(),
    onSuccess: put,
  });
  const [name, setName] = useState("");
  const [source, setSource] = useState<EnvSource>("keychain");
  const [value, setValue] = useState("");
  const v = view.data;
  const add = () =>
    change.mutate(() => call("env.set", { repo, name: name.trim(), source, value }), {
      onSuccess: () => {
        setName("");
        setValue("");
      },
    });
  const files = v?.files ?? [];
  const toggleFile = (file: string, on: boolean) => {
    const chosen = files.filter((f) => (f.name === file ? on : f.on)).map((f) => f.name);
    change.mutate(() => call("env.files", { repo, files: chosen }));
  };

  if (view.error) return <Notice>{view.error.message}</Notice>;
  if (!v) return <span className={styles.meta}>{t("loading")}</span>;
  return (
    <div className={styles.box}>
      <span>{t("intro")}</span>
      <div className={styles.group}>
        <span className={styles.label}>{t("files")}</span>
        {files.length === 0 && <span className={styles.meta}>{t("noFiles")}</span>}
        {files.map((f) => (
          <label key={f.name} className={styles.check}>
            <input type="checkbox" checked={f.on} aria-label={t("useFile", { name: f.name })} onChange={(e) => toggleFile(f.name, e.target.checked)} />
            <code>{f.name}</code>
            <span className={styles.meta}>{t("fileVars", { n: f.vars })}</span>
          </label>
        ))}
      </div>
      <div className={styles.group}>
        <span className={styles.label}>{t("onePassword")}</span>
        <span className={styles.meta}>{v.one_password === "ready" ? t("opReady") : v.one_password === "signed_out" ? t("opSignedOut") : t("opMissing")}</span>
      </div>
      <div className={styles.group}>
        <span className={styles.label}>{t("doppler")}</span>
        <span className={styles.meta}>{v.doppler === "ready" ? t("dopplerReady") : v.doppler === "signed_out" ? t("dopplerSignedOut") : t("dopplerMissing")}</span>
      </div>
      <div className={styles.group}>
        <span className={styles.label}>{t("vars")}</span>
        {v.rows.length === 0 && <span className={styles.meta}>{t("none")}</span>}
        {v.rows.map((r) => (
          <Row
            key={`${r.name}-${r.file ?? r.source}`}
            row={r}
            onRemove={() => change.mutate(() => call("env.remove", { repo, name: r.name }))}
            onMark={(secret) => change.mutate(() => call("env.mark", { repo, name: r.name, secret }))}
            onAgents={(on) => change.mutate(() => call("env.agents", { repo, name: r.name, on }))}
          />
        ))}
        <div className={styles.addRow} role="group" aria-label={t("newVar")}>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t("name")}</span>
          <input className={styles.input} value={name} onChange={(e) => setName(e.target.value.toUpperCase())} placeholder="STRIPE_SECRET_KEY" spellCheck={false} />
          </label>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t("source")}</span>
          <select className={styles.select} value={source} onChange={(e) => setSource(e.target.value as EnvSource)}>
            {SOURCES.map((s) => (
              <option key={s} value={s}>
                {sourceLabel(t, s)}
              </option>
            ))}
          </select>
          </label>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{source === "keychain" ? t("secretValue") : t("value")}</span>
          <input
            className={styles.input}
            type={source === "keychain" ? "password" : "text"}
            value={value}
            onChange={(e) => setValue(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && !e.nativeEvent.isComposing && name.trim()) {
                e.preventDefault();
                add();
              }
            }}
            placeholder={source === "one_password" ? t("reference") : source === "doppler" ? t("dopplerRef") : source === "keychain" ? (v.rows.some((r) => r.name === name.trim() && r.source === "keychain") ? t("keep") : undefined) : t("value")}
            spellCheck={false}
            autoComplete="off"
          />
          </label>
          <Button onClick={add} disabled={!name.trim() || change.isPending}>
            {t("add")}
          </Button>
        </div>
      </div>
      <div className={styles.group}>
        <span className={styles.label}>{t("testAccount")}</span>
        <span className={styles.meta}>{t("testAccountHelp")}</span>
        <TestAccountForm repo={repo} />
      </div>
      {change.error && <Notice onDismiss={() => change.reset()}>{change.error.message}</Notice>}
      <span className={styles.meta}>{t("never")}</span>
    </div>
  );
}

function Row({ row, onRemove, onMark, onAgents }: { row: EnvRow; onRemove: () => void; onMark: (secret: boolean) => void; onAgents: (on: boolean) => void }) {
  const t = useT(text);
  const fromFile = row.source === "file";
  return (
    <div className={`${styles.row} ${row.replaced ? styles.replaced : ""}`}>
      <code className={styles.name} title={row.name}>
        {row.name}
      </code>
      <span className={styles.source}>{fromFile ? row.file : sourceLabel(t, row.source)}</span>
      <code className={styles.value} title={row.shown ?? undefined}>
        {row.shown ?? "••••••••"}
      </code>
      <button
        type="button"
        className={row.agents ? styles.agentsOn : styles.agents}
        aria-pressed={row.agents}
        aria-label={row.agents ? t("keepAgents", { name: row.name }) : t("giveAgents", { name: row.name })}
        title={row.agents ? t("keepAgents", { name: row.name }) : t("giveAgents", { name: row.name })}
        disabled={row.replaced}
        onClick={() => onAgents(!row.agents)}
      >
        {t("agents")}
      </button>
      <span className={styles.tags}>
        {row.replaced && <Badge tone="neutral">{t("replaced")}</Badge>}
        {row.missing && <Badge tone="bad">{t("missing")}</Badge>}
      </span>
      {fromFile ? (
        <button type="button" className={styles.icon} aria-label={row.secret ? t("markPlain", { name: row.name }) : t("markSecret", { name: row.name })} aria-pressed={row.secret} onClick={() => onMark(!row.secret)}>
          <Icon name={row.secret ? "lock" : "unlock"} size={12} />
        </button>
      ) : (
        <button type="button" className={styles.icon} aria-label={t("remove", { name: row.name })} onClick={onRemove}>
          <Icon name="x" size={12} />
        </button>
      )}
    </div>
  );
}
