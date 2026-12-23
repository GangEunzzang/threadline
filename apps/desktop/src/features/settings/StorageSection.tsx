import type { RepoInfo } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { CAP_CHOICES_MB, KEEP_VIDEO_CHOICES, size, used, useCleanStorage, useSetStorageSettings, useStorage, withCurrent } from "../../entities/run";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import styles from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  | "title" | "usage" | "usageLabel" | "countOne" | "count" | "videos" | "kept" | "none" | "clean" | "cleaning" | "freed" | "nothing" | "keep" | "keepMeta" | "keepOne" | "keepMany"
  | "cap" | "capMeta" | "loading" | "help"
> = {
  en: {
    title: "Run storage",
    usage: "{total} of {cap}",
    usageLabel: "Storage used",
    countOne: "{n} run",
    count: "{n} runs",
    videos: "videos {size}",
    kept: "{n} kept",
    none: "No runs yet",
    clean: "Clean up now",
    cleaning: "Cleaning up…",
    freed: "Freed {size}",
    nothing: "Nothing to clean up",
    keep: "Keep videos",
    keepMeta: "Per screen. The newest failure and kept runs always keep theirs.",
    keepOne: "Newest run",
    keepMany: "Newest {n} runs",
    cap: "Size limit",
    capMeta: "Over it, the oldest videos go first, then the oldest runs.",
    loading: "Loading…",
    help: "For this repository only. Screenshots and steps stay when a video goes. Each screen’s newest pass and failure are never deleted.",
  },
  ko: {
    title: "실행 기록 저장 공간",
    usage: "{total} / {cap}",
    usageLabel: "사용 중인 공간",
    countOne: "실행 기록 {n}개",
    count: "실행 기록 {n}개",
    videos: "영상 {size}",
    kept: "보관 {n}개",
    none: "실행 기록이 없어요.",
    clean: "지금 정리",
    cleaning: "정리 중…",
    freed: "{size} 정리됨",
    nothing: "정리할 것이 없어요.",
    keep: "영상 보관",
    keepMeta: "화면마다 적용돼요. 마지막 실패와 보관한 실행의 영상은 항상 남겨요.",
    keepOne: "최근 1회",
    keepMany: "최근 {n}회",
    cap: "용량 한도",
    capMeta: "넘으면 오래된 영상부터, 그다음 오래된 실행 기록을 지워요.",
    loading: "불러오는 중…",
    help: "이 저장소에만 적용돼요. 영상이 지워져도 스크린샷과 단계는 남고, 화면별 마지막 통과와 실패는 지우지 않아요.",
  },
};

/** How much disk this repository's map runs take, and how much of them is kept. */
export function StorageSection({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const storage = useStorage(repo.path);
  const save = useSetStorageSettings(repo.path);
  const clean = useCleanStorage(repo.path);
  const v = storage.data;
  const s = v?.settings;
  const error = save.error ?? clean.error ?? storage.error;
  const busy = !v || save.isPending || clean.isPending;
  const summary = v
    ? v.runs === 0
      ? t("none")
      : [t.plural(v.runs, "countOne", "count", { n: v.runs }), t("videos", { size: size(v.video_bytes) }), v.pinned > 0 ? t("kept", { n: v.pinned }) : null].filter(Boolean).join(" · ")
    : t("loading");
  const result = clean.data ? (clean.data.freed ? t("freed", { size: size(clean.data.freed) }) : t("nothing")) : null;
  return (
    <section className={styles.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {error && (
        <Notice
          onDismiss={() => {
            save.reset();
            clean.reset();
          }}
        >
          {error.message}
        </Notice>
      )}
      <div className={styles.card}>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{v && s ? t("usage", { total: size(v.total_bytes), cap: size(s.cap_mb * 1024 ** 2) }) : t("loading")}</span>
            <span className={styles.rowMetaWrap} role="status">
              {summary}
              {result && ` · ${result}`}
            </span>
            {v && <progress className={styles.progress} max={100} value={used(v)} aria-label={t("usageLabel")} />}
          </span>
          <Button disabled={!v || busy || v.runs === 0} title={v && v.runs === 0 ? t("none") : undefined} onClick={() => clean.mutate()}>
            {clean.isPending ? t("cleaning") : t("clean")}
          </Button>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("keep")}</span>
            <span className={styles.rowMetaWrap}>{t("keepMeta")}</span>
          </span>
          <select className={styles.select} value={s?.keep_videos ?? 2} aria-label={t("keep")} disabled={busy} onChange={(e) => s && save.mutate({ ...s, keep_videos: Number(e.target.value) })}>
            {withCurrent(KEEP_VIDEO_CHOICES, s?.keep_videos ?? 2).map((n) => (
              <option key={n} value={n}>
                {n === 1 ? t("keepOne") : t("keepMany", { n })}
              </option>
            ))}
          </select>
        </div>
        <div className={styles.row}>
          <span className={styles.rowText}>
            <span className={styles.rowTitle}>{t("cap")}</span>
            <span className={styles.rowMetaWrap}>{t("capMeta")}</span>
          </span>
          <select className={styles.select} value={s?.cap_mb ?? 1024} aria-label={t("cap")} disabled={busy} onChange={(e) => s && save.mutate({ ...s, cap_mb: Number(e.target.value) })}>
            {withCurrent(CAP_CHOICES_MB, s?.cap_mb ?? 1024).map((mb) => (
              <option key={mb} value={mb}>
                {size(mb * 1024 ** 2)}
              </option>
            ))}
          </select>
        </div>
      </div>
      <p className={styles.help}>{t("help")}</p>
    </section>
  );
}
