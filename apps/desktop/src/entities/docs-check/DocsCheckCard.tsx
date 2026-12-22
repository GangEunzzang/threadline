import { useQuery } from "@tanstack/react-query";
import { call, type FeatureView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import styles from "./DocsCheck.module.css";

const text: Dict<"title" | "summary" | "clean" | "cleanOne" | "open" | "error" | "warning" | "errorsOne" | "errors" | "warningsOne" | "warnings" | "pinsOne" | "pins"> = {
  en: {
    title: "Docs check",
    summary: "{errors}, {warnings} · {pins} on the code this changes",
    clean: "The {pins} paragraphs pinned to the code this changes still hold.",
    cleanOne: "The paragraph pinned to the code this changes still holds.",
    errorsOne: "1 error",
    errors: "{n} errors",
    warningsOne: "1 warning",
    warnings: "{n} warnings",
    pinsOne: "1 pinned paragraph",
    pins: "{n} pinned paragraphs",
    open: "Open in Docs",
    error: "Error",
    warning: "Warning",
  },
  ko: {
    title: "문서 검사",
    summary: "{errors}, {warnings} · 이 변경이 닿는 코드에 {pins}",
    clean: "이 변경이 닿는 코드에 고정된 문단 {pins}개가 그대로 맞아요.",
    cleanOne: "이 변경이 닿는 코드에 고정된 문단이 그대로 맞아요.",
    errorsOne: "오류 1",
    errors: "오류 {n}",
    warningsOne: "경고 1",
    warnings: "경고 {n}",
    pinsOne: "고정 문단 1개",
    pins: "고정 문단 {n}개",
    open: "문서에서 열기",
    error: "오류",
    warning: "경고",
  },
};

/** What a feature's change does to the docs: paragraphs pinned to the code it changes, and the docs it touches. Quiet when nothing is pinned or touched. */
export function DocsCheckCard({ repo, feature }: { repo: string; feature: FeatureView }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const check = useQuery({ queryKey: [...keys.docCheck(repo, feature.id), feature.updated_ms], queryFn: () => call("docs.check_feature", { repo, id: feature.id }), staleTime: 15_000, retry: false });
  const r = check.data;
  if (!r || r.docs === 0) return null;
  return (
    <section className={styles.card} aria-label={t("title")}>
      <div className={styles.head}>
        <Icon name="docs" size={14} />
        <h3 className={styles.title}>{t("title")}</h3>
        <span className={styles.meta}>{r.findings.length === 0 ? t.plural(r.pins, "cleanOne", "clean", { pins: r.pins }) : t("summary", { errors: t.plural(r.errors, "errorsOne", "errors"), warnings: t.plural(r.warnings, "warningsOne", "warnings"), pins: t.plural(r.pins, "pinsOne", "pins") })}</span>
      </div>
      {r.findings.length > 0 && (
        <ul className={styles.list}>
          {r.findings.slice(0, 8).map((f, i) => (
            <li key={`${f.doc}:${f.line}:${i}`} className={styles.row}>
              <span className={`${styles.dot} ${f.level === "error" ? styles.bad : styles.you}`} aria-label={t(f.level)} />
              <code className={styles.where}>
                {f.doc}:{f.line}
              </code>
              <span className={styles.message}>{f.message}</span>
              <Button kind="ghost" onClick={() => go({ name: "docs", path: f.doc })}>
                {t("open")}
              </Button>
            </li>
          ))}
        </ul>
      )}
    </section>
  );
}
