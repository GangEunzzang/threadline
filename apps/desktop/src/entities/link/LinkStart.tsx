import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView, type LinkKind } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./Link.module.css";
import { linkName, shortUrl } from "./model";

const text: Dict<
  "pull_request" | "issue" | "link" | "looking" | "already" | "open" | "collected" | "start" | "another" | "starting" | "prNote" | "issueNote" | "plain" | "failed" | "settings" | "Pull_request" | "Issue" | "Link"
> = {
  en: {
    pull_request: "pull request",
    issue: "issue",
    link: "link",
    Pull_request: "Pull request",
    Issue: "Issue",
    Link: "Link",
    looking: "Looking for work tied to it…",
    already: "Already here",
    open: "Open",
    collected: "Collected",
    start: "Start from this {what}",
    another: "Start another from it",
    starting: "Starting…",
    prNote: "The feature's folder starts on top of the pull request's branch. Its title, text, open review comments and failing checks become the spec.",
    issueNote: "The issue becomes the spec, and the feature's pull request closes it.",
    plain: "A feature starts from a pull request or an issue. Attach other addresses under Links on a feature.",
    failed: "Couldn’t start from it: {error}",
    settings: "Open Settings",
  },
  ko: {
    pull_request: "PR",
    issue: "이슈",
    link: "링크",
    Pull_request: "PR",
    Issue: "이슈",
    Link: "링크",
    looking: "연결된 작업 찾는 중…",
    already: "이미 있는 작업",
    open: "열기",
    collected: "수집됨",
    start: "이 {what}에서 시작",
    another: "새로 하나 더 시작",
    starting: "시작하는 중…",
    prNote: "기능 폴더가 PR 브랜치 위에서 시작해요. 제목, 본문, 열린 리뷰 댓글, 실패한 점검이 스펙이 돼요.",
    issueNote: "이슈가 스펙이 되고, 기능의 PR이 이슈를 닫아요.",
    plain: "기능은 PR이나 이슈에서 시작해요. 다른 주소는 기능의 링크에 붙여 주세요.",
    failed: "여기서 시작하지 못했어요: {error}",
    settings: "설정 열기",
  },
};

const ICON: Record<LinkKind, "branch" | "comment" | "globe"> = { pull_request: "branch", issue: "comment", link: "globe" };

/** Shown when what was typed is a pull request or issue address or key: the work already tied to it, and a way to start from it. */
export function LinkStart({ repo, link, onStarted }: { repo: string; link: string; onStarted?: (f: FeatureView) => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const found = useQuery({ queryKey: ["links-find", repo, link.trim()], queryFn: () => call("links.find", { repo, query: link.trim() }), retry: false, staleTime: 15_000 });
  const start = useMutation({
    mutationFn: () => call("feature.from_link", { repo, url: link.trim() }),
    onSuccess: (f) => {
      client.setQueryData(keys.feature(repo, f.id), f);
      void client.invalidateQueries({ queryKey: keys.features(repo) });
      if (f.issue === null && !/^## /m.test(f.spec ?? "")) void call("spec.draft", { repo, id: f.id }).catch(() => undefined);
      onStarted?.(f);
      go({ name: "feature", id: f.id });
    },
  });
  if (found.isPending) return <p className={styles.cardNote}>{t("looking")}</p>;
  if (found.error || !found.data) return null;
  const { link: parsed, features, threads, can_start } = found.data;
  const some = features.length + threads.length > 0;
  const words = { pull_request: t("pull_request"), issue: t("issue"), link: t("link") };
  const title = [t(parsed.kind === "pull_request" ? "Pull_request" : parsed.kind === "issue" ? "Issue" : "Link"), parsed.key].filter(Boolean).join(" ");
  return (
    <section className={styles.card} aria-label={title}>
      <div className={styles.cardHead}>
        <Icon name={ICON[parsed.kind]} size={14} />
        <span className={styles.cardTitle}>{title}</span>
        {parsed.url && <span className={styles.cardUrl}>{shortUrl(parsed.url)}</span>}
      </div>
      {some && (
        <ul className={styles.found} aria-label={t("already")}>
          {features.map((f) => (
            <li key={f.id} className={styles.foundRow}>
              <span className={styles.foundId}>{f.id}</span>
              <span className={styles.foundTitle} title={f.title}>{f.title}</span>
              <Button kind={can_start ? "secondary" : "primary"} onClick={() => go({ name: "feature", id: f.id })}>
                {t("open")}
              </Button>
            </li>
          ))}
          {threads.map((th) => (
            <li key={th.id} className={styles.foundRow}>
              <span className={styles.foundId}>{t("collected")}</span>
              <span className={styles.foundTitle} title={th.title}>{th.title}</span>
              <Button kind="secondary" onClick={() => go({ name: "thread", id: th.id })}>
                {t("open")}
              </Button>
            </li>
          ))}
        </ul>
      )}
      <p className={styles.cardNote}>{!can_start ? t("plain") : parsed.kind === "pull_request" ? t("prNote") : t("issueNote")}</p>
      {start.error && (
        <Notice onDismiss={() => start.reset()} action={<Button kind="ghost" onClick={() => go({ name: "settings" })}>{t("settings")}</Button>}>
          {t("failed", { error: start.error.message })}
        </Notice>
      )}
      {can_start && (
        <div className={styles.cardActions}>
          <Button kind={features.length > 0 ? "secondary" : "primary"} icon={<Icon name="plus" size={14} />} onClick={() => start.mutate()} disabled={start.isPending}>
            {start.isPending ? t("starting") : features.length > 0 ? t("another") : t("start", { what: linkName({ ...parsed, key: null }, words) })}
          </Button>
        </div>
      )}
    </section>
  );
}
