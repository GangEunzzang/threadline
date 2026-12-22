import { Button, StateCard } from "@threadline/ui";
import { PORTS_LIVE_MS, usePorts } from "../../entities/ports";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { groupPorts, type PortGroup } from "./model";
import { portsText } from "./PortsPanel";
import { Conflicts, PortRows, PortsHead, PortsSkeleton } from "./PortsTable";
import styles from "./Ports.module.css";

const text: Dict<"work" | "one" | "many" | "none" | "sub" | "open" | "repoOnly"> = {
  en: {
    work: "All work",
    one: "{n} port open",
    many: "{n} ports open",
    none: "No ports open",
    sub: "Servers your features started on this Mac, in every repository. Other programs’ ports aren’t listed.",
    open: "Open {title}",
    repoOnly: "Not tied to a feature",
  },
  ko: {
    work: "전체 작업",
    one: "열린 포트 {n}개",
    many: "열린 포트 {n}개",
    none: "열린 포트 없음",
    sub: "모든 저장소에서 기능이 이 Mac에 시작한 서버 · 다른 프로그램의 포트는 제외",
    open: "{title} 열기",
    repoOnly: "기능에 속하지 않음",
  },
};

/** Every feature's listening ports, across repositories. */
export function PortsScreen() {
  const t = useT(text);
  const p = useT(portsText);
  const go = useRoute((s) => s.go);
  const setRepo = useRoute((s) => s.setRepo);
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const ports = usePorts({}, PORTS_LIVE_MS);
  const v = ports.data;
  const groups = v ? groupPorts(v.items) : [];
  const open = (g: PortGroup) => {
    const repo = repos.find((r) => r.path === g.repo);
    if (!g.feature || !repo) return;
    if (repo.path !== current?.path) setRepo(repo);
    go({ name: "feature", id: g.feature });
  };
  return (
    <>
      <ScreenHeader crumbs={[{ label: t("work"), to: { name: "work" } }, { label: p("title") }]} />
      <div className={styles.page}>
        <section className={styles.hero}>
          <h1 className={styles.heroTitle}>{v && v.items.length > 0 ? t.plural(v.items.length, "one", "many") : p("title")}</h1>
          <p className={styles.heroSub}>{t("sub")}</p>
        </section>
        {ports.error && !v && <Notice action={<Button onClick={() => void ports.refetch()}>{p("retry")}</Button>}>{p("loadFailed", { error: ports.error.message })}</Notice>}
        {v && <Conflicts conflicts={v.conflicts} />}
        {v && !v.available ? (
          <StateCard icon="ports" tone="you" size="inline" title={p("missingTitle")} actions={<Button onClick={() => void ports.refetch()}>{p("again")}</Button>}>
            {p("missingBody")}
          </StateCard>
        ) : v && groups.length === 0 ? (
          <StateCard icon="ports" size="inline" title={p("emptyTitle")}>
            {p("emptyAllBody")}
          </StateCard>
        ) : !ports.error || v ? (
          <div className={styles.card}>
            <PortsHead />
            {!v && <PortsSkeleton />}
            {groups.map((g) => (
              <section key={g.key} className={styles.group} aria-label={g.feature ? `${g.feature} · ${g.title ?? ""}` : g.repoName}>
                <button className={styles.groupHead} onClick={() => open(g)} disabled={!g.feature} aria-label={t("open", { title: g.feature ? `${g.feature} · ${g.title ?? ""}` : g.repoName })}>
                  {g.feature && <span className={styles.groupId}>{g.feature}</span>}
                  <span className={styles.groupTitle}>{g.feature ? g.title : t("repoOnly")}</span>
                  <span className={styles.groupRepo}>{g.repoName}</span>
                </button>
                <PortRows items={g.items} />
              </section>
            ))}
          </div>
        ) : null}
      </div>
    </>
  );
}
