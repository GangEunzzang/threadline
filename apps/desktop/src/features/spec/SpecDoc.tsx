import { useQuery } from "@tanstack/react-query";
import { DecisionsHere } from "../../entities/decision";
import { doneWhenOf } from "../../entities/feature";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useMemo, useState } from "react";
import { iaText, mapScreens, saysNoScreens, ScreenShot, specScreens, specSection, useFeatureScreens, useMapView } from "../../entities/ia";
import { useFeatureScreenRuns } from "../../entities/map";
import { RulesHere } from "../../entities/rule";
import { useT, type Dict } from "../../shared/i18n";
import { Markdown } from "../../shared/Markdown";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { relativeTime } from "../../shared/time";
import { diffLines, parseSpec, specVersions, type SpecVersion } from "./model";
import styles from "./SpecDoc.module.css";

const text: Dict<
  | "doneWhen" | "met" | "noReport" | "screens" | "newScreen" | "noScreens" | "screensNone" | "decisions" | "noDecisions" | "journeys" | "history" | "v" | "request" | "agent"
  | "person" | "approved" | "current" | "back" | "changes" | "noChanges" | "rail" | "versionOf" | "passed" | "openScreen" | "done" | "partial" | "todo"
> = {
  en: {
    doneWhen: "Done when",
    met: "{done} of {total}",
    noReport: "No report yet",
    screens: "Screens",
    newScreen: "New",
    noScreens: "No screens named yet",
    screensNone: "This feature changes no screens",
    decisions: "Decisions",
    noDecisions: "None yet",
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
  },
  ko: {
    doneWhen: "완료 조건",
    met: "{total}개 중 {done}개",
    noReport: "아직 보고 없음",
    screens: "화면",
    newScreen: "새 화면",
    noScreens: "아직 정한 화면 없음",
    screensNone: "화면 변경 없음",
    decisions: "결정",
    noDecisions: "아직 없음",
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
  },
};

function Section({ heading, body, screens }: { heading: string; body: string; screens: { id: string; name: string }[] | null }) {
  const go = useRoute((s) => s.go);
  const t = useT(text);
  if (screens) {
    const items = body.split("\n").map((l) => l.replace(/^[-*]\s+/, "").trim()).filter(Boolean);
    return (
      <section className={styles.section}>
        <h3 className={styles.heading}>{heading}</h3>
        <div className={styles.chips}>
          {items.map((item) => {
            if (saysNoScreens(item))
              return (
                <span key={item} className={styles.chipNone}>
                  {item}
                </span>
              );
            const hit = screens.find((s) => item.toLowerCase().startsWith(s.name.toLowerCase()) && !/^new\s*:/i.test(item));
            return hit ? (
              <button key={item} className={styles.chip} onClick={() => go({ name: "screen", screen: hit.id })} title={t("openScreen", { name: hit.name })}>
                <Icon name="image" size={12} />
                {item}
              </button>
            ) : (
              <span key={item} className={styles.chipNew}>
                <span className={styles.newMark}>{t("newScreen")}</span>
                {item.replace(/^new\s*:\s*/i, "")}
              </span>
            );
          })}
        </div>
      </section>
    );
  }
  return (
    <section className={styles.section}>
      <h3 className={styles.heading}>{heading}</h3>
      <div className={styles.prose}>
        <Markdown text={body} />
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
  const fresh = specScreens(feature.spec, mapScreens(map.data?.map)).fresh;
  const doneWhen = doneWhenOf(feature);
  const decisions = specSection(feature.spec, "decisions");
  return (
    <aside className={styles.rail} aria-label={t("rail")}>
      <section className={styles.block}>
        <h3 className={styles.blockTitle}>
          {t("doneWhen")}
          <span className={styles.blockMeta}>{doneWhen.reported ? t("met", { done: doneWhen.met, total: doneWhen.total }) : t("noReport")}</span>
        </h3>
        {doneWhen.reported && <span className={styles.bar} role="presentation"><span className={styles.barFill} data-pct={Math.round((doneWhen.met / Math.max(1, doneWhen.total)) * 10) * 10} /></span>}
        <ul className={styles.checks}>
          {doneWhen.items.map((item) => (
            <li key={item.id} className={styles.check} title={item.note || undefined}>
              <span className={`${styles.mark} ${item.status ? styles[item.status] : ""}`} aria-label={item.status ? t(item.status) : t("noReport")}>
                {item.status === "done" ? <Icon name="check" size={10} /> : item.status === "partial" ? "½" : null}
              </span>
              <span>{item.text}</span>
            </li>
          ))}
        </ul>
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
        {screens.length === 0 && fresh.length === 0 && <p className={styles.empty}>{specSection(feature.spec, "screens").some(saysNoScreens) ? t("screensNone") : t("noScreens")}</p>}
        <div className={styles.thumbs}>
          {screens.map((s) => (
            <button key={s.id} className={styles.thumbCard} onClick={() => go({ name: "screen", screen: s.id })}>
              <ScreenShot repo={repo} map={map.data} id={s.id} />
              <span className={styles.thumbName}>
                <span className={styles.rowText}>{s.name}</span>
                <span className={styles.rowMeta}>{afterOf(s.id)?.steps ? `${afterOf(s.id)?.steps_passed}/${afterOf(s.id)?.steps}` : it(`health_${s.view?.health ?? "untested"}` as "health_passing")}</span>
              </span>
            </button>
          ))}
          {fresh.map((n) => (
            <span key={n} className={styles.thumbCard}>
              <span className={styles.thumbNew}>{t("newScreen")}</span>
              <span className={styles.thumbName}>
                <span className={styles.rowText}>{n}</span>
              </span>
            </span>
          ))}
        </div>
      </section>
      <section className={styles.block}>
        <h3 className={styles.blockTitle}>{t("decisions")}</h3>
        {decisions.length === 0 ? (
          <p className={styles.empty}>{t("noDecisions")}</p>
        ) : (
          <ul className={styles.decisions}>
            {decisions.map((d) => (
              <li key={d}>{d}</li>
            ))}
          </ul>
        )}
        <DecisionsHere repo={repo} link={`feature:${feature.id}`} />
      </section>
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
    <article className={styles.doc}>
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
  const doc = parseSpec(feature.spec);
  const refs = mapScreens(map.data?.map);
  return (
    <div className={styles.grid}>
      {diff ? (
        <Diff from={diff} to={feature.spec} onBack={() => setDiff(null)} />
      ) : (
        <article className={styles.doc} data-selectable>
          <h2 className={styles.title}>{doc.title}</h2>
          <p className={styles.meta}>{meta}</p>
          {doc.intro && (
            <div className={styles.prose}>
              <Markdown text={doc.intro} />
            </div>
          )}
          {doc.sections.map((s) => (
            <Section key={s.heading} heading={s.heading} body={s.body} screens={s.heading.toLowerCase() === "screens" ? refs : null} />
          ))}
        </article>
      )}
      <Rail repo={repo} feature={feature} versions={versions} onVersion={setDiff} />
    </div>
  );
}
