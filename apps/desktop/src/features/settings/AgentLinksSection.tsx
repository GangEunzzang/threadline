import { useState } from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type AgentLink } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { linkState } from "./agentLinks";
import styles from "./Settings.module.css";
import phone from "./Phone.module.css";
import { SectionTitle } from "./SectionTitle";
import { homeRelative } from "../../shared/pathText";
import { Path, Truncate } from "../../shared/ui";

const text: Dict<
  | "title"
  | "help"
  | "connect"
  | "disconnect"
  | "update"
  | "connected"
  | "outdated"
  | "notFound" | "copyConfig"
  | "guide"
  | "missing"
  | "manual"
  | "copy"
  | "copied"
  | "loadFailed"
  | "retry"
> = {
  en: {
    title: "AI agents",
    help: "Let Claude Code, Codex, Cursor and other agents drive Threadline: start features, settle specs, build, check, run the map and open pull requests.",
    connect: "Connect",
    disconnect: "Disconnect",
    update: "Update",
    connected: "Connected",
    outdated: "Points at another copy",
    notFound: "Not on this Mac",
    copyConfig: "Copy the settings file’s path",
    guide: "Guide installed as a skill",
    missing: "This copy of Threadline has no command-line tool. Build it with cargo build -p tl-cli, or use a released app.",
    manual: "Any other MCP client: run this command.",
    copy: "Copy",
    copied: "Copied",
    loadFailed: "Couldn’t check the agents.",
    retry: "Try again",
  },
  ko: {
    title: "AI 에이전트",
    help: "Claude Code, Codex, Cursor 같은 에이전트가 Threadline을 쓸 수 있게 해요. 기능 시작, 스펙, 빌드, 점검, 지도 실행, PR까지 맡길 수 있어요.",
    connect: "연결",
    disconnect: "연결 해제",
    update: "업데이트",
    connected: "연결됨",
    outdated: "다른 Threadline에 연결됨",
    notFound: "이 Mac에 없음",
    copyConfig: "설정 파일 경로 복사",
    guide: "안내를 스킬로 설치함",
    missing: "이 Threadline에는 명령줄 도구가 없어요. cargo build -p tl-cli로 만들거나 배포된 앱을 써 주세요.",
    manual: "다른 MCP 클라이언트용 명령",
    copy: "복사",
    copied: "복사됨",
    loadFailed: "에이전트를 확인하지 못했어요.",
    retry: "다시 시도",
  },
};

export function AgentLinksSection() {
  const t = useT(text);
  const client = useQueryClient();
  const [copied, setCopied] = useState(false);
  const links = useQuery({ queryKey: keys.agentLinks, queryFn: () => call("mcp.clients"), staleTime: 30_000 });
  const change = useMutation({
    mutationFn: ({ id, on }: { id: string; on: boolean }) => call(on ? "mcp.connect" : "mcp.disconnect", { client: id }),
    onSuccess: (v) => client.setQueryData(keys.agentLinks, v),
  });
  const v = links.data;
  const command = v?.command ? `${v.command} mcp` : null;
  const list = v ? [...v.clients].sort((a, b) => Number(b.found) - Number(a.found)) : [];
  return (
    <section className={styles.section} aria-labelledby="agent-links-title">
      <SectionTitle id="agent-links-title">{t("title")}</SectionTitle>
      <p className={styles.help}>{t("help")}</p>
      {change.error && <Notice onDismiss={() => change.reset()}>{change.error.message}</Notice>}
      {v && !v.command && <Notice>{t("missing")}</Notice>}
      <div className={styles.card}>
        {links.isPending && (
          <>
            <div className={styles.skeleton} aria-hidden />
            <div className={styles.skeleton} aria-hidden />
          </>
        )}
        {links.error && (
          <div className={styles.row}>
            <span className={`${styles.rowText} ${styles.rowBad}`}>{t("loadFailed")}</span>
            <Button onClick={() => void links.refetch()}>{t("retry")}</Button>
          </div>
        )}
        {list.map((c) => (
          <Row key={c.id} link={c} canConnect={!!v?.command} busy={change.isPending && change.variables?.id === c.id} onChange={(on) => change.mutate({ id: c.id, on })} />
        ))}
      </div>
      {command && (
        <div className={styles.labelled}>
          <p className={styles.help}>{t("manual")}</p>
          <span className={phone.command}>
            <code title={command}>
              <Truncate middle>{homeRelative(command)}</Truncate>
            </code>
            <button
              className={styles.textLink}
              onClick={() => {
                void navigator.clipboard.writeText(command).then(() => setCopied(true));
              }}
            >
              {copied ? t("copied") : t("copy")}
            </button>
          </span>
        </div>
      )}
    </section>
  );
}

function Row({ link, canConnect, busy, onChange }: { link: AgentLink; canConnect: boolean; busy: boolean; onChange: (on: boolean) => void }) {
  const t = useT(text);
  const state = linkState(link);
  return (
    <div className={styles.row}>
      <span className={styles.rowText}>
        <span className={styles.inline}>
          <span className={styles.rowTitle}>{link.name}</span>
          {state === "connected" && <Badge tone="ok">{t("connected")}</Badge>}
          {state === "outdated" && <Badge tone="you">{t("outdated")}</Badge>}
        </span>
        {link.error ? (
          <span className={`${styles.rowMetaWrap} ${styles.rowBad}`}>{link.error}</span>
        ) : state === "absent" ? (
          <span className={styles.rowMeta}>{t("notFound")}</span>
        ) : (
          <Path value={link.config} label={t("copyConfig")} />
        )}
        {link.guide_installed && <span className={styles.rowMeta}>{t("guide")}</span>}
      </span>
      {state === "outdated" && (
        <Button disabled={busy || !canConnect} onClick={() => onChange(true)}>
          {t("update")}
        </Button>
      )}
      {(state === "connected" || state === "outdated") && (
        <Button disabled={busy} onClick={() => onChange(false)}>
          {t("disconnect")}
        </Button>
      )}
      {state === "ready" && (
        <Button disabled={busy || !canConnect || !!link.error} onClick={() => onChange(true)}>
          {t("connect")}
        </Button>
      )}
    </div>
  );
}
