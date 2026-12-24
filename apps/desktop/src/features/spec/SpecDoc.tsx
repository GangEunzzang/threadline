import { useQuery } from "@tanstack/react-query";
import { DecisionsHere } from "../../entities/decision";
import { doneWhenOf } from "../../entities/feature";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useMemo, useState, type ReactNode } from "react";
import { iaText, mapScreens, saysNoScreens, ScreenShot, specScreens, specSection, useFeatureScreens, useMapView } from "../../entities/ia";
import { useFeatureScreenRuns } from "../../entities/map";
import { RulesHere } from "../../entities/rule";
import { useLang, useT, type Dict } from "../../shared/i18n";
import { Markdown } from "../../shared/Markdown";
import { parseInline, type Inline } from "../../shared/parseMarkdown";
import { plainText } from "../../shared/plainText";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { relativeTime } from "../../shared/time";
import { CappedList } from "../../shared/ui";
import { diffLines, parseSpec, specVersions, type SpecVersion } from "./model";
import styles from "./SpecDoc.module.css";

const text: Dict<
  | "doneWhen" | "met" | "noReport" | "screens" | "newScreen" | "noScreens" | "screensNone" | "journeys" | "history" | "v" | "request" | "agent"
  | "person" | "approved" | "current" | "back" | "changes" | "noChanges" | "rail" | "versionOf" | "passed" | "openScreen" | "done" | "partial" | "todo"
  | "emptyTitle" | "emptyApproved" | "emptyDraft" | "noCriteria" | "count" | "left" | "allMet"
> = {
  en: {
    doneWhen: "Done when",
    met: "{done} of {total}",
    noReport: "No report yet.",
    screens: "Screens",
    newScreen: "New",
    noScreens: "No screens named yet.",
    screensNone: "This feature changes no screens.",
    journeys: "Journeys",
    history: "History",
    v: "v{n}",
    request: "Request",
    agent: "Drafted by the agent",
    person: "Edited",
    approved: "Approved",
    current: "Current",
    back: "Back to the spec",
    changes: "v{n} → current",
    noChanges: "Same as the current spec",
    rail: "About this spec",
    versionOf: "Version {n}",
    passed: "{done} of {total} steps",
    openScreen: "Open {name}",
    done: "Done",
    partial: "Partly done",
    todo: "Not done",
    emptyTitle: "This spec has only a title",
    emptyApproved: "Nothing was written under it before it was approved, so the agent works from the title and what you say in the chat.",
    emptyDraft: "Switch to Edit to write what it should do and how you’ll know it’s done, or ask the agent in the chat to draft it.",
    noCriteria: "This spec has no done-when items.",
    count: "{n} items",
    left: "{n} not met yet",
    allMet: "Every item is met.",
  },
  ko: {
    doneWhen: "완료 조건",
    met: "{total}개 중 {done}개",
    noReport: "아직 보고가 없어요.",
    screens: "화면",
    newScreen: "새 화면",
    noScreens: "아직 정한 화면이 없어요.",
    screensNone: "이 기능은 화면을 바꾸지 않아요.",
    journeys: "사용 흐름",
    history: "이력",
    v: "v{n}",
    request: "요청",
    agent: "에이전트 초안",
    person: "수정",
    approved: "승인됨",
    current: "현재",
    back: "스펙으로 돌아가기",
    changes: "v{n} → 현재",
    noChanges: "현재 스펙과 같음",
    rail: "스펙 정보",
    versionOf: "버전 {n}",
    passed: "{total}단계 중 {done}단계",
    openScreen: "{name} 열기",
    done: "완료",
    partial: "일부 완료",
    todo: "미완료",
    emptyTitle: "제목만 있는 스펙",
    emptyApproved: "본문 없이 승인돼서, 에이전트는 제목과 채팅 내용만 보고 작업해요.",
    emptyDraft: "편집에서 무엇을 만들지와 완료 조건을 적거나, 채팅에서 에이전트에게 초안을 요청하세요.",
    noCriteria: "스펙에 완료 조건이 없어요.",
    count: "{n}개",
    left: "아직 충족하지 못한 {n}개",
    allMet: "모두 충족했어요.",
  },
};

const headings: Dict<"problem" | "who" | "doneWhen" | "outOfScope" | "screens" | "journeys" | "risks" | "decisions" | "sharedApi" | "byRepo"> = {
  en: { problem: "Problem", who: "Who it’s for", doneWhen: "Done when", outOfScope: "Out of scope", screens: "Screens", journeys: "Journeys", risks: "Risks", decisions: "Decisions", sharedApi: "Shared API", byRepo: "Work by repository" },
  ko: { problem: "문제", who: "대상", doneWhen: "완료 조건", outOfScope: "범위 밖", screens: "화면", journeys: "사용 흐름", risks: "위험", decisions: "결정", sharedApi: "공유 API", byRepo: "저장소별 작업" },
};

const STANDARD: Record<string, keyof (typeof headings)["en"]> = {
  problem: "problem",
  "who it's for": "who",
  "who its for": "who",
  "done when": "doneWhen",
  "out of scope": "outOfScope",
  screens: "screens",
  journeys: "journeys",
  risks: "risks",
  decisions: "decisions",
  "shared api": "sharedApi",
  "work by repository": "byRepo",
};

/** The spec template's own headings, which the app wrote and can show in the reader's language. */
function standardHeading(heading: string) {
  return STANDARD[heading.toLowerCase().replace(/[’`]/g, "'").replace(/:$/, "").trim()];
}

const withoutTaskBoxes = (body: string) => body.replace(/^(\s*(?:[-*+]|\d+\.)\s+)\[[ xX]\]\s+/gm, "$1");

/** A "Screens" line that names a screen, as opposed to a sentence about screens. */
function namesScreen(item: string): boolean {
  const name = item.replace(/^new\s*:\s*/i, "").trim();
  return name.length > 0 && name.length <= 40 && !/[.!?。]\s|[.!?。:]$|,\s/.test(name) && !/^`[^`]*[/.][^`]*`$/.test(name);
}

/** A long identifier or path may wrap after a separator, never in the middle of a word. */
function breakable(code: string): ReactNode[] {
  return code.split(/(?<=[._/:-])(?=[^._/:-])/).flatMap((piece, i) => (i === 0 ? [piece] : [<wbr key={i} />, piece]));
}

function Spans({ parts }: { parts: Inline[] }) {
  return (
    <>
      {parts.map((p, i) => (p.kind === "code" ? <code key={i}>{breakable(p.text)}</code> : p.kind === "strong" ? <strong key={i}>{p.text}</strong> : <span key={i}>{p.text}</span>))}
    </>
  );
}

function Section({ heading, body, screens }: { heading: string; body: string; screens: { id: string; name: string }[] | null }) {
  const go = useRoute((s) => s.go);
  const t = useT(text);
  const h = useT(headings);
  const lang = useLang((s) => s.lang);
  const standard = standardHeading(heading);
  const title = standard && lang !== "en" ? h(standard) : heading;
  if (screens) {
    const items = body.split("\n").map((l) => l.replace(/^[-*]\s+/, "").replace(/^\[[ xX]\]\s+/, "").trim()).filter(Boolean);
    const named = items.filter((item) => !saysNoScreens(item) && (/^new\s*:/i.test(item) || namesScreen(item)));
    const notes = items.filter((item) => !named.includes(item));
    return (
      <section className={styles.section}>
        <h3 className={styles.heading}>{title}</h3>
        {named.length > 0 && (
          <div className={styles.chips}>
            {named.map((item) => {
              const isNew = /^new\s*:/i.test(item);
              const name = item.replace(/^new\s*:\s*/i, "");
              const hit = isNew ? undefined : screens.find((s) => item.toLowerCase().startsWith(s.name.toLowerCase()));
              return hit ? (
                <button key={item} className={styles.chip} onClick={() => go({ name: "screen", screen: hit.id })} title={t("openScreen", { name: hit.name })}>
                  <Icon name="image" size={12} />
                  <span className={styles.chipText}>
                    <Spans parts={parseInline(name)} />
                  </span>
                </button>
              ) : (
                <span key={item} className={styles.chipNew} title={name.replace(/`/g, "")}>
                  <span className={styles.chipText}>
                    <Spans parts={parseInline(name)} />
                  </span>
                  {(isNew || screens.length > 0) && <span className={styles.newMark}>{t("newScreen")}</span>}
                </span>
              );
            })}
          </div>
        )}
        {notes.length > 0 && (
          <div className={styles.prose}>
            <Markdown reading text={notes.length === 1 ? notes[0]! : notes.map((n) => `- ${n}`).join("\n")} />
          </div>
        )}
      </section>
    );
  }
  return (
    <section className={styles.section}>
      <h3 className={styles.heading}>{title}</h3>
      <div className={styles.prose}>
        <Markdown reading text={withoutTaskBoxes(body)} />
      </div>
    </section>
  );
}

function Rail({ repo, feature, versions, onVersion }: { repo: string; feature: FeatureView; versions: SpecVersion[]; onVersion: (v: SpecVersion) => void }) {
  const t = useT(text);
  const it = useT(iaText);
  const go = useRoute((s) => s.go);
  const map = useMapView(repo);
  const screens = useFeatureScreens(repo, feature.id);
  const runs = useFeatureScreenRuns(repo, feature.id);
  const afterOf = (id: string) => runs.data?.screens.find((x) => x.id === id)?.after;
  const named = specScreens(feature.spec, mapScreens(map.data?.map));
  const fresh = named.fresh.filter((n) => namesScreen(n));
  const unknown = named.unknown.filter((n) => namesScreen(n));
  const doneWhen = doneWhenOf(feature);
  const left = doneWhen.items.filter((item) => item.status !== "done");
  return (
    <aside className={styles.rail} aria-label={t("rail")}>
      <section className={styles.block}>
        <h3 className={styles.blockTitle}>
          {t("doneWhen")}
          {doneWhen.total > 0 && <span className={styles.blockMeta}>{doneWhen.reported ? t("met", { done: doneWhen.met, total: doneWhen.total }) : t("count", { n: doneWhen.total })}</span>}
        </h3>
        {doneWhen.reported && <span className={styles.bar} role="presentation"><span className={styles.barFill} data-pct={Math.round((doneWhen.met / Math.max(1, doneWhen.total)) * 10) * 10} /></span>}
        {doneWhen.total === 0 && <p className={styles.empty}>{t("noCriteria")}</p>}
        {doneWhen.total > 0 && !doneWhen.reported && <p className={styles.empty}>{t("noReport")}</p>}
        {doneWhen.reported && left.length === 0 && <p className={styles.empty}>{t("allMet")}</p>}
        {doneWhen.reported && left.length > 0 && (
          <>
            <p className={styles.railNote}>{t("left", { n: left.length })}</p>
            <CappedList
              className={styles.checks}
              items={left}
              limit={4}
              render={(item) => (
                <li key={item.id} className={styles.check} title={plainText(item.text)}>
                  <span className={`${styles.mark} ${item.status ? styles[item.status] : ""}`} role="img" aria-label={item.status ? t(item.status) : t("noReport")}>
                    {item.status === "partial" ? "½" : null}
                  </span>
                  <span className={styles.checkText} data-doc>
                    <Spans parts={parseInline(item.text)} />
                  </span>
                </li>
              )}
            />
          </>
        )}
      </section>
      {feature.screen_checks.length > 0 && (
        <section className={styles.block}>
          <h3 className={styles.blockTitle}>{t("journeys")}</h3>
          <ul className={styles.list}>
            {feature.screen_checks.map((c) => (
              <li key={c.screen} className={styles.row}>
                <span className={`${styles.dot} ${c.passed ? styles.dotOk : styles.dotBad}`} />
                <span className={styles.rowText}>{c.name}</span>
                <span className={styles.rowMeta}>{t("passed", { done: c.steps_passed, total: c.steps })}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
      <section className={styles.block}>
        <h3 className={styles.blockTitle}>{t("screens")}</h3>
        {screens.length === 0 && fresh.length === 0 && unknown.length === 0 && <p className={styles.empty}>{specSection(feature.spec, "screens").some(saysNoScreens) ? t("screensNone") : t("noScreens")}</p>}
        {screens.length > 0 && <div className={styles.thumbs}>
          {screens.map((s) => (
            <button key={s.id} className={styles.thumbCard} onClick={() => go({ name: "screen", screen: s.id })}>
              <ScreenShot repo={repo} map={map.data} id={s.id} />
              <span className={styles.thumbName}>
                <span className={styles.rowText}>{s.name}</span>
                <span className={styles.rowMeta}>{afterOf(s.id)?.steps ? `${afterOf(s.id)?.steps_passed}/${afterOf(s.id)?.steps}` : it(`health_${s.view?.health ?? "untested"}` as "health_passing")}</span>
              </span>
            </button>
          ))}
        </div>}
        {fresh.length > 0 && (
          <ul className={styles.list}>
            {fresh.map((n) => (
              <li key={n} className={styles.row} title={n.replace(/`/g, "")}>
                <span className={styles.rowText}>
                  <Spans parts={parseInline(n)} />
                </span>
                <span className={styles.newMark}>{t("newScreen")}</span>
              </li>
            ))}
          </ul>
        )}
        {unknown.length > 0 && (
          <ul className={styles.list}>
            {unknown.map((n) => (
              <li key={n} className={styles.row} title={n.replace(/`/g, "")}>
                <span className={styles.rowText}>
                  <Spans parts={parseInline(n)} />
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>
      <DecisionsHere repo={repo} link={`feature:${feature.id}`} className={styles.block} />
      {versions.length > 0 && (
        <section className={styles.block}>
          <h3 className={styles.blockTitle}>{t("history")}</h3>
          <ol className={styles.list}>
            {[...versions].reverse().map((v, i) => (
              <li key={v.n}>
                <button className={styles.version} onClick={() => onVersion(v)} disabled={i === 0} aria-label={t("versionOf", { n: v.n })}>
                  <span className={styles.vTag}>{t("v", { n: v.n })}</span>
                  <span className={styles.rowText}>{i === 0 ? t("current") : t(v.by)}</span>
                  {v.approved && <span className={styles.approvedTag}>{t("approved")}</span>}
                  <span className={styles.rowMeta}>{relativeTime(v.at)}</span>
                </button>
              </li>
            ))}
          </ol>
        </section>
      )}
      <RulesHere repo={repo} where={{ feature: feature.id }} compact />
    </aside>
  );
}

function Diff({ from, to, onBack }: { from: SpecVersion; to: string; onBack: () => void }) {
  const t = useT(text);
  const lines = diffLines(from.body, to);
  const changed = lines.some((l) => l.kind !== "same");
  return (
    <article className={styles.doc} data-doc>
      <div className={styles.diffHead}>
        <Button kind="ghost" icon={<Icon name="back" size={13} />} onClick={onBack}>
          {t("back")}
        </Button>
        <span className={styles.rowMeta}>{t("changes", { n: from.n })}</span>
      </div>
      {!changed && <p className={styles.empty}>{t("noChanges")}</p>}
      <pre className={styles.diff} data-selectable>
        {lines.map((l, i) => (
          <span key={i} className={styles[l.kind]}>
            <span className={styles.sign} aria-hidden>{l.kind === "add" ? "+" : l.kind === "remove" ? "−" : " "}</span>
            {l.text || " "}
          </span>
        ))}
      </pre>
    </article>
  );
}

/** The spec as a document: its sections, with a rail of live done-when status, screens, decisions and versions. */
export function SpecDoc({ repo, feature, meta }: { repo: string; feature: FeatureView; meta: string }) {
  const map = useMapView(repo);
  const thread = useQuery({ queryKey: [...keys.thread(repo, feature.id), feature.updated_ms], queryFn: () => call("feature.thread", { repo, id: feature.id }), staleTime: Infinity });
  const versions = useMemo(() => specVersions(thread.data ?? []), [thread.data]);
  const [diff, setDiff] = useState<SpecVersion | null>(null);
  const t = useT(text);
  const doc = parseSpec(feature.spec);
  const refs = mapScreens(map.data?.map);
  return (
    <div className={styles.grid}>
      {diff ? (
        <Diff from={diff} to={feature.spec} onBack={() => setDiff(null)} />
      ) : (
        <article className={styles.doc} data-selectable data-doc>
          <h2 className={styles.title}>{doc.title}</h2>
          <p className={styles.meta}>{meta}</p>
          {doc.intro && (
            <div className={styles.prose}>
              <Markdown reading text={doc.intro} />
            </div>
          )}
          {doc.sections.map((s) => (
            <Section key={s.heading} heading={s.heading} body={s.body} screens={s.heading.toLowerCase() === "screens" ? refs : null} />
          ))}
          {!doc.intro && doc.sections.length === 0 && (
            <div className={styles.emptyDoc}>
              <p className={styles.emptyTitle}>{t("emptyTitle")}</p>
              <p className={styles.empty}>{t(feature.spec_approved ? "emptyApproved" : "emptyDraft")}</p>
            </div>
          )}
        </article>
      )}
      <Rail repo={repo} feature={feature} versions={versions} onVersion={setDiff} />
    </div>
  );
}
