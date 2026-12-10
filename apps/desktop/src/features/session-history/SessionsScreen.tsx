import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type SessionRow, type Transcript } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useState } from "react";
import { Markdown } from "../../shared/Markdown";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { relativeTime } from "../../shared/time";
import { useT, type Dict } from "../../shared/i18n";
import { filterRows, folderOf, placeOf, type AgentFilter, type Place, type Where } from "./model";
import styles from "./Sessions.module.css";

const text: Dict<
  | "title" | "sub" | "rescan" | "search" | "all" | "threadline" | "outside" | "anyAgent" | "claude_code" | "codex" | "session" | "agent" | "feature"
  | "startedIn" | "last" | "msgs" | "loading" | "empty" | "emptyHint" | "noMatch" | "untitled" | "place_threadline" | "place_terminal" | "place_vscode"
  | "place_script" | "place_orca" | "place_other" | "meta" | "messagesOne" | "messages" | "branch" | "open" | "newFrom" | "continueNew" | "continueIn"
  | "cantResume" | "omitted" | "readingOne" | "where" | "whichAgent" | "close" | "list"
> = {
  en: {
    title: "Session history",
    sub: "Every agent chat on this repository, from Threadline, the terminal or your editor",
    rescan: "Read ~/.claude and ~/.codex again",
    search: "Search every message…",
    all: "All",
    threadline: "In Threadline",
    outside: "Started outside",
    anyAgent: "Any agent",
    claude_code: "Claude Code",
    codex: "Codex",
    session: "Session",
    agent: "Agent",
    feature: "Feature",
    startedIn: "Started in",
    last: "Last",
    msgs: "Msgs",
    loading: "Reading sessions…",
    empty: "No agent sessions for this repository yet.",
    emptyHint: "Chats with Claude Code or Codex in this folder show up here, wherever you started them.",
    noMatch: "No sessions match.",
    untitled: "Untitled session",
    place_threadline: "Threadline",
    place_terminal: "Terminal",
    place_vscode: "Editor",
    place_script: "Script",
    place_orca: "Orca",
    place_other: "Elsewhere",
    meta: "{agent}{model} · {messages}",
    messagesOne: "{n} message",
    messages: "{n} messages",
    branch: "branch {name}",
    open: "Open {id}",
    newFrom: "Start a new feature from it",
    continueNew: "Continue in a new feature",
    continueIn: "Continue in a feature…",
    cantResume: "Threadline can’t continue {agent} sessions yet. You can still read it here.",
    omitted: "{n} earlier messages left out.",
    readingOne: "Reading the session…",
    where: "Where it started",
    whichAgent: "Agent",
    close: "Close",
    list: "Sessions",
  },
  ko: {
    title: "세션 기록",
    sub: "이 저장소의 모든 에이전트 대화. Threadline, 터미널, 에디터 어디서 시작했든",
    rescan: "~/.claude, ~/.codex 다시 읽기",
    search: "모든 메시지에서 찾기…",
    all: "전체",
    threadline: "Threadline에서",
    outside: "밖에서 시작",
    anyAgent: "모든 에이전트",
    claude_code: "Claude Code",
    codex: "Codex",
    session: "세션",
    agent: "에이전트",
    feature: "기능",
    startedIn: "시작한 곳",
    last: "마지막",
    msgs: "메시지",
    loading: "세션 읽는 중…",
    empty: "이 저장소의 에이전트 세션이 아직 없어요.",
    emptyHint: "이 폴더에서 Claude Code나 Codex와 나눈 대화가 어디서 시작했든 여기에 나와요.",
    noMatch: "맞는 세션이 없어요.",
    untitled: "제목 없는 세션",
    place_threadline: "Threadline",
    place_terminal: "터미널",
    place_vscode: "에디터",
    place_script: "스크립트",
    place_orca: "Orca",
    place_other: "기타",
    meta: "{agent}{model} · {messages}",
    messagesOne: "메시지 {n}개",
    messages: "메시지 {n}개",
    branch: "브랜치 {name}",
    open: "{id} 열기",
    newFrom: "이 세션으로 새 기능 시작",
    continueNew: "새 기능에서 이어 가기",
    continueIn: "기능에서 이어 가기…",
    cantResume: "Threadline은 아직 {agent} 세션을 이어 갈 수 없어요. 여기서 읽을 수는 있어요.",
    omitted: "앞의 메시지 {n}개는 생략했어요.",
    readingOne: "세션 읽는 중…",
    where: "시작한 곳",
    whichAgent: "에이전트",
    close: "닫기",
    list: "세션",
  },
};

function label(agent: string): string {
  return agent === "codex" ? "Codex" : agent === "claude_code" ? "Claude Code" : agent;
}

function Segments<V extends string>({ value, options, onChange, name }: { value: V; options: { id: V; label: string }[]; onChange: (v: V) => void; name: string }) {
  return (
    <div className={styles.segments} role="radiogroup" aria-label={name}>
      {options.map((o) => (
        <button key={o.id} role="radio" aria-checked={value === o.id} className={`${styles.segment} ${value === o.id ? styles.segmentOn : ""}`} onClick={() => onChange(o.id)}>
          {o.label}
        </button>
      ))}
    </div>
  );
}

function Detail({ repo, row, onClose }: { repo: RepoInfo; row: SessionRow; onClose: () => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const s = row.summary;
  const transcript = useQuery({ queryKey: ["session", repo.path, s.agent, s.id], queryFn: () => call("sessions.get", { repo: repo.path, agent: s.agent, id: s.id }) });
  const features = useQuery({ queryKey: keys.features(repo.path), queryFn: () => call("features.list", { repo: repo.path }) });
  const adopt = useMutation({
    mutationFn: (into: string | null) => call("sessions.adopt", { repo: repo.path, agent: s.agent, id: s.id, into }),
    onSuccess: (f) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      void client.invalidateQueries({ queryKey: ["sessions", repo.path] });
      go({ name: "feature", id: f.id });
    },
  });
  const idle = (features.data ?? []).filter((f) => !f.last_run?.running && f.group !== "shipped");
  const meta = [t.plural(s.messages, "messagesOne", "messages"), s.branch && t("branch", { name: s.branch })].filter(Boolean).join(" · ");
  return (
    <aside className={styles.detail} aria-label={s.title || t("untitled")}>
      <div className={styles.detailHead}>
        <div className={styles.detailTitleRow}>
          <h2 className={styles.detailTitle}>{s.title || t("untitled")}</h2>
          <button className={styles.close} aria-label={t("close")} onClick={onClose}>
            <Icon name="x" size={14} />
          </button>
        </div>
        <span className={styles.detailMeta}>
          {label(s.agent)}
          {s.model ? ` · ${s.model}` : ""} · {meta}
        </span>
      </div>
      <div className={styles.turns}>
        {transcript.isPending && <span className={styles.muted}>{t("readingOne")}</span>}
        {transcript.error && <Notice>{transcript.error.message}</Notice>}
        {transcript.data && <Turns data={transcript.data} />}
      </div>
      <div className={styles.detailActions}>
        {adopt.error && <Notice onDismiss={() => adopt.reset()}>{adopt.error.message}</Notice>}
        {!row.resumable && <span className={styles.muted}>{t("cantResume", { agent: label(s.agent) })}</span>}
        {row.feature ? (
          <>
            <Button kind="primary" icon={<Icon name="send" size={12} />} onClick={() => go({ name: "feature", id: row.feature! })}>
              {t("open", { id: row.feature })}
            </Button>
            {row.resumable && (
              <Button kind="ghost" onClick={() => adopt.mutate(null)} disabled={adopt.isPending}>
                {t("newFrom")}
              </Button>
            )}
          </>
        ) : (
          row.resumable && (
            <>
              <Button kind="primary" icon={<Icon name="plus" size={12} />} onClick={() => adopt.mutate(null)} disabled={adopt.isPending}>
                {t("continueNew")}
              </Button>
              {idle.length > 0 && (
                <select className={styles.select} value="" aria-label={t("continueIn")} onChange={(e) => e.target.value && adopt.mutate(e.target.value)} disabled={adopt.isPending}>
                  <option value="">{t("continueIn")}</option>
                  {idle.map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.id} · {f.title}
                    </option>
                  ))}
                </select>
              )}
            </>
          )
        )}
      </div>
    </aside>
  );
}

function Turns({ data }: { data: Transcript }) {
  const t = useT(text);
  return (
    <>
      {data.omitted > 0 && <span className={styles.muted}>{t("omitted", { n: data.omitted })}</span>}
      {data.turns.map((turn, i) =>
        turn.role === "user" ? (
          <div key={i} className={styles.user}>
            {turn.text.length > 600 ? `${turn.text.slice(0, 600)}…` : turn.text}
          </div>
        ) : turn.role === "agent" ? (
          <div key={i} className={styles.agentTurn}>
            <span className={styles.who}>
              <Icon name="agents" size={11} color="var(--tl-accent)" />
              {label(data.summary.agent)}
            </span>
            <Markdown text={turn.text} />
          </div>
        ) : (
          <span key={i} className={styles.tool} title={turn.text}>
            <Icon name="chev" size={10} />
            {turn.text}
          </span>
        ),
      )}
    </>
  );
}

export function SessionsScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const [typed, setTyped] = useState("");
  const [query, setQuery] = useState("");
  const [where, setWhere] = useState<Where>("all");
  const [agent, setAgent] = useState<AgentFilter>("any");
  const [selected, setSelected] = useState<string | null>(null);
  useEffect(() => {
    const timer = setTimeout(() => setQuery(typed.trim()), 250);
    return () => clearTimeout(timer);
  }, [typed]);
  const sessions = useQuery({ queryKey: ["sessions", repo.path, query], queryFn: () => call("sessions.list", { repo: repo.path, query }), placeholderData: (prev) => prev });
  const rows = filterRows(sessions.data ?? [], where, agent);
  const row = rows.find((r) => `${r.summary.agent}:${r.summary.id}` === selected) ?? null;
  const place = (r: SessionRow) => {
    const p: Place = placeOf(r);
    const folder = p === "threadline" ? "" : folderOf(r, repo.path);
    return folder ? `${t(`place_${p}`)} · ${folder}` : t(`place_${p}`);
  };
  const none = sessions.isSuccess && (sessions.data?.length ?? 0) === 0 && !query;
  return (
    <>
      <ScreenHeader crumbs={[{ label: t("title") }]} />
      <div className={styles.body}>
        <div className={styles.main}>
          <div className={styles.top}>
            <div className={styles.heading}>
              <h1 className={styles.title}>{t("title")}</h1>
              <p className={styles.sub}>{t("sub")}</p>
            </div>
            <Button kind="ghost" icon={<Icon name="down" size={13} />} onClick={() => void sessions.refetch()} disabled={sessions.isFetching}>
              {t("rescan")}
            </Button>
          </div>
          <div className={styles.toolbar}>
            <label className={styles.searchBox}>
              <Icon name="search" size={14} />
              <input className={styles.searchInput} value={typed} onChange={(e) => setTyped(e.target.value)} placeholder={t("search")} aria-label={t("search")} />
            </label>
            <Segments name={t("where")} value={where} onChange={setWhere} options={[{ id: "all", label: t("all") }, { id: "threadline", label: t("threadline") }, { id: "outside", label: t("outside") }]} />
            <Segments name={t("whichAgent")} value={agent} onChange={setAgent} options={[{ id: "any", label: t("anyAgent") }, { id: "claude_code", label: t("claude_code") }, { id: "codex", label: t("codex") }]} />
          </div>
          {sessions.error && <Notice>{sessions.error.message}</Notice>}
          {sessions.isPending && <p className={styles.state}>{t("loading")}</p>}
          {none && (
            <div className={styles.empty}>
              <p className={styles.emptyTitle}>{t("empty")}</p>
              <p className={styles.state}>{t("emptyHint")}</p>
            </div>
          )}
          {sessions.isSuccess && !none && rows.length === 0 && <p className={styles.state}>{t("noMatch")}</p>}
          {rows.length > 0 && (
            <table className={styles.table} aria-label={t("list")}>
              <thead>
                <tr>
                  <th>{t("session")}</th>
                  <th>{t("agent")}</th>
                  <th>{t("feature")}</th>
                  <th>{t("startedIn")}</th>
                  <th>{t("last")}</th>
                  <th className={styles.num}>{t("msgs")}</th>
                </tr>
              </thead>
              <tbody>
                {rows.map((r) => {
                  const key = `${r.summary.agent}:${r.summary.id}`;
                  return (
                    <tr key={key} className={key === selected ? styles.rowOn : undefined} onClick={() => setSelected(key)}>
                      <td className={styles.cellTitle}>
                        <button className={styles.rowButton} onClick={() => setSelected(key)} aria-pressed={key === selected}>
                          {r.summary.title || t("untitled")}
                        </button>
                      </td>
                      <td className={styles.cellAgent}>
                        <Icon name="agents" size={12} color={r.summary.agent === "codex" ? "var(--tl-sub)" : "var(--tl-accent)"} />
                        {label(r.summary.agent)}
                      </td>
                      <td className={styles.cellMuted}>{r.feature ? `${r.feature} · ${r.feature_title ?? ""}` : "—"}</td>
                      <td className={styles.cellMuted} title={r.summary.cwd}>
                        {place(r)}
                      </td>
                      <td className={styles.cellMuted}>{relativeTime(r.summary.updated_ms)}</td>
                      <td className={`${styles.cellMuted} ${styles.num}`}>{r.summary.messages}</td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          )}
        </div>
        {row && <Detail key={selected} repo={repo} row={row} onClose={() => setSelected(null)} />}
      </div>
    </>
  );
}
