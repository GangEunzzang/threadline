import type { FeatureView, MapView } from "@threadline/api-client";
import { useT, type Dict } from "../../shared/i18n";
import { usePopover } from "../../shared/usePopover";
import { Button, Icon } from "@threadline/ui";
import { Shot } from "../run";
import { KINDS, type DocKind, type Filters, type Ia, type Scope, type Since } from "./model";
import styles from "./Ia.module.css";

export const iaText: Dict<
  | "all" | "unsorted" | "tree" | "anyFeature" | "scopeAll" | "open" | "shipped" | "any" | "week" | "month" | "filters" | "fileUnder" | "kinds" | "screens"
  | DocKind | "noShot" | "status" | "since" | "feature" | "health_passing" | "health_failing" | "health_running" | "health_changing" | "health_untested"
> = {
  en: {
    all: "Everything",
    unsorted: "Unsorted",
    tree: "Areas and screens",
    anyFeature: "Any feature",
    scopeAll: "All",
    open: "Open",
    shipped: "Shipped",
    any: "Any time",
    week: "7 days",
    month: "30 days",
    filters: "Filters",
    fileUnder: "File under…",
    kinds: "Kind",
    screens: "Screen",
    product: "Product",
    design: "Design",
    engineering: "Engineering",
    changelog: "Changelog",
    noShot: "No screenshot yet",
    status: "Status",
    since: "Changed",
    feature: "Feature",
    health_passing: "Passing",
    health_failing: "Failing",
    health_running: "Running",
    health_changing: "Being changed",
    health_untested: "Not run yet",
  },
  ko: {
    all: "전체",
    unsorted: "미분류",
    tree: "영역과 화면",
    anyFeature: "모든 기능",
    scopeAll: "전체",
    open: "진행 중",
    shipped: "출시됨",
    any: "전체 기간",
    week: "7일",
    month: "30일",
    filters: "필터",
    fileUnder: "옮기기…",
    kinds: "종류",
    screens: "화면",
    product: "제품",
    design: "디자인",
    engineering: "엔지니어링",
    changelog: "변경 기록",
    noShot: "아직 스크린샷 없음",
    status: "상태",
    since: "바뀐 때",
    feature: "기능",
    health_passing: "통과",
    health_failing: "실패",
    health_running: "실행 중",
    health_changing: "바뀌는 중",
    health_untested: "아직 실행 안 함",
  },
};

export type Place = { kind: "all" } | { kind: "screen"; id: string } | { kind: "unsorted" };

const healthOf = (map: MapView | undefined, id: string) => map?.screens.find((s) => s.id === id)?.health ?? "untested";

/** The left tree shared by Designs, Docs and screen pages: areas, their screens, then Unsorted. */
export function ScreenTree({ ia, map, at, onPick, count, unsorted, label }: { ia: Ia; map?: MapView; at: Place; onPick: (p: Place) => void; count: (id: string | null) => number; unsorted: number; label?: string }) {
  const t = useT(iaText);
  return (
    <nav className={styles.tree} aria-label={label ?? t("tree")}>
      <button className={styles.node} aria-current={at.kind === "all"} onClick={() => onPick({ kind: "all" })}>
        <Icon name="stack" size={14} />
        <span className={styles.nodeLabel}>{t("all")}</span>
        <span className={styles.nodeCount}>{count(null)}</span>
      </button>
      {ia.areas.map((a) => (
        <div key={a.name} role="group" aria-label={a.name}>
          <div className={styles.area}>{a.name}</div>
          {a.screens.map((s) => {
            const health = healthOf(map, s.id);
            return (
              <button key={s.id} className={`${styles.node} ${styles.nodeScreen}`} aria-current={at.kind === "screen" && at.id === s.id} title={`${s.name} · ${s.route} · ${t(`health_${health}` as "health_passing")}`} onClick={() => onPick({ kind: "screen", id: s.id })}>
                <span className={`${styles.health} ${styles[`health_${health}`] ?? ""}`} aria-hidden />
                <span className={styles.nodeLabel}>{s.name}</span>
                <span className={styles.nodeCount}>{count(s.id) || ""}</span>
              </button>
            );
          })}
        </div>
      ))}
      {unsorted > 0 && (
        <div className={styles.unsorted}>
          <button className={styles.node} aria-current={at.kind === "unsorted"} onClick={() => onPick({ kind: "unsorted" })}>
            <Icon name="inbox" size={14} />
            <span className={styles.nodeLabel}>{t("unsorted")}</span>
            <span className={styles.nodeCount}>{unsorted}</span>
          </button>
        </div>
      )}
    </nav>
  );
}

function Seg<V extends string>({ value, options, onChange, label }: { value: V; options: [V, string][]; onChange: (v: V) => void; label: string }) {
  return (
    <span className={styles.seg} role="tablist" aria-label={label}>
      {options.map(([v, l]) => (
        <button key={v} role="tab" aria-selected={v === value} className={styles.segItem} onClick={() => onChange(v)}>
          {l}
        </button>
      ))}
    </span>
  );
}

/** The same three filters everywhere: feature, status, and when it changed. */
export function FilterBar({ value, onChange, features, scope = true }: { value: Filters; onChange: (f: Filters) => void; features: FeatureView[]; scope?: boolean }) {
  const t = useT(iaText);
  return (
    <div className={styles.filters} role="group" aria-label={t("filters")}>
      <select className={styles.select} aria-label={t("feature")} value={value.feature ?? ""} onChange={(e) => onChange({ ...value, feature: e.target.value || null })}>
        <option value="">{t("anyFeature")}</option>
        {features.map((f) => (
          <option key={f.id} value={f.id}>
            {f.id} · {f.title}
          </option>
        ))}
      </select>
      {scope && <Seg<Scope> label={t("status")} value={value.scope} onChange={(scope) => onChange({ ...value, scope })} options={[["all", t("scopeAll")], ["open", t("open")], ["shipped", t("shipped")]]} />}
      <Seg<Since> label={t("since")} value={value.since} onChange={(since) => onChange({ ...value, since })} options={[["any", t("any")], ["week", t("week")], ["month", t("month")]]} />
    </div>
  );
}

/** One click to give an unplaced artifact a home: a screen, or a kind for docs. */
export function FileUnder({ ia, onFile, kinds = false, disabled }: { ia: Ia; onFile: (place: string) => void; kinds?: boolean; disabled?: boolean }) {
  const t = useT(iaText);
  const { open, setOpen, root, button } = usePopover<HTMLSpanElement>();
  const pick = (place: string) => {
    setOpen(false);
    onFile(place);
  };
  return (
    <span className={styles.fileUnder} ref={root}>
      <Button ref={button} kind="ghost" disabled={disabled} aria-haspopup="menu" aria-expanded={open} icon={<Icon name="folder" size={14} />} onClick={() => setOpen(!open)}>
        {t("fileUnder")}
      </Button>
      {open && (
        <span className={styles.menu} role="menu">
          {kinds && (
            <span role="group" aria-label={t("kinds")}>
              <span className={styles.menuGroup}>{t("kinds")}</span>
              {KINDS.map((k) => (
                <button key={k} role="menuitem" className={styles.menuItem} onClick={() => pick(`kind:${k}`)}>
                  {t(k)}
                </button>
              ))}
            </span>
          )}
          {ia.areas.map((a) => (
            <span key={a.name} role="group" aria-label={a.name}>
              <span className={styles.menuGroup}>{a.name}</span>
              {a.screens.map((s) => (
                <button key={s.id} role="menuitem" className={styles.menuItem} onClick={() => pick(`screen:${s.id}`)}>
                  {s.name}
                </button>
              ))}
            </span>
          ))}
        </span>
      )}
    </span>
  );
}

/** A map screen's newest screenshot. */
export function ScreenShot({ repo, map, id, className }: { repo: string; map?: MapView; id: string; className?: string }) {
  const t = useT(iaText);
  const latest = map?.screens.find((s) => s.id === id)?.latest;
  if (!latest?.cover) return <span className={`${styles.thumbEmpty} ${className ?? ""}`}>{t("noShot")}</span>;
  return <Shot repo={repo} run={latest.id} name={latest.cover} className={`${styles.thumb} ${className ?? ""}`} alt="" />;
}
