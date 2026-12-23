import type { AreaHealth, DocCheckReport, DocDraft, DocEntry, DocKind, DocsScore, FeatureId, GapKind, ScorePart } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { CappedList, Truncate } from "../../shared/ui";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { areaLabel } from "../../shared/areaLabel";
import { band, DRAFTABLE, draftArea, gapGroups, scoredDocs, withGaps, type GapGroup } from "./model";
import styles from "./Docs.module.css";

const text: Dict<
  | "title" | "ok" | "you" | "bad" | "scoredMap" | "scoredDomains" | "scoredFolders" | "scoredNone" | "breakdown" | "outOf"
  | "coverage" | "freshness" | "links" | "duplicates" | "orphans"
  | "unscored" | "unscoredStale" | "unscoredOutside" | "unscoredOutsideStale" | "scoredAll" | "scoredAllOutside" | "coverageDomains" | "coverageFolders" | "coverageDetail" | "coverageNone" | "freshnessDetail" | "linksDetail" | "linksNone" | "duplicatesDetail" | "orphansDetail"
  | "unitAreas" | "unitDomains" | "unitFolders" | "join2" | "join3" | "piece_no_docs" | "piece_no_overview" | "piece_no_reference" | "piece_no_how_to" | "groupMissing" | "groupStale" | "groupBroken" | "groupCopies" | "chooseAll" | "choose" | "draftChosen" | "draftChosenOne"
  | "gaps" | "noGaps" | "noGapsBody" | "no_docs" | "no_overview" | "no_reference" | "no_how_to" | "stale" | "staleOne" | "broken" | "brokenOne" | "duplicatesGap"
  | "draft" | "draftOverview" | "draftReference" | "draftHowTo" | "update" | "fixLinks" | "drafting" | "stop" | "tidy" | "brokenTitle" | "orphansTitle" | "anchor" | "areaScore" | "more" | "points" | "line" | "copyCommand" | "copied"
  | "rule_stale_pin" | "rule_missing_pin" | "rule_broken_link" | "rule_broken_anchor" | "rule_missing_file" | "rule_missing_symbol" | "rule_term" | "rule_banned" | "rule_heading_case"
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
    coverageDomains: "{n} of {total} domains have an overview, a reference and a how-to",
    coverageFolders: "{n} of {total} code folders have an overview, a reference and a how-to",
    coverageNone: "An overview, a reference and a how-to",
    unscored: "{scored} of {total} docs are scored. Agent rules, changelogs and repo files ({n}) are left out.",
    unscoredStale: "{scored} of {total} docs are scored. Agent rules, changelogs and repo files ({n}, {stale} of them possibly out of date) are left out.",
    unscoredOutside: "{scored} docs are scored: of {repo} in the repository and {outside} from Notion or Confluence, agent rules, changelogs and repo files ({n}) are left out.",
    unscoredOutsideStale: "{scored} docs are scored: of {repo} in the repository and {outside} from Notion or Confluence, agent rules, changelogs and repo files ({n}, {stale} of them possibly out of date) are left out.",
    scoredAll: "All {scored} docs are scored.",
    scoredAllOutside: "All {scored} docs are scored: {repo} in the repository and {outside} from Notion or Confluence.",
    freshnessDetail: "{bad} of {of} scored docs may be out of date",
    linksDetail: "{bad} of {of} links lead nowhere",
    linksNone: "No links between docs yet",
    duplicatesDetail: "{bad} of {of} scored docs look like copies",
    orphansDetail: "{bad} of {of} scored docs belong nowhere and nothing links to them",
    unitAreas: "Areas",
    unitDomains: "Domains",
    unitFolders: "Code folders",
    join2: "{a} or {b}",
    join3: "{a}, {b} or {c}",
    piece_no_docs: "docs",
    piece_no_overview: "overview",
    piece_no_reference: "reference",
    piece_no_how_to: "how-to",
    groupMissing: "{unit} with no {pieces}",
    groupStale: "{unit} with docs that may be out of date",
    groupBroken: "{unit} with broken links",
    groupCopies: "{unit} with docs that look like copies",
    chooseAll: "Choose all",
    choose: "Choose {name}",
    draftChosen: "Draft for the {n} chosen",
    draftChosenOne: "Draft for the 1 chosen",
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
    draftOverview: "Draft overview",
    draftReference: "Draft reference",
    draftHowTo: "Draft how-to",
    update: "Draft update",
    fixLinks: "Fix the links",
    points: "{n} of 100",
    line: "line {n}",
    copyCommand: "Copy the command",
    copied: "Copied",
    rule_stale_pin: "Pinned code changed",
    rule_missing_pin: "Pinned code is gone",
    rule_broken_link: "Broken link",
    rule_broken_anchor: "No such heading",
    rule_missing_file: "File not found",
    rule_missing_symbol: "Name not found in code",
    rule_term: "Wording",
    rule_banned: "Word to avoid",
    rule_heading_case: "Heading case",
    drafting: "Drafting…",
    stop: "Stop",
    tidy: "Review in Tidy",
    brokenTitle: "Broken links",
    orphansTitle: "Docs nothing links to",
    anchor: "No such heading",
    areaScore: "{name}: {score} of 100",
    more: "and {n} more",
    checkTitle: "Docs check",
    checkSummary: "{errors}, {warnings}",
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
    checkHint: "The same check can run in CI or before a push:",
    error: "Error",
    warning: "Warning",
  },
  ko: {
    title: "문서 상태",
    ok: "양호",
    you: "살펴볼 것 있음",
    bad: "손볼 것 많음",
    scoredMap: "지도 영역 {n}개의 점수를 모았어요",
    scoredDomains: "도메인 {n}개의 점수를 모았어요",
    scoredFolders: "코드 폴더 {n}개의 점수를 모았어요",
    scoredNone: "저장소 전체 점수",
    breakdown: "세부 점수",
    outOf: "{weight}점 중 {points}",
    coverage: "범위",
    freshness: "최신성",
    links: "링크",
    duplicates: "중복",
    orphans: "외딴 문서",
    coverageDetail: "영역 {total}개 중 {n}개에 설명·레퍼런스·방법 안내가 있어요",
    coverageDomains: "도메인 {total}개 중 {n}개에 설명·레퍼런스·방법 안내가 있어요",
    coverageFolders: "코드 폴더 {total}개 중 {n}개에 설명·레퍼런스·방법 안내가 있어요",
    coverageNone: "설명, 레퍼런스, 방법 안내",
    unscored: "문서 {total}개 중 {scored}개에 점수를 매겨요. 에이전트 규칙, 변경 기록, 저장소 파일 {n}개는 빼요.",
    unscoredStale: "문서 {total}개 중 {scored}개에 점수를 매겨요. 에이전트 규칙, 변경 기록, 저장소 파일 {n}개(그중 {stale}개는 오래됐을 수 있음)는 빼요.",
    unscoredOutside: "저장소 문서 {repo}개와 Notion·Confluence 문서 {outside}개 중 {scored}개에 점수를 매겨요. 에이전트 규칙, 변경 기록, 저장소 파일 {n}개는 빼요.",
    unscoredOutsideStale: "저장소 문서 {repo}개와 Notion·Confluence 문서 {outside}개 중 {scored}개에 점수를 매겨요. 에이전트 규칙, 변경 기록, 저장소 파일 {n}개(그중 {stale}개는 오래됐을 수 있음)는 빼요.",
    scoredAll: "문서 {scored}개 모두에 점수를 매겨요.",
    scoredAllOutside: "저장소 문서 {repo}개와 Notion·Confluence 문서 {outside}개, 모두 {scored}개에 점수를 매겨요.",
    freshnessDetail: "점수 매기는 문서 {of}개 중 {bad}개가 오래됐을 수 있어요",
    linksDetail: "링크 {of}개 중 {bad}개가 끊겼어요",
    linksNone: "아직 문서 사이 링크 없음",
    duplicatesDetail: "점수 매기는 문서 {of}개 중 {bad}개가 중복으로 보여요",
    orphansDetail: "점수 매기는 문서 {of}개 중 {bad}개는 소속도, 들어오는 링크도 없어요",
    unitAreas: "영역",
    unitDomains: "도메인",
    unitFolders: "코드 폴더",
    join2: "{a}와(과) {b}",
    join3: "{a}, {b}와(과) {c}",
    piece_no_docs: "문서",
    piece_no_overview: "설명",
    piece_no_reference: "레퍼런스",
    piece_no_how_to: "방법 안내",
    groupMissing: "{pieces}이(가) 없는 {unit}",
    groupStale: "오래된 문서가 있는 {unit}",
    groupBroken: "끊긴 링크가 있는 {unit}",
    groupCopies: "중복으로 보이는 문서가 있는 {unit}",
    chooseAll: "모두 선택",
    choose: "{name} 선택",
    draftChosen: "선택한 {n}개 초안 만들기",
    draftChosenOne: "선택한 1개 초안 만들기",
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
    draftOverview: "설명 초안",
    draftReference: "레퍼런스 초안",
    draftHowTo: "방법 안내 초안",
    update: "수정안 만들기",
    fixLinks: "링크 고치기",
    points: "{n}점",
    line: "{n}행",
    copyCommand: "명령 복사",
    copied: "복사했어요",
    rule_stale_pin: "고정한 코드가 바뀜",
    rule_missing_pin: "고정한 코드가 없어짐",
    rule_broken_link: "끊긴 링크",
    rule_broken_anchor: "없는 제목",
    rule_missing_file: "없는 파일",
    rule_missing_symbol: "코드에 없는 이름",
    rule_term: "용어",
    rule_banned: "피할 낱말",
    rule_heading_case: "제목 표기",
    drafting: "만드는 중…",
    stop: "멈추기",
    tidy: "정리에서 보기",
    brokenTitle: "끊긴 링크",
    orphansTitle: "아무 데서도 링크하지 않는 문서",
    anchor: "없는 제목",
    areaScore: "{name}: 100점 중 {score}",
    more: "외 {n}개",
    checkTitle: "문서 검사",
    checkSummary: "{errors}, {warnings}",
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
    checkHint: "같은 검사를 CI나 푸시 전에 돌릴 수 있어요.",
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

type GroupProps = {
  group: GapGroup;
  label: string;
  open: boolean;
  /** Whether the group's gaps are pieces an agent can draft, so areas can be chosen and drafted together. */
  draftable: boolean;
  busy: boolean;
  chooseAll: string;
  choose: (name: string) => string;
  chosenLabel: (n: number) => string;
  running: (name: string) => boolean;
  render: (g: GapGroup, a: AreaHealth, check: ReactNode) => ReactNode;
  onDraft: (names: string[]) => void;
};

/** Areas that lack the same thing, as one row that opens: the areas inside, weakest first, and one action for the chosen ones. */
function GapGroupRow({ group, label, open: initially, draftable, busy, chooseAll, choose, chosenLabel, running, render, onDraft }: GroupProps) {
  const [open, setOpen] = useState(initially);
  const [chosen, setChosen] = useState<string[]>([]);
  const many = draftable && group.areas.length > 1;
  const free = group.areas.filter((a) => !running(a.name)).map((a) => a.name);
  const picked = chosen.filter((n) => free.includes(n));
  const flip = (name: string) => setChosen(picked.includes(name) ? picked.filter((n) => n !== name) : [...picked, name]);
  return (
    <li className={styles.gapGroup} aria-label={label}>
      <button type="button" className={styles.gapGroupHead} aria-expanded={open} onClick={() => setOpen(!open)}>
        <span className={open ? styles.chevOpen : styles.chevShut} aria-hidden>
          <Icon name="chev" size={12} />
        </span>
        <span className={styles.gapGroupLabel}>{label}</span>
        <span className={styles.gapGroupCount}>{group.areas.length}</span>
      </button>
      {open && (
        <>
          {many && (
            <div className={styles.gapChoose}>
              <label className={styles.gapCheckAll}>
                <input type="checkbox" className={styles.gapCheck} checked={picked.length > 0 && picked.length === free.length} onChange={() => setChosen(picked.length === free.length ? [] : free)} />
                {chooseAll}
              </label>
              {picked.length > 0 && (
                <Button
                  disabled={busy}
                  onClick={() => {
                    onDraft(picked);
                    setChosen([]);
                  }}
                >
                  {chosenLabel(picked.length)}
                </Button>
              )}
            </div>
          )}
          <CappedList className={styles.gapAreas} items={group.areas} limit={8} step={16} render={(a: AreaHealth) => render(group, a, many ? <input type="checkbox" className={styles.gapCheck} aria-label={choose(a.name)} disabled={running(a.name)} checked={picked.includes(a.name)} onChange={() => flip(a.name)} /> : null)} />
        </>
      )}
    </li>
  );
}

const UNSCORED: DocKind[] = ["changelog", "agent", "meta"];

type Props = {
  check: DocCheckReport | null;
  checking: boolean;
  score: DocsScore;
  /** Every doc the score was worked out from: the repository's and the ones read from Notion or Confluence. */
  docs: DocEntry[];
  /** How many of `docs` were read from outside the repository. */
  outside: number;
  drafts: DocDraft[];
  busy: boolean;
  onOpen: (path: string) => void;
  onDraft: (area: string, need: GapKind) => void;
  onUpdate: (path: string) => void;
  onStop: (id: FeatureId) => void;
  onTidy: () => void;
};

/** The docs' score with its parts, each area's gaps with a way to draft what's missing, and the links and docs that lead nowhere. */
export function DocsHealth({ check, checking, score, docs, outside, drafts, busy, onOpen, onDraft, onUpdate, onStop, onTidy }: Props) {
  const [copied, setCopied] = useState(false);
  const lang = useLang((s) => s.lang);
  const t = useT(text);
  const tone = band(score.score);
  const title = (path: string) => docs.find((d) => d.path === path)?.title ?? path;
  const areas = withGaps(score.areas);
  const covered = score.areas.filter((a) => !a.gaps.some((g) => COVERAGE_GAPS.includes(g.kind))).length;
  const scored = score.areas.length === 0 ? t("scoredNone") : t(score.source === "domains" ? "scoredDomains" : score.source === "folders" ? "scoredFolders" : "scoredMap", { n: score.areas.length });
  const scoredCount = scoredDocs(score);
  const left = Math.max(0, docs.length - scoredCount);
  const leftStale = Math.min(left, docs.filter((d) => (d.obsolete || UNSCORED.includes(d.kind)) && d.stale).length);
  const counts = { scored: scoredCount, total: docs.length, repo: docs.length - outside, outside, n: left, stale: leftStale };
  const which = left === 0 ? (outside > 0 ? "scoredAllOutside" : "scoredAll") : outside > 0 ? (leftStale > 0 ? "unscoredOutsideStale" : "unscoredOutside") : leftStale > 0 ? "unscoredStale" : "unscored";
  const detail = (part: ScorePart, bad: number, of: number) => {
    switch (part) {
      case "coverage":
        return score.areas.length ? t(score.source === "domains" ? "coverageDomains" : score.source === "folders" ? "coverageFolders" : "coverageDetail", { n: covered, total: score.areas.length }) : t("coverageNone");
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
  const groups = gapGroups(areas);
  const unit = t(score.source === "domains" ? "unitDomains" : score.source === "folders" ? "unitFolders" : "unitAreas");
  const groupLabel = (g: GapGroup) => {
    const first = g.kinds[0];
    if (first === "stale") return t("groupStale", { unit });
    if (first === "broken") return t("groupBroken", { unit });
    if (first === "duplicates") return t("groupCopies", { unit });
    const [a = "", b = "", c = ""] = g.kinds.map((k) => t(`piece_${k}` as "piece_no_docs"));
    return t("groupMissing", { unit, pieces: g.kinds.length === 1 ? a : g.kinds.length === 2 ? t("join2", { a, b }) : t("join3", { a, b, c }) });
  };
  const actionFor = (a: AreaHealth, kind: GapKind, docsOf: string[]) => {
    const running = drafting(a.name);
    if (kind === "duplicates")
      return (
        <Button kind="ghost" onClick={onTidy}>
          {t("tidy")}
        </Button>
      );
    if (running) return null;
    if (kind === "stale" && docsOf.length === 1)
      return (
        <Button kind="ghost" disabled={busy} onClick={() => docsOf[0] && onUpdate(docsOf[0])}>
          {t("update")}
        </Button>
      );
    if (!DRAFTABLE.includes(kind)) return null;
    return (
      <Button kind="ghost" disabled={busy} onClick={() => onDraft(a.name, kind)}>
        {t(kind === "stale" ? "update" : kind === "broken" ? "fixLinks" : kind === "no_overview" ? "draftOverview" : kind === "no_reference" ? "draftReference" : kind === "no_how_to" ? "draftHowTo" : "draft")}
      </Button>
    );
  };
  const areaRow = (g: GapGroup, a: AreaHealth, check: ReactNode) => {
    const running = drafting(a.name);
    const gaps = a.gaps.filter((x) => g.kinds.includes(x.kind));
    const linked = gaps.flatMap((x) => x.docs);
    return (
      <li key={a.name} className={styles.gapRow} aria-label={t("areaScore", { name: a.name, score: a.score })}>
        {check}
        <span className={styles.areaName}>
          <Truncate>{areaLabel(a.name, lang)}</Truncate>
        </span>
        <span className={styles.gapText}>
          {linked.length > 0 && (
            <>
              <span className={styles.gapLabel}>{gapLabel(g.kinds[0] ?? "stale", linked.length)}</span>
              <span className={styles.gapDocs}>
                {linked.slice(0, 2).map((p) => (
                  <button key={p} className={styles.gapDoc} title={title(p)} onClick={() => onOpen(p)}>
                    {title(p)}
                  </button>
                ))}
                {linked.length > 2 && <span className={styles.muted}>{t("more", { n: linked.length - 2 })}</span>}
              </span>
            </>
          )}
        </span>
        <span className={styles.areaScore}>
          <span className={`${styles.bandDot} ${styles[`band_${band(a.score)}`]}`} aria-hidden />
          {t("points", { n: a.score })}
        </span>
        <span className={styles.gapActions}>
          {running ? (
            <>
              <span className={styles.working}>{t("drafting")}</span>
              <Button kind="ghost" onClick={() => onStop(running.feature)}>
                {t("stop")}
              </Button>
            </>
          ) : (
            gaps.map((x) => <span key={x.kind}>{actionFor(a, x.kind, x.docs)}</span>)
          )}
        </span>
      </li>
    );
  };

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
        {docs.length > 0 && (
          <p className={styles.muted} data-testid="docs-unscored">
            {t(which, counts)}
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
                <span className={styles.partDetail} title={detail(key, p.bad, p.of)}>{detail(key, p.bad, p.of)}</span>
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
          <ul className={styles.gapGroups}>
            {groups.map((g) => (
              <GapGroupRow key={g.id} group={g} label={groupLabel(g)} open={groups.length === 1 || g.areas.length <= 3} render={areaRow} chosenLabel={(n) => t.plural(n, "draftChosenOne", "draftChosen")} chooseAll={t("chooseAll")} choose={(name) => t("choose", { name: areaLabel(name, lang) })} busy={busy} draftable={g.kinds.every((k) => DRAFTABLE.includes(k)) && g.kinds[0] !== "stale" && g.kinds[0] !== "broken"} running={(name) => !!drafting(name)} onDraft={(names) => names.forEach((name) => g.kinds.forEach((k) => onDraft(name, k)))} />
            ))}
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
              {t("checkSummary", { errors: t.plural(check.errors, "errorsOne", "errors"), warnings: t.plural(check.warnings, "warningsOne", "warnings") })}
              {checking ? ` · ${t("checking")}` : ""}
            </p>
            <CappedList
              className={styles.plainList}
              items={check.findings}
              limit={8}
              step={24}
              render={(f, i) => (
                <li key={`${f.doc}:${f.line}:${f.rule}:${i}`}>
                  <button className={styles.listRow} onClick={() => onOpen(f.doc)} title={`${title(f.doc)} · ${f.message}`}>
                    <span className={`${styles.bandDot} ${f.level === "error" ? styles.band_bad : styles.band_you}`} aria-label={t(f.level)} />
                    <span className={styles.findingDoc}>{title(f.doc)}</span>
                    <span className={styles.ellipsis}>{f.message}</span>
                    <span className={styles.rowMeta}>
                      {t(`rule_${f.rule}` as "rule_term")} · {t("line", { n: f.line })}
                    </span>
                  </button>
                </li>
              )}
            />
          </>
        )}
        <p className={styles.checkHint}>
          {t("checkHint")}
          <button
            type="button"
            className={styles.command}
            aria-label={copied ? t("copied") : t("copyCommand")}
            title={copied ? t("copied") : t("copyCommand")}
            onClick={() => void navigator.clipboard.writeText("threadline docs check").then(() => setCopied(true))}
          >
            <code>threadline docs check</code>
            <Icon name={copied ? "check" : "copy"} size={12} />
          </button>
        </p>
      </section>

      {score.broken.length > 0 && !check?.findings.some((f) => f.rule === "broken_link" || f.rule === "broken_anchor") && (
        <section className={styles.healthSection} aria-label={t("brokenTitle")}>
          <h2 className={styles.healthH2}>
            {t("brokenTitle")} <span className={styles.navCount}>{score.broken.length}</span>
          </h2>
          <ul className={styles.plainList}>
            {score.broken.slice(0, 8).map((b) => (
              <li key={`${b.doc}:${b.line}:${b.target}`}>
                <button className={styles.listRow} onClick={() => onOpen(b.doc)} title={b.target}>
                  <span className={styles.ellipsis}>{title(b.doc)}</span>
                  <Truncate middle className={styles.rowCode}>{b.target}</Truncate>
                  <span className={styles.rowMeta}>{b.anchor ? t("anchor") : t("line", { n: b.line })}</span>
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
          <CappedList
            className={styles.plainList}
            items={score.orphans}
            limit={8}
            step={24}
            render={(p) => (
              <li key={p}>
                <button className={styles.listRow} onClick={() => onOpen(p)} title={p}>
                  <span className={styles.ellipsis}>{title(p)}</span>
                  <Truncate middle className={styles.rowCode}>{p}</Truncate>
                </button>
              </li>
            )}
          />
        </section>
      )}
    </div>
  );
}
