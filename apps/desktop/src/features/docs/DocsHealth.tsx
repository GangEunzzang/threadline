import type { AreaHealth, DocCheckReport, DocDraft, DocEntry, DocKind, DocsScore, FeatureId, GapKind, ScorePart } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useLayoutEffect, useRef } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { band, DRAFTABLE, draftArea, withGaps } from "./model";
import styles from "./Docs.module.css";

const text: Dict<
  | "title" | "ok" | "you" | "bad" | "scoredMap" | "scoredDomains" | "scoredFolders" | "scoredNone" | "breakdown" | "outOf"
  | "coverage" | "freshness" | "links" | "duplicates" | "orphans"
  | "unscored" | "unscoredStale" | "coverageDetail" | "coverageNone" | "freshnessDetail" | "linksDetail" | "linksNone" | "duplicatesDetail" | "orphansDetail"
  | "gaps" | "noGaps" | "noGapsBody" | "no_docs" | "no_overview" | "no_reference" | "no_how_to" | "stale" | "staleOne" | "broken" | "brokenOne" | "duplicatesGap"
  | "draft" | "drafting" | "stop" | "tidy" | "brokenTitle" | "orphansTitle" | "anchor" | "areaScore" | "more"
  | "errorsOne" | "errors" | "warningsOne" | "warnings" | "docsOne" | "docsN" | "pinsOne" | "pinsN" | "checkTitle" | "checkSummary" | "checking" | "checkClean" | "checkHint" | "error" | "warning"
> = {
  en: {
    title: "Docs health",
    ok: "Healthy",
    you: "Needs attention",
    bad: "Needs work",
    scoredMap: "Scored per map area, {n} areas",
    scoredDomains: "Scored per domain, {n} domains",
    scoredFolders: "Scored per code folder, {n} folders",
    scoredNone: "Scored over the whole repository",
    breakdown: "Breakdown",
    outOf: "{points} of {weight}",
    coverage: "Coverage",
    freshness: "Freshness",
    links: "Links",
    duplicates: "Copies",
    orphans: "Orphans",
    coverageDetail: "{n} of {total} areas have an overview, a reference and a how-to",
    coverageNone: "An overview, a reference and a how-to",
    unscored: "{scored} of {total} docs are scored. Agent rules, changelogs and repo files ({n}) are left out.",
    unscoredStale: "{scored} of {total} docs are scored. Agent rules, changelogs and repo files ({n}, {stale} of them possibly out of date) are left out.",
    freshnessDetail: "{bad} of {of} scored docs may be out of date",
    linksDetail: "{bad} of {of} links lead nowhere",
    linksNone: "No links between docs yet",
    duplicatesDetail: "{bad} of {of} docs look like copies",
    orphansDetail: "{bad} of {of} docs belong nowhere and nothing links to them",
    gaps: "Gaps",
    noGaps: "No gaps",
    noGapsBody: "Every area has an overview, a reference and a how-to, and nothing is stale or broken.",
    no_docs: "No docs",
    no_overview: "No overview",
    no_reference: "No reference",
    no_how_to: "No how-to",
    stale: "{n} stale",
    staleOne: "1 stale",
    broken: "{n} with broken links",
    brokenOne: "1 with broken links",
    duplicatesGap: "{n} look like copies",
    draft: "Draft this",
    drafting: "Drafting…",
    stop: "Stop",
    tidy: "Review in Tidy",
    brokenTitle: "Broken links",
    orphansTitle: "Docs nothing links to",
    anchor: "No such heading",
    areaScore: "{name}: {score} of 100",
    more: "and {n} more",
    checkTitle: "Docs check",
    checkSummary: "{errors}, {warnings} in {docs} · {pins}",
    errorsOne: "1 error",
    errors: "{n} errors",
    warningsOne: "1 warning",
    warnings: "{n} warnings",
    docsOne: "1 doc",
    docsN: "{n} docs",
    pinsOne: "1 pinned paragraph",
    pinsN: "{n} pinned paragraphs",
    checking: "Checking…",
    checkClean: "No problems in {docs} docs and {pins} pinned paragraphs.",
    checkHint: "The same check runs with threadline docs check, in CI or before a push.",
    error: "Error",
    warning: "Warning",
  },
  ko: {
    title: "문서 상태",
    ok: "양호",
    you: "살펴볼 것 있음",
    bad: "손볼 것 많음",
    scoredMap: "지도 영역별 점수, 영역 {n}개",
    scoredDomains: "도메인별 점수, 도메인 {n}개",
    scoredFolders: "코드 폴더별 점수, 폴더 {n}개",
    scoredNone: "저장소 전체 점수",
    breakdown: "세부 점수",
    outOf: "{weight}점 중 {points}",
    coverage: "범위",
    freshness: "최신성",
    links: "링크",
    duplicates: "중복",
    orphans: "외딴 문서",
    coverageDetail: "영역 {total}개 중 {n}개에 설명·레퍼런스·방법 안내가 있어요",
    coverageNone: "설명, 레퍼런스, 방법 안내",
    unscored: "문서 {total}개 중 {scored}개에 점수를 매겨요. 에이전트 규칙, 변경 기록, 저장소 파일 {n}개는 빼요.",
    unscoredStale: "문서 {total}개 중 {scored}개에 점수를 매겨요. 에이전트 규칙, 변경 기록, 저장소 파일 {n}개(그중 {stale}개는 오래됐을 수 있음)는 빼요.",
    freshnessDetail: "점수 매기는 문서 {of}개 중 {bad}개가 오래됐을 수 있어요",
    linksDetail: "링크 {of}개 중 {bad}개가 끊겼어요",
    linksNone: "아직 문서 사이 링크 없음",
    duplicatesDetail: "문서 {of}개 중 {bad}개가 중복으로 보여요",
    orphansDetail: "문서 {of}개 중 {bad}개는 소속도, 들어오는 링크도 없어요",
    gaps: "빈칸",
    noGaps: "빈칸 없음",
    noGapsBody: "모든 영역에 설명, 레퍼런스, 방법 안내가 있고 오래되거나 끊긴 곳이 없어요.",
    no_docs: "문서 없음",
    no_overview: "설명 없음",
    no_reference: "레퍼런스 없음",
    no_how_to: "방법 안내 없음",
    stale: "오래됨 {n}",
    staleOne: "오래됨 1",
    broken: "끊긴 링크 있는 문서 {n}",
    brokenOne: "끊긴 링크 있는 문서 1",
    duplicatesGap: "중복으로 보임 {n}",
    draft: "초안 만들기",
    drafting: "만드는 중…",
    stop: "멈추기",
    tidy: "정리에서 보기",
    brokenTitle: "끊긴 링크",
    orphansTitle: "아무 데서도 링크하지 않는 문서",
    anchor: "없는 제목",
    areaScore: "{name}: 100점 중 {score}",
    more: "외 {n}개",
    checkTitle: "문서 검사",
    checkSummary: "{docs}에서 {errors}, {warnings} · {pins}",
    errorsOne: "오류 1",
    errors: "오류 {n}",
    warningsOne: "경고 1",
    warnings: "경고 {n}",
    docsOne: "문서 1개",
    docsN: "문서 {n}개",
    pinsOne: "고정 문단 1개",
    pinsN: "고정 문단 {n}개",
    checking: "검사하는 중…",
    checkClean: "문서 {docs}개와 고정 문단 {pins}개에 문제 없음",
    checkHint: "같은 검사를 threadline docs check로 CI나 push 전에 돌릴 수 있어요.",
    error: "오류",
    warning: "경고",
  },
};

const PART_ORDER: ScorePart[] = ["coverage", "freshness", "links", "duplicates", "orphans"];
const COVERAGE_GAPS: GapKind[] = ["no_docs", "no_overview", "no_reference", "no_how_to"];

function Bar({ value }: { value: number }) {
  const ref = useRef<HTMLSpanElement>(null);
  useLayoutEffect(() => {
    ref.current?.style.setProperty("--fill", `${Math.max(0, Math.min(1, value)) * 100}%`);
  }, [value]);
  return (
    <span className={styles.bar} aria-hidden>
      <span ref={ref} className={styles.barFill} />
    </span>
  );
}

const UNSCORED: DocKind[] = ["changelog", "agent", "meta"];

type Props = {
  check: DocCheckReport | null;
  checking: boolean;
  score: DocsScore;
  docs: DocEntry[];
  drafts: DocDraft[];
  busy: boolean;
  onOpen: (path: string) => void;
  onDraft: (area: string, need: GapKind) => void;
  onStop: (id: FeatureId) => void;
  onTidy: () => void;
};

/** The docs' score with its parts, each area's gaps with a way to draft what's missing, and the links and docs that lead nowhere. */
export function DocsHealth({ check, checking, score, docs, drafts, busy, onOpen, onDraft, onStop, onTidy }: Props) {
  const t = useT(text);
  const tone = band(score.score);
  const title = (path: string) => docs.find((d) => d.path === path)?.title ?? path;
  const areas = withGaps(score.areas);
  const covered = score.areas.filter((a) => !a.gaps.some((g) => COVERAGE_GAPS.includes(g.kind))).length;
  const scored = score.areas.length === 0 ? t("scoredNone") : t(score.source === "domains" ? "scoredDomains" : score.source === "folders" ? "scoredFolders" : "scoredMap", { n: score.areas.length });
  const left = docs.filter((d) => d.obsolete || UNSCORED.includes(d.kind));
  const leftStale = left.filter((d) => d.stale).length;
  const counts = { scored: docs.length - left.length, total: docs.length, n: left.length, stale: leftStale };
  const detail = (part: ScorePart, bad: number, of: number) => {
    switch (part) {
      case "coverage":
        return score.areas.length ? t("coverageDetail", { n: covered, total: score.areas.length }) : t("coverageNone");
      case "freshness":
        return t("freshnessDetail", { bad, of });
      case "links":
        return of ? t("linksDetail", { bad, of }) : t("linksNone");
      case "duplicates":
        return t("duplicatesDetail", { bad, of });
      default:
        return t("orphansDetail", { bad, of });
    }
  };
  const gapLabel = (kind: GapKind, n: number) => {
    if (kind === "stale") return t.plural(n, "staleOne", "stale");
    if (kind === "broken") return t.plural(n, "brokenOne", "broken");
    if (kind === "duplicates") return t("duplicatesGap", { n });
    return t(kind);
  };
  const drafting = (area: string) => drafts.find((d) => draftArea(d.doc) === area && d.state === "drafting") ?? null;

  return (
    <div className={styles.healthView} aria-label={t("title")}>
      <header className={styles.healthHead}>
        <h1 className={styles.healthTitle}>{t("title")}</h1>
        <div className={styles.healthScoreRow}>
          <span className={styles.healthScore}>{score.score}</span>
          <span className={styles.healthOf}>/ 100</span>
          <span className={styles.healthBand}>
            <span className={`${styles.bandDot} ${styles[`band_${tone}`]}`} aria-hidden />
            {t(tone)}
          </span>
        </div>
        <p className={styles.muted}>{scored}</p>
        {left.length > 0 && (
          <p className={styles.muted} data-testid="docs-unscored">
            {t(leftStale > 0 ? "unscoredStale" : "unscored", counts)}
          </p>
        )}
      </header>

      <section className={styles.healthSection} aria-label={t("breakdown")}>
        <h2 className={styles.healthH2}>{t("breakdown")}</h2>
        <ul className={styles.parts}>
          {PART_ORDER.map((key) => {
            const p = score.parts.find((x) => x.part === key);
            if (!p) return null;
            return (
              <li key={key} className={styles.part}>
                <span className={styles.partLabel}>{t(key)}</span>
                <Bar value={p.weight ? p.points / p.weight : 0} />
                <span className={styles.partPoints}>{t("outOf", { points: p.points, weight: p.weight })}</span>
                <span className={styles.partDetail}>{detail(key, p.bad, p.of)}</span>
              </li>
            );
          })}
        </ul>
      </section>

      <section className={styles.healthSection} aria-label={t("gaps")}>
        <h2 className={styles.healthH2}>{t("gaps")}</h2>
        {areas.length === 0 ? (
          <div className={styles.healthEmpty}>
            <Icon name="check" size={14} />
            <span>
              <strong>{t("noGaps")}</strong> · {t("noGapsBody")}
            </span>
          </div>
        ) : (
          <ul className={styles.areas}>
            {areas.map((a: AreaHealth) => {
              const running = drafting(a.name);
              return (
                <li key={a.name} className={styles.area} aria-label={t("areaScore", { name: a.name, score: a.score })}>
                  <div className={styles.areaTop}>
                    <span className={`${styles.bandDot} ${styles[`band_${band(a.score)}`]}`} aria-hidden />
                    <span className={styles.areaName} title={a.name}>
                      {a.name}
                    </span>
                    <span className={styles.areaScore}>{a.score}</span>
                  </div>
                  <ul className={styles.gapList}>
                    {a.gaps.map((g) => (
                      <li key={g.kind} className={styles.gapRow}>
                        <span className={styles.gapText}>
                          {gapLabel(g.kind, g.docs.length)}
                          {g.docs.length > 0 && (
                            <span className={styles.gapDocs}>
                              {g.docs.slice(0, 2).map((p) => (
                                <button key={p} className={styles.gapDoc} title={p} onClick={() => onOpen(p)}>
                                  {title(p)}
                                </button>
                              ))}
                              {g.docs.length > 2 && <span className={styles.muted}>{t("more", { n: g.docs.length - 2 })}</span>}
                            </span>
                          )}
                        </span>
                        <span className={styles.gapAction}>
                          {g.kind === "duplicates" ? (
                            <Button kind="ghost" onClick={onTidy}>
                              {t("tidy")}
                            </Button>
                          ) : running ? (
                            <>
                              <span className={styles.working}>{t("drafting")}</span>
                              <Button kind="ghost" onClick={() => onStop(running.feature)}>
                                {t("stop")}
                              </Button>
                            </>
                          ) : (
                            DRAFTABLE.includes(g.kind) && (
                              <Button disabled={busy} onClick={() => onDraft(a.name, g.kind)}>
                                {t("draft")}
                              </Button>
                            )
                          )}
                        </span>
                      </li>
                    ))}
                  </ul>
                </li>
              );
            })}
          </ul>
        )}
      </section>

      <section className={styles.healthSection} aria-label={t("checkTitle")}>
        <h2 className={styles.healthH2}>{t("checkTitle")}</h2>
        {!check ? (
          <p className={styles.muted}>{t("checking")}</p>
        ) : check.findings.length === 0 ? (
          <div className={styles.healthEmpty}>
            <Icon name="check" size={14} />
            <span>{t("checkClean", { docs: check.docs, pins: check.pins })}</span>
          </div>
        ) : (
          <>
            <p className={styles.muted}>
              {t("checkSummary", { errors: t.plural(check.errors, "errorsOne", "errors"), warnings: t.plural(check.warnings, "warningsOne", "warnings"), docs: t.plural(check.docs, "docsOne", "docsN"), pins: t.plural(check.pins, "pinsOne", "pinsN") })}
              {checking ? ` · ${t("checking")}` : ""}
            </p>
            <ul className={styles.plainList}>
              {check.findings.slice(0, 60).map((f, i) => (
                <li key={`${f.doc}:${f.line}:${f.rule}:${i}`}>
                  <button className={styles.listRow} onClick={() => onOpen(f.doc)} title={`${f.doc}:${f.line}`}>
                    <span className={`${styles.bandDot} ${f.level === "error" ? styles.band_bad : styles.band_you}`} aria-label={t(f.level)} />
                    <span className={styles.findingDoc}>{title(f.doc)}</span>
                    <span className={styles.ellipsis}>{f.message}</span>
                    <span className={styles.rowMeta}>
                      {f.rule.replace(/_/g, "-")} · :{f.line}
                    </span>
                  </button>
                </li>
              ))}
            </ul>
          </>
        )}
        <p className={styles.muted}>{t("checkHint")}</p>
      </section>

      {score.broken.length > 0 && (
        <section className={styles.healthSection} aria-label={t("brokenTitle")}>
          <h2 className={styles.healthH2}>
            {t("brokenTitle")} <span className={styles.navCount}>{score.broken.length}</span>
          </h2>
          <ul className={styles.plainList}>
            {score.broken.slice(0, 40).map((b) => (
              <li key={`${b.doc}:${b.line}:${b.target}`}>
                <button className={styles.listRow} onClick={() => onOpen(b.doc)} title={`${b.doc}:${b.line}`}>
                  <span className={styles.ellipsis}>{title(b.doc)}</span>
                  <code className={styles.rowCode}>{b.target}</code>
                  <span className={styles.rowMeta}>{b.anchor ? t("anchor") : `:${b.line}`}</span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {score.orphans.length > 0 && (
        <section className={styles.healthSection} aria-label={t("orphansTitle")}>
          <h2 className={styles.healthH2}>
            {t("orphansTitle")} <span className={styles.navCount}>{score.orphans.length}</span>
          </h2>
          <ul className={styles.plainList}>
            {score.orphans.slice(0, 40).map((p) => (
              <li key={p}>
                <button className={styles.listRow} onClick={() => onOpen(p)} title={p}>
                  <span className={styles.ellipsis}>{title(p)}</span>
                  <code className={styles.rowCode}>{p}</code>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}
