import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import type { FeatureView, RepoInfo } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useState } from "react";
import { call } from "./api";
import { useT, type Dict } from "./i18n";
import { agentLabel, needOf, toneOf } from "./model";
import { NeedCard } from "./NeedCard";
import { statusText } from "./say";
import { go, href } from "./route";
import ui from "./ui.module.css";

const text: Dict<
  | "newFeature" | "connected" | "connectedAgents" | "working" | "you" | "bad" | "ok" | "idle" | "empty" | "emptyMeta" | "loadFailed" | "retry"
  | "describe" | "describeLabel" | "create" | "creating" | "cancel" | "repos" | "working_on"
> = {
  en: {
    newFeature: "New feature",
    connected: "Connected to {mac}",
    connectedAgents: "Connected to {mac} · {n} working",
    working: "Working",
    you: "Needs you",
    bad: "Failed",
    ok: "Shipped",
    idle: "Idle",
    empty: "No features yet",
    emptyMeta: "Start one with +.",
    loadFailed: "Couldn’t load features.",
    retry: "Try again",
    describe: "What should it do?",
    describeLabel: "Describe the feature",
    create: "Start",
    creating: "Starting…",
    cancel: "Cancel",
    repos: "Repositories",
    working_on: "{agent} · working",
  },
  ko: {
    newFeature: "새 기능",
    connected: "{mac} 연결됨",
    connectedAgents: "{mac} 연결됨 · {n}개 작업 중",
    working: "작업 중",
    you: "확인 필요",
    bad: "실패",
    ok: "출시",
    idle: "대기",
    empty: "기능 없음",
    emptyMeta: "+로 새 기능 시작",
    loadFailed: "기능 목록을 불러오지 못했어요.",
    retry: "다시 시도",
    describe: "무엇을 만들까요?",
    describeLabel: "기능 설명",
    create: "시작",
    creating: "시작 중…",
    cancel: "취소",
    repos: "저장소",
    working_on: "{agent} · 작업 중",
  },
};

export function FeatureRow({ repo, f }: { repo: string; f: FeatureView }) {
  const t = useT(text);
  const tone = toneOf(f);
  const meta = f.last_run?.running ? t("working_on", { agent: agentLabel(f.last_run.agent) }) : statusText(f);
  return (
    <li>
      <a className={ui.row} href={href({ name: "feature", repo, id: f.id, view: "chat" })}>
        <span className={`${ui.dot} ${ui[tone]}`} aria-hidden />
        <span className={ui.rowText}>
          <span className={ui.rowTitle}>{f.title}</span>
          <span className={ui.rowMeta}>
            {f.id} · {meta}
          </span>
        </span>
        <span className={`${ui.state} ${ui[tone]}`}>{t(tone)}</span>
      </a>
    </li>
  );
}

export function Features({ repo, repos, pick, mac }: { repo: RepoInfo; repos: RepoInfo[]; pick: (path: string) => void; mac: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const features = useQuery({ queryKey: ["features", repo.path], queryFn: () => call("features.list", { repo: repo.path }) });
  const [composing, setComposing] = useState(false);
  const [choosing, setChoosing] = useState(false);
  const [description, setDescription] = useState("");
  const create = useMutation({
    mutationFn: () => call("feature.create", { repo: repo.path, description }),
    onSuccess: (f) => {
      void client.invalidateQueries({ queryKey: ["features", repo.path] });
      setComposing(false);
      setDescription("");
      go({ name: "feature", repo: repo.path, id: f.id, view: "chat" });
    },
  });

  const list = features.data ?? [];
  const running = list.filter((f) => f.last_run?.running).length;
  const first = list.map((f) => ({ f, need: needOf(f) })).find((x) => x.need);

  return (
    <>
      <div className={ui.head}>
        {repos.length > 1 ? (
          <button className={ui.titleButton} onClick={() => setChoosing(true)} aria-label={t("repos")}>
            <h1 className={ui.title}>{repo.name}</h1>
            <Icon name="down" size={18} />
          </button>
        ) : (
          <h1 className={ui.title}>{repo.name}</h1>
        )}
        <button className={ui.round} aria-label={t("newFeature")} onClick={() => setComposing(true)}>
          <Icon name="plus" size={18} />
        </button>
      </div>
      <p className={ui.sub}>{running > 0 ? t("connectedAgents", { mac: mac || "Mac", n: running }) : t("connected", { mac: mac || "Mac" })}</p>
      {features.isError && (
        <div className={ui.error} role="alert">
          {t("loadFailed")}{" "}
          <button className={ui.secondary} onClick={() => void features.refetch()}>
            {t("retry")}
          </button>
        </div>
      )}
      {first?.need && <NeedCard repo={repo.path} feature={first.f} need={first.need} />}
      {features.isSuccess && list.length === 0 && (
        <div className={ui.emptyBox}>
          <span className={ui.emptyTitle}>{t("empty")}</span>
          <span className={ui.emptyMeta}>{t("emptyMeta")}</span>
        </div>
      )}
      <ul className={ui.list}>
        {list.map((f) => (
          <FeatureRow key={f.id} repo={repo.path} f={f} />
        ))}
      </ul>
      {composing && (
        <div className={ui.scrim} onClick={() => setComposing(false)}>
          <form
            className={ui.sheet}
            onClick={(e) => e.stopPropagation()}
            onSubmit={(e) => {
              e.preventDefault();
              if (description.trim()) create.mutate();
            }}
          >
            <h2 className={ui.sheetTitle}>{t("newFeature")}</h2>
            <textarea className={ui.textarea} aria-label={t("describeLabel")} placeholder={t("describe")} value={description} onChange={(e) => setDescription(e.target.value)} autoFocus />
            {create.error && <span className={ui.bad}>{create.error.message}</span>}
            <span className={ui.actions}>
              <button type="button" className={ui.secondary} onClick={() => setComposing(false)}>
                {t("cancel")}
              </button>
              <button type="submit" className={ui.primary} disabled={!description.trim() || create.isPending}>
                {create.isPending ? t("creating") : t("create")}
              </button>
            </span>
          </form>
        </div>
      )}
      {choosing && (
        <div className={ui.scrim} onClick={() => setChoosing(false)}>
          <div className={ui.sheet} onClick={(e) => e.stopPropagation()}>
            <h2 className={ui.sheetTitle}>{t("repos")}</h2>
            {repos.map((r) => (
              <button
                key={r.path}
                className={r.path === repo.path ? `${ui.pick} ${ui.pickOn}` : ui.pick}
                onClick={() => {
                  pick(r.path);
                  setChoosing(false);
                }}
              >
                {r.path === repo.path && <Icon name="check" size={16} />}
                {r.name}
              </button>
            ))}
          </div>
        </div>
      )}
    </>
  );
}
