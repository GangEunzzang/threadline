import type { CiSettings, MergeStyle, RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { CiProblemCard, useCi, useRefreshCi, useSetCi } from "../../entities/ci";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import styles from "./Settings.module.css";
import { Toggle } from "./Toggle";

const text: Dict<
  | "title" | "help" | "watch" | "watchOn" | "watchOff" | "auto" | "autoOn" | "autoOff" | "method" | "methodMeta" | "m_squash" | "m_merge" | "m_rebase"
  | "state" | "watching" | "watchingOne" | "none" | "checked" | "never" | "again" | "checking" | "loadFailed" | "retry"
> = {
  en: {
    title: "Pull request checks · {name}",
    help: "Threadline watches the remote CI of every open pull request you opened in this repository, also the ones opened outside Threadline. A failure comes with the failing step and the end of its log, ready to send to the session that can fix it; a pull request that becomes ready to merge is told the same way as a feature that needs you.",
    watch: "Watch the checks of my open pull requests",
    watchOn: "On. Read through the GitHub CLI, more often while checks run and rarely when nothing is open.",
    watchOff: "Off. Nothing is read for this repository.",
    auto: "Merge when checks pass and reviews are satisfied",
    autoOn: "On. A pull request of yours is merged once GitHub would let you merge it: checks passed, required reviews in, no conflicts, not a draft.",
    autoOff: "Off. Threadline tells you it is ready and you merge it.",
    method: "How to merge",
    methodMeta: "Only the ways this repository allows are offered.",
    m_squash: "Squash and merge",
    m_merge: "Merge commit",
    m_rebase: "Rebase and merge",
    state: "Watching now",
    watching: "{n} open pull requests",
    watchingOne: "{n} open pull request",
    none: "No open pull request of yours",
    checked: "checked {when}",
    never: "Not checked yet.",
    again: "Check now",
    checking: "Checking…",
    loadFailed: "Couldn’t read the checks for this repository.",
    retry: "Try again",
  },
  ko: {
    title: "PR 점검 · {name}",
    help: "이 저장소에서 내가 연 모든 열린 PR의 원격 CI를 지켜봐요. Threadline 밖에서 연 PR도요. 실패하면 실패한 단계와 로그 끝부분을 고칠 세션에 바로 보낼 수 있고, 병합할 수 있게 되면 내 차례인 기능처럼 알려 줘요.",
    watch: "내 열린 PR의 점검 지켜보기",
    watchOn: "켜짐 · GitHub CLI로 읽고, 점검이 도는 동안은 자주, 열린 PR이 없으면 드물게 확인",
    watchOff: "꺼짐 · 이 저장소에서는 아무것도 읽지 않음",
    auto: "점검 통과·리뷰 충족 시 병합",
    autoOn: "켜짐 · 점검 통과, 필수 리뷰 완료, 충돌 없음, 초안 아님 조건이 맞으면 내 PR을 병합",
    autoOff: "꺼짐 · 병합할 수 있게 되면 알려 주고 병합은 직접",
    method: "병합 방식",
    methodMeta: "이 저장소가 허용하는 방식만 보여요.",
    m_squash: "스쿼시 병합",
    m_merge: "병합 커밋",
    m_rebase: "리베이스 병합",
    state: "지금 지켜보는 PR",
    watching: "열린 PR {n}개",
    watchingOne: "열린 PR {n}개",
    none: "내 열린 PR 없음",
    checked: "{when} 확인",
    never: "아직 확인 안 함",
    again: "지금 확인",
    checking: "확인 중…",
    loadFailed: "이 저장소의 점검을 읽지 못했어요.",
    retry: "다시 시도",
  },
};

const ALL: MergeStyle[] = ["squash", "merge", "rebase"];

/** Per repository: whether the remote checks of your open pull requests are watched, and whether ready ones are merged. */
export function ChecksSection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const ci = useCi(repo.path);
  const save = useSetCi(repo.path);
  const refresh = useRefreshCi(repo.path);
  const v = ci.data;
  const set = (patch: Partial<CiSettings>) => v && save.mutate({ ...v.settings, ...patch });
  const methods = v && v.methods.length > 0 ? v.methods : ALL;
  const method = v?.settings.merge_method && methods.includes(v.settings.merge_method) ? v.settings.merge_method : (v?.method ?? methods[0] ?? "squash");
  const error = save.error ?? refresh.error;
  return (
    <section className={styles.section} aria-labelledby="checks-title">
      <h2 id="checks-title" className={styles.sectionTitle}>
        {t("title", { name: repo.name })}
      </h2>
      <p className={styles.help}>{t("help")}</p>
      {error && <Notice onDismiss={() => (save.reset(), refresh.reset())}>{error.message}</Notice>}
      {v?.settings.watch && v.problem && <CiProblemCard repo={repo} problem={v.problem} />}
      <div className={styles.card}>
        {ci.isPending && <div className={styles.skeleton} aria-hidden />}
        {ci.error && (
          <div className={styles.row}>
            <span className={`${styles.rowText} ${styles.rowBad}`}>{t("loadFailed")}</span>
            <Button onClick={() => void ci.refetch()}>{t("retry")}</Button>
          </div>
        )}
        {v && (
          <div className={styles.row}>
            <span className={styles.rowText}>
              <span className={styles.rowTitle}>{t("watch")}</span>
              <span className={styles.rowMetaWrap}>{t(v.settings.watch ? "watchOn" : "watchOff")}</span>
            </span>
            <Toggle on={v.settings.watch} onChange={(watch) => set({ watch })} label={t("watch")} disabled={save.isPending} />
          </div>
        )}
        {v?.settings.watch && (
          <>
            <div className={styles.row}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("auto")}</span>
                <span className={styles.rowMetaWrap}>{t(v.settings.auto_merge ? "autoOn" : "autoOff")}</span>
              </span>
              <Toggle on={v.settings.auto_merge} onChange={(auto_merge) => set({ auto_merge, auto_merge_asked: true })} label={t("auto")} disabled={save.isPending} />
            </div>
            {v.settings.auto_merge && (
              <div className={styles.row}>
                <span className={styles.rowText}>
                  <span className={styles.rowTitle}>{t("method")}</span>
                  <span className={styles.rowMetaWrap}>{t("methodMeta")}</span>
                </span>
                <select className={styles.select} value={method} onChange={(e) => set({ merge_method: e.target.value as MergeStyle })} aria-label={t("method")}>
                  {methods.map((m) => (
                    <option key={m} value={m}>
                      {t(`m_${m}`)}
                    </option>
                  ))}
                </select>
              </div>
            )}
            <div className={styles.row} aria-busy={refresh.isPending}>
              <span className={styles.rowText}>
                <span className={styles.rowTitle}>{t("state")}</span>
                <span className={styles.rowMetaWrap}>
                  {v.checked_ms ? `${v.prs.length > 0 ? t.plural(v.prs.length, "watchingOne", "watching") : t("none")} · ${t("checked", { when: ago(v.checked_ms) })}` : t("never")}
                </span>
              </span>
              <Button disabled={refresh.isPending} onClick={() => refresh.mutate()}>
                {refresh.isPending ? t("checking") : t("again")}
              </Button>
            </div>
          </>
        )}
      </div>
    </section>
  );
}
