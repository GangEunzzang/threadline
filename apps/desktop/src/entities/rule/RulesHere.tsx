import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type RuleHere } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./RulesHere.module.css";

const text: Dict<"title" | "foldSpecific" | "foldGeneral" | "none" | "everywhere" | "everywhereOne" | "all" | "scope" | "path" | "area" | "global" | "team" | "personal" | "skill" | "agent" | "command" | "linked"> = {
  en: {
    title: "Rules that apply here",
    foldSpecific: "Rules that apply here · {n}",
    foldGeneral: "Rules that apply here · {n} general",
    none: "No rule file names this place.",
    everywhere: "{n} more apply everywhere",
    everywhereOne: "1 more applies everywhere",
    all: "All rules",
    scope: "Scoped to this",
    path: "Names files here",
    area: "Names this area",
    global: "Global",
    team: "Team",
    personal: "Personal",
    skill: "Skill",
    agent: "Subagent",
    command: "Command",
    linked: "Linked doc",
  },
  ko: {
    title: "여기에 적용되는 규칙",
    foldSpecific: "여기에 적용되는 규칙 · {n}",
    foldGeneral: "여기에 적용되는 규칙 · 공통 {n}",
    none: "이곳을 가리키는 규칙 파일이 없어요.",
    everywhere: "모든 곳에 적용되는 규칙 {n}개 더",
    everywhereOne: "모든 곳에 적용되는 규칙 1개 더",
    all: "전체 규칙",
    scope: "이 범위 전용",
    path: "이곳 파일을 언급",
    area: "이 영역을 언급",
    global: "전역",
    team: "팀",
    personal: "개인",
    skill: "스킬",
    agent: "서브에이전트",
    command: "명령",
    linked: "연결된 문서",
  },
};

type Where = { area?: string; screen?: string; doc?: string; feature?: FeatureId };

/** The rule files that apply to a map area, a screen, a doc or a feature: the specific ones listed, the rest counted. */
export function RulesHere({ repo, where, compact = false, folded = false }: { repo: string; where: Where; compact?: boolean; folded?: boolean }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const [open, setOpen] = useState(false);
  const [unfolded, setUnfolded] = useState(false);
  const id = JSON.stringify(where);
  const rules = useQuery({ queryKey: keys.rulesHere(repo, id), queryFn: () => call("rules.here", { repo, ...where }), staleTime: 30_000 });
  const list = rules.data ?? [];
  if (!rules.data || list.length === 0) return null;
  const specific = list.filter((r) => r.fit !== "everywhere");
  const general = list.filter((r) => r.fit === "everywhere");
  const shown = open ? list : specific;
  const tag = (r: RuleHere) => (r.kind === "instructions" ? t(r.layer) : t(r.kind));
  if (folded && !unfolded) {
    return (
      <button className={styles.fold} aria-expanded={false} onClick={() => setUnfolded(true)}>
        <Icon name="rules" size={12} />
        {specific.length > 0 ? t("foldSpecific", { n: specific.length }) : t("foldGeneral", { n: general.length })}
      </button>
    );
  }
  return (
    <section className={compact ? `${styles.box} ${styles.compact}` : styles.box} aria-label={t("title")}>
      <header className={styles.head}>
        <Icon name="rules" size={14} />
        <span className={styles.title}>{t("title")}</span>
        <button className={styles.all} onClick={() => go({ name: "rules" })}>
          {t("all")}
        </button>
      </header>
      {specific.length === 0 && !open && <p className={styles.none}>{t("none")}</p>}
      <ul className={styles.list}>
        {shown.map((r) => (
          <li key={r.path}>
            <button className={styles.item} title={r.path} onClick={() => go({ name: "rules", file: r.path })}>
              <span className={styles.name}>{r.title}</span>
              <span className={styles.tag}>{tag(r)}</span>
              {r.fit !== "everywhere" && <span className={styles.fit}>{t(r.fit)}</span>}
              {r.rules[0] && <span className={styles.rule}>{r.rules[0]}</span>}
            </button>
          </li>
        ))}
      </ul>
      {general.length > 0 && !open && (
        <button className={styles.more} onClick={() => setOpen(true)}>
          {general.length === 1 ? t("everywhereOne") : t("everywhere", { n: general.length })}
        </button>
      )}
    </section>
  );
}
