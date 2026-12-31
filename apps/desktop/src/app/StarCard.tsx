import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useAllFinished } from "../features/work";
import { useT, type Dict } from "../shared/i18n";
import { keys } from "../shared/queryKeys";
import { due, FRESH, goodWork, later, STAR_URL, useStar } from "./star";
import styles from "./StarCard.module.css";

const text: Dict<"title" | "body" | "star" | "starring" | "open" | "later" | "close" | "thanks" | "thanksBody"> = {
  en: {
    title: "Enjoying Threadline?",
    body: "Threadline is open source. If it helped, a GitHub star helps other developers find it.",
    star: "Star on GitHub",
    starring: "Starring…",
    open: "Open GitHub",
    later: "Later",
    close: "Close",
    thanks: "Thank you for the star",
    thanksBody: "You’ve starred Threadline on GitHub.",
  },
  ko: {
    title: "Threadline이 도움이 됐나요?",
    body: "Threadline은 오픈소스예요. GitHub 별 하나가 다른 개발자들이 찾는 데 큰 도움이 돼요.",
    star: "GitHub에 별 주기",
    starring: "별 주는 중…",
    open: "GitHub 열기",
    later: "나중에",
    close: "닫기",
    thanks: "별을 주셔서 고마워요",
    thanksBody: "GitHub에서 Threadline에 별을 주셨어요.",
  },
};

/** Asks once a few pieces of work went well, and never on top of a feature being worked on. */
export function StarCard({ connected, busy }: { connected: boolean; busy: boolean }) {
  const t = useT(text);
  const queries = useQueryClient();
  const { ask, open, setOpen, setAsk } = useStar();
  const [now] = useState(Date.now);
  const finished = goodWork(useAllFinished(connected).flatMap((l) => l.data ?? []));
  const asking = !busy && due(ask, finished, now);
  const wanted = connected && (open || asking);
  const starred = useQuery({ queryKey: keys.star, queryFn: () => call("star.get"), enabled: wanted, staleTime: 60_000, retry: false });
  const give = useMutation({
    mutationFn: () => call("star.give"),
    onSuccess: (ok) => {
      if (!ok) return;
      setOpen(true);
      setAsk({ ...FRESH, done: true });
      queries.setQueryData(keys.star, true);
    },
  });
  const already = starred.data === true;
  useEffect(() => {
    if (asking && already) setAsk({ ...FRESH, done: true });
  }, [asking, already, setAsk]);

  if (!wanted || starred.isPending || (already && !open)) return null;

  const close = () => {
    setOpen(false);
    if (!ask.done && !already) setAsk(later(finished, Date.now()));
  };
  const onWeb = starred.data !== false || give.isError || give.data === false;
  const visit = async () => {
    await openUrl(STAR_URL);
    setAsk({ ...FRESH, done: true });
    setOpen(false);
  };

  return (
    <section className={styles.card} role="complementary" aria-label={t(already ? "thanks" : "title")}>
      <header className={styles.head}>
        <span className={already ? styles.starOn : styles.star}>
          <Icon name="star" />
        </span>
        <h2 className={styles.title}>{t(already ? "thanks" : "title")}</h2>
        <button className={styles.close} aria-label={t("close")} title={t("close")} onClick={close}>
          <Icon name="x" size={14} />
        </button>
      </header>
      <p className={styles.body}>{t(already ? "thanksBody" : "body")}</p>
      {!already && (
        <div className={styles.actions}>
          <Button kind="ghost" onClick={close}>{t("later")}</Button>
          <Button kind="primary" icon={<Icon name={onWeb ? "popOut" : "star"} size={14} />} disabled={give.isPending} onClick={() => (onWeb ? void visit() : give.mutate())}>
            {t(onWeb ? "open" : give.isPending ? "starring" : "star")}
          </Button>
        </div>
      )}
    </section>
  );
}
