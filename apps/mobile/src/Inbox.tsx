import { useQuery } from "@tanstack/react-query";
import type { RepoInfo } from "@threadline/api-client";
import { call } from "./api";
import { useT, type Dict } from "./i18n";
import { needOf } from "./model";
import { NeedCard } from "./NeedCard";
import ui from "./ui.module.css";

const text: Dict<"title" | "empty" | "emptyMeta" | "loadFailed" | "retry" | "loading"> = {
  en: {
    title: "Inbox",
    empty: "Nothing needs you",
    emptyMeta: "Questions, approvals and failures show up here.",
    loadFailed: "Couldn’t load the inbox.",
    retry: "Try again",
    loading: "Loading…",
  },
  ko: {
    title: "받은 일",
    empty: "확인할 일 없음",
    emptyMeta: "질문, 승인, 실패가 여기에 표시",
    loadFailed: "받은 일을 불러오지 못했어요.",
    retry: "다시 시도",
    loading: "불러오는 중…",
  },
};

export function Inbox({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const features = useQuery({ queryKey: ["features", repo.path], queryFn: () => call("features.list", { repo: repo.path }) });
  const items = (features.data ?? []).flatMap((f) => {
    const need = needOf(f);
    return need ? [{ f, need }] : [];
  });
  return (
    <>
      <div className={ui.head}>
        <h1 className={ui.title}>{t("title")}</h1>
      </div>
      <p className={ui.sub}>{repo.name}</p>
      {features.isLoading && <p className={ui.empty}>{t("loading")}</p>}
      {features.isError && (
        <div className={ui.error} role="alert">
          {t("loadFailed")}{" "}
          <button className={ui.secondary} onClick={() => void features.refetch()}>
            {t("retry")}
          </button>
        </div>
      )}
      {features.isSuccess && items.length === 0 && (
        <div className={ui.emptyBox}>
          <span className={ui.emptyTitle}>{t("empty")}</span>
          <span className={ui.emptyMeta}>{t("emptyMeta")}</span>
        </div>
      )}
      {items.map(({ f, need }) => (
        <NeedCard key={f.id} repo={repo.path} feature={f} need={need} />
      ))}
    </>
  );
}
