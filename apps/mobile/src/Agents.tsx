import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { RepoInfo, RunPurpose } from "@threadline/api-client";
import { call } from "./api";
import { ago, duration, useT, type Dict } from "./i18n";
import { agentLabel } from "./model";
import { href } from "./route";
import { statusText } from "./say";
import ui from "./ui.module.css";

const purposes: Dict<RunPurpose> = {
  en: { build: "build", design: "design", spec_review: "spec review", spec_ask: "spec question", verify: "check", docs: "docs", compact: "compact" },
  ko: { build: "구현", design: "디자인", spec_review: "스펙 검토", spec_ask: "스펙 질문", verify: "검증", docs: "문서", compact: "대화 압축" },
};

const text: Dict<"title" | "running" | "none" | "recent" | "noRuns" | "stop" | "stopping" | "ok" | "failed" | "stopped" | "loadFailed" | "retry" | "since"> = {
  en: {
    title: "Agents",
    running: "Working now",
    none: "No agent is working.",
    recent: "Recent runs",
    noRuns: "No runs yet.",
    stop: "Stop",
    stopping: "Stopping…",
    ok: "Done",
    failed: "Failed",
    stopped: "Stopped",
    loadFailed: "Couldn’t load agents.",
    retry: "Try again",
    since: "{agent} · {purpose} · started {when}",
  },
  ko: {
    title: "에이전트",
    running: "작업 중",
    none: "작업 중인 에이전트 없음",
    recent: "최근 실행",
    noRuns: "실행 기록 없음",
    stop: "중지",
    stopping: "중지 중…",
    ok: "완료",
    failed: "실패",
    stopped: "중지됨",
    loadFailed: "에이전트를 불러오지 못했어요.",
    retry: "다시 시도",
    since: "{agent} · {purpose} · {when} 시작",
  },
};

export function Agents({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const p = useT(purposes);
  const client = useQueryClient();
  const features = useQuery({ queryKey: ["features", repo.path], queryFn: () => call("features.list", { repo: repo.path }) });
  const runs = useQuery({ queryKey: ["runs", repo.path], queryFn: () => call("runs.list", { repo: repo.path }) });
  const stop = useMutation({
    mutationFn: (id: string) => call("run.stop", { repo: repo.path, id }),
    onSuccess: () => void client.invalidateQueries({ queryKey: ["features", repo.path] }),
  });
  const running = (features.data ?? []).filter((f) => f.last_run?.running);
  const recent = (runs.data ?? []).flatMap((r) => (r.duration_ms !== null && r.feature ? [{ ...r, feature: r.feature }] : [])).slice(0, 30);

  return (
    <>
      <div className={ui.head}>
        <h1 className={ui.title}>{t("title")}</h1>
      </div>
      <p className={ui.sub}>{repo.name}</p>
      {(features.isError || runs.isError) && (
        <div className={ui.error} role="alert">
          {t("loadFailed")}{" "}
          <button className={ui.secondary} onClick={() => void Promise.all([features.refetch(), runs.refetch()])}>
            {t("retry")}
          </button>
        </div>
      )}
      {stop.error && <p className={ui.error}>{stop.error.message}</p>}
      <h2 className={ui.section}>{t("running")}</h2>
      {features.isSuccess && running.length === 0 && <p className={ui.note}>{t("none")}</p>}
      <ul className={ui.list}>
        {running.map((f) => (
          <li key={f.id} className={ui.row}>
            <span className={`${ui.dot} ${ui.working}`} aria-hidden />
            <a className={ui.rowText} href={href({ name: "feature", repo: repo.path, id: f.id, view: "chat" })}>
              <span className={ui.rowTitle}>{f.title}</span>
              <span className={ui.rowMeta}>
                {f.id} · {agentLabel(f.last_run?.agent ?? "")} · {statusText(f)}
              </span>
            </a>
            <button className={`${ui.danger} ${ui.rowButton}`} disabled={stop.isPending} onClick={() => stop.mutate(f.id)}>
              {stop.isPending && stop.variables === f.id ? t("stopping") : t("stop")}
            </button>
          </li>
        ))}
      </ul>
      <h2 className={ui.section}>{t("recent")}</h2>
      {runs.isSuccess && recent.length === 0 && <p className={ui.note}>{t("noRuns")}</p>}
      <ul className={ui.list}>
        {recent.map((r) => {
          const tone = r.ok === null ? "idle" : r.ok ? "ok" : "bad";
          const row = (
            <>
              <span className={`${ui.dot} ${ui[tone]}`} aria-hidden />
              <span className={ui.rowText}>
                <span className={ui.rowTitle}>{r.title}</span>
                <span className={ui.rowMeta}>{t("since", { agent: agentLabel(r.agent), purpose: p(r.purpose), when: ago(r.started_ms) })}</span>
              </span>
              <span className={`${ui.state} ${ui[tone]}`}>
                {r.ok === null ? t("stopped") : r.ok ? t("ok") : t("failed")}
                {r.duration_ms !== null && ` · ${duration(r.duration_ms)}`}
              </span>
            </>
          );
          return (
            <li key={`${r.feature}-${r.started_ms}`}>
              {r.feature ? (
                <a className={ui.row} href={href({ name: "feature", repo: repo.path, id: r.feature, view: "chat" })}>
                  {row}
                </a>
              ) : (
                <div className={ui.row}>{row}</div>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}
