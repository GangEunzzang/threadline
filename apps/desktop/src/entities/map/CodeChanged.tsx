import type { TouchedDomain } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import styles from "./CodeChanged.module.css";

const text: Dict<"title" | "help" | "none" | "filesOne" | "filesMany" | "endpointsOne" | "endpointsMany" | "open"> = {
  en: {
    title: "Code this changed",
    help: "Domains on the map that own a changed file.",
    none: "No changed file belongs to a domain on the map.",
    filesOne: "{n} file",
    filesMany: "{n} files",
    endpointsOne: "{n} endpoint in them",
    endpointsMany: "{n} endpoints in them",
    open: "Open",
  },
  ko: {
    title: "바뀐 도메인",
    help: "바뀐 파일이 들어 있는 지도의 도메인이에요.",
    none: "바뀐 파일 중에 지도의 도메인에 속한 게 없어요.",
    filesOne: "파일 {n}개",
    filesMany: "파일 {n}개",
    endpointsOne: "그 안의 엔드포인트 {n}개",
    endpointsMany: "그 안의 엔드포인트 {n}개",
    open: "열기",
  },
};

export function useCodeChangedTitle(): string {
  return useT(text)("title");
}

/** What a feature changed in a repository with no screens: the domains that own its files. `bare` drops the heading for a place that has one. */
export function CodeChanged({ domains, bare = false }: { domains: TouchedDomain[]; bare?: boolean }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const list =
    domains.length === 0 ? (
      <p className={styles.muted}>{t("none")}</p>
    ) : (
      <ul className={styles.list}>
        {domains.map((d) => (
          <li key={d.id} className={styles.row} aria-label={d.name}>
            <span className={styles.name}>{d.name}</span>
            <span className={styles.meta}>
              {t.plural(d.files, "filesOne", "filesMany", { n: d.files })}
              {d.endpoints > 0 && ` · ${t.plural(d.endpoints, "endpointsOne", "endpointsMany", { n: d.endpoints })}`}
            </span>
            <Button kind="ghost" aria-label={`${t("open")} ${d.name}`} onClick={() => go({ name: "domain", domain: d.id })}>
              {t("open")}
            </Button>
          </li>
        ))}
      </ul>
    );
  if (bare) return list;
  return (
    <section className={styles.panel} aria-label={t("title")}>
      <h2 className={styles.title}>
        {t("title")}
        <span className={styles.count}>{domains.length}</span>
      </h2>
      {domains.length > 0 && <p className={styles.muted}>{t("help")}</p>}
      {list}
    </section>
  );
}
