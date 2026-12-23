import type { DomainAreaView, DomainCard, DomainUpdate, DomainsView, RepoInfo } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { type KeyboardEvent, type ReactNode, useLayoutEffect, useRef, useState } from "react";
import { TidyButton, TidyReview } from "../../../entities/tidy";
import { useLang, useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { ScreenHeader } from "../../../shared/ScreenHeader";
import { ago } from "../../../shared/time";
import { areaKind, sortAreas } from "../../../shared/areaLabel";
import { AreaName, Page, PageTitle, Segmented } from "../../../shared/ui";
import { usePopover } from "../../../shared/usePopover";
import { useDomainActions, useDomains } from "./api";
import { areaLabel, domainText } from "./domainText";
import styles from "./Domains.module.css";
import { areaSpan, changeCounts, packAreas, counts, coverage, coveragePercent, filterAreas, touched, useClosedAreas, type Filter } from "./model";

const nf = new Intl.NumberFormat();
const NO_AREAS: string[] = [];

function Meter({ value, label }: { value: number; label: string }) {
  return <progress className={styles.meter} max={100} value={Math.round(value * 100)} aria-label={label} />;
}

function Card({ card, onOpen }: { card: DomainCard; onOpen: () => void }) {
  const t = useT(domainText);
  const fresh = card.mark === "new" ? t("new") : card.fresh > 0 ? t.plural(card.fresh, "freshOne", "freshMany") : null;
  const percent = coveragePercent(card);
  const docsDetail = card.docs_stale > 0 ? t.plural(card.docs_stale, "staleOne", "staleMany") : card.covered > 0 ? (percent === null ? t("coverageUnder") : t("coverage", { n: percent })) : "";
  const docs = t.plural(card.docs, "docOne", "docMany");
  const docsLine = card.docs === 0 ? t("noDocsYet") : docsDetail ? t("docsLine", { docs, detail: docsDetail }) : docs;
  const docsHint = card.docs > 0 && card.coverable > 0 ? t("coveredLong", { covered: card.covered, total: card.coverable }) : undefined;
  const active = card.commits > 0 && card.changed_ms !== null;
  return (
    <li className={styles.card} data-quiet={card.endpoints + card.tables === 0 || undefined}>
      <button className={styles.cardMain} onClick={onOpen} aria-label={t("open", { name: card.name })}>
        <span className={styles.cardHead}>
          <span className={styles.cardName} title={card.name}>
            {card.name}
          </span>
          {card.locked && (
            <span className={styles.lock} title={t("locked")}>
              <Icon name="lock" size={12} />
            </span>
          )}
          {fresh && <Badge tone="accent">{fresh}</Badge>}
        </span>
        <span className={styles.cardMeta}>
          {card.mark === "empty" ? (
            t("emptyDomain")
          ) : (
            <>
              {t.plural(card.endpoints, "endpointOne", "endpointMany", { n: nf.format(card.endpoints) })}
              {card.tables > 0 && ` · ${t.plural(card.tables, "tableOne", "tableMany")}`}
              {` · ${t.plural(card.files, "fileOne", "fileMany", { n: nf.format(card.files) })}`}
            </>
          )}
        </span>
        <span className={styles.cardDocs} title={docsHint}>
          <Meter value={card.docs === 0 ? 0 : coverage(card)} label={docsHint ?? docsLine} />
          <span className={styles.cardDocsText} data-none={card.docs === 0 || undefined}>
            {docsLine}
          </span>
          {card.docs_stale > 0 && <span className={styles.dotYou} aria-hidden />}
        </span>
        <span className={styles.activity} data-quiet={!active || undefined}>
          <Icon name="branch" size={12} />
          <span className={styles.activityText}>{active ? t("lastChanged", { commits: t.plural(card.commits, "commitOne", "commitMany"), when: ago(Number(card.changed_ms)) }) : t("quiet")}</span>
        </span>
      </button>
    </li>
  );
}

function Update({ update, onSeen, onOpen }: { update: DomainUpdate; onSeen: () => void; onOpen: (id: string) => void }) {
  const t = useT(domainText);
  const [open, setOpen] = useState(false);
  const n = update.changes.length + update.more;
  const c = changeCounts(update.changes);
  const commits = update.causes.filter((x) => x.commit).length;
  const when = ago(Number(update.at_ms));
  const one = update.causes.length === 1 ? update.causes[0] : undefined;
  const from = one ? t("fromOne", { cause: one.commit ? `${one.commit} ${one.title}` : one.title, when }) : t.plural(commits, "fromCommitOne", "fromCommitMany", { when });
  const summary = [c.added > 0 && t("sumNew", { n: c.added }), c.removed > 0 && t("sumGone", { n: c.removed }), c.changed > 0 && t("sumChanged", { n: c.changed })].filter(Boolean).join(" · ");
  const tone = { added: "accent", removed: "bad", changed: "you" } as const;
  const word = { added: t("added"), removed: t("removed"), changed: t("changedKind") };
  return (
    <section className={styles.note} aria-label={t.plural(n, "updatedOne", "updatedMany")}>
      <div className={styles.noteHead}>
        <span className={styles.noteIcon}>
          <Icon name="reload" size={14} />
        </span>
        <span className={styles.noteTitle}>
          <b>{t.plural(n, "updatedOne", "updatedMany")}</b>
          <span className={styles.noteFrom} title={from}>
            {from}
          </span>
        </span>
        <Button kind="ghost" aria-expanded={open} onClick={() => setOpen(!open)}>
          {open ? t("hide") : t("review")}
        </Button>
        <button className={styles.iconButton} aria-label={t("dismiss")} onClick={onSeen}>
          <Icon name="x" size={14} />
        </button>
      </div>
      <p className={styles.noteSummary}>
        {summary}
        {touched(update)
          .slice(0, 4)
          .map((d) => (
            <button key={d.id} className={styles.link} onClick={() => onOpen(d.id)}>
              {d.name}
            </button>
          ))}
      </p>
      {open && (
        <ul className={styles.changes}>
          {update.changes.map((ch, i) => (
            <li key={i} className={styles.change}>
              <Badge tone={tone[ch.kind]}>{word[ch.kind]}</Badge>
              <code className={styles.mono}>{ch.label}</code>
              {ch.part !== "domain" && <span className={styles.muted}>{t("in", { domain: ch.domain_name })}</span>}
            </li>
          ))}
          {update.more > 0 && <li className={styles.muted}>{t("more", { n: update.more })}</li>}
        </ul>
      )}
    </section>
  );
}

function Skeleton() {
  return (
    <ul className={styles.grid} aria-hidden>
      {[0, 1, 2, 3, 4, 5].map((i) => (
        <li key={i} className={styles.cardSkeleton}>
          <span className={styles.bar} />
          <span className={`${styles.bar} ${styles.barShort}`} />
          <span className={`${styles.bar} ${styles.barThin}`} />
        </li>
      ))}
    </ul>
  );
}

function AreaItem({ label, area, count, checked, onPick }: { label: string; area?: string; count: number; checked: boolean; onPick: () => void }) {
  return (
    <button type="button" role="menuitemradio" aria-checked={checked} aria-label={label} className={styles.menuItem} autoFocus={checked} onClick={onPick}>
      <span className={styles.menuCheck}>{checked && <Icon name="check" size={12} />}</span>
      <span className={styles.menuLabel} title={label}>
        {area ? <AreaName name={area} /> : label}
      </span>
      <span className={styles.menuCount}>{count}</span>
    </button>
  );
}

function AreaMenu({ areas, value, onChange }: { areas: DomainAreaView[]; value: string | null; onChange: (area: string | null) => void }) {
  const t = useT(domainText);
  const lang = useLang((s) => s.lang);
  const { open, setOpen, root, button } = usePopover<HTMLSpanElement>();
  const shown = value === null ? t("allAreas") : areaLabel(value, lang);
  const total = areas.reduce((n, a) => n + a.domains.length, 0);
  const pick = (area: string | null) => {
    onChange(area);
    setOpen(false);
    button.current?.focus();
  };
  const move = (e: KeyboardEvent<HTMLDivElement>) => {
    const step = e.key === "ArrowDown" ? 1 : e.key === "ArrowUp" ? -1 : 0;
    if (!step) return;
    e.preventDefault();
    const items = [...e.currentTarget.querySelectorAll<HTMLButtonElement>("button")];
    items[(items.indexOf(document.activeElement as HTMLButtonElement) + step + items.length) % items.length]?.focus();
  };
  return (
    <span ref={root} className={styles.menuWrap}>
      <button ref={button} type="button" className={styles.menuButton} aria-haspopup="menu" aria-expanded={open} aria-label={t("areaOf", { area: shown })} onClick={() => setOpen(!open)}>
        <span className={styles.menuButtonText}>{value === null ? shown : <AreaName name={value} />}</span>
        <Icon name="down" size={12} />
      </button>
      {open && (
        <div className={styles.menu} role="menu" aria-label={t("area")} onKeyDown={move}>
          <AreaItem label={t("allAreas")} count={total} checked={value === null} onPick={() => pick(null)} />
          <span className={styles.menuRule} aria-hidden />
          {areas.map((a) => (
            <AreaItem key={a.name} label={areaLabel(a.name, lang)} area={a.name} count={a.domains.length} checked={value === a.name} onPick={() => pick(a.name)} />
          ))}
        </div>
      )}
    </span>
  );
}

/** A backend's map: areas of domains, each with what it serves, how documented it is and how lately it changed. */
export function DomainMap({ repo, tabs, view }: { repo: RepoInfo; tabs?: ReactNode; view: DomainsView | undefined }) {
  const t = useT(domainText);
  const lang = useLang((s) => s.lang);
  const go = useRoute((s) => s.go);
  const query = useDomains(repo.path);
  const actions = useDomainActions(repo.path);
  const [filter, setFilter] = useState<Filter>("all");
  const [area, setArea] = useState<string | null>(null);
  const [find, setFind] = useState("");
  const [tidying, setTidying] = useState(false);
  const closed = useClosedAreas((s) => s.closed[repo.path]) ?? NO_AREAS;
  const setClosed = useClosedAreas((s) => s.set);
  const v = view;
  const sorted = v ? sortAreas(v.areas, (a) => a.name, lang) : [];
  const grid = useRef<HTMLDivElement>(null);
  const [columns, setColumns] = useState(1);
  const ready = !!v?.exists;
  useLayoutEffect(() => {
    const el = grid.current;
    if (!el) return;
    const measure = () => setColumns(Math.max(1, getComputedStyle(el).gridTemplateColumns.split(" ").filter(Boolean).length));
    measure();
    const watch = new ResizeObserver(measure);
    watch.observe(el);
    return () => watch.disconnect();
  }, [ready]);
  const filtered = filterAreas(sorted, filter, area, find);
  const n = v ? counts(v.areas) : { all: 0, areas: 0, changed: 0, noDocs: 0 };
  const open = (id: string) => go({ name: "domain", domain: id });
  const narrowed = filter !== "all" || area !== null || find.trim() !== "";
  const folded = (name: string) => !find.trim() && area === null && closed.includes(name);
  const shown = packAreas(filtered, columns, (a) => folded(a.name), (a) => areaKind(a.name));
  const allFolded = shown.length > 0 && shown.every((a) => closed.includes(a.name));
  const toggle = (name: string) => setClosed(repo.path, closed.includes(name) ? closed.filter((c) => c !== name) : [...closed, name]);
  const reset = () => {
    setFilter("all");
    setArea(null);
    setFind("");
  };
  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("map") }]}
        tools={
          <span className={styles.headActions}>
            {tabs}
            {v?.exists && (
              <>
                <TidyButton repo={repo.path} onOpen={() => setTidying(true)} />
                <Button kind="ghost" icon={<Icon name="reload" size={14} />} disabled={actions.rescan.isPending || v.scanning} onClick={() => actions.rescan.mutate()}>
                  {v.scanning ? t("reading") : t("readAgain")}
                </Button>
              </>
            )}
          </span>
        }
      />
      <div className={styles.layout}>
        <div className={styles.scroll}>
          <Page>
            {query.error && <Notice>{query.error.message}</Notice>}
            {actions.rescan.error && <Notice onDismiss={() => actions.rescan.reset()}>{actions.rescan.error.message}</Notice>}
            {actions.edit.error && <Notice onDismiss={() => actions.edit.reset()}>{actions.edit.error.message}</Notice>}
            {(!v || (!v.exists && v.scanning)) && !query.error && (
              <>
                <p className={styles.muted} role="status">
                  {t("readingLong")}
                </p>
                <Skeleton />
              </>
            )}
            {v?.exists && (
              <>
                <div className={styles.top}>
                  <PageTitle
                    title={t.plural(n.all, "domainOne", "domainMany")}
                    sub={t(n.areas > 1 ? "summaryAreas" : "summary", {
                      areas: t.plural(n.areas, "areaOne", "areaMany"),
                      endpoints: t.plural(v.endpoints, "endpointOne", "endpointMany", { n: nf.format(v.endpoints) }),
                      tables: t.plural(v.tables, "tableOne", "tableMany", { n: nf.format(v.tables) }),
                      frameworks: v.frameworks.join(", "),
                    })}
                  />
                  <div className={styles.toolbar}>
                    <Segmented
                      label={t("filter")}
                      value={filter}
                      onChange={setFilter}
                      options={[
                        { value: "all", label: t("all"), count: n.all },
                        { value: "changed", label: t("changed"), count: n.changed },
                        { value: "noDocs", label: t("noDocs"), count: n.noDocs },
                      ]}
                    />
                    {sorted.length > 1 && <AreaMenu areas={sorted} value={area} onChange={setArea} />}
                    <label className={styles.searchBox}>
                      <Icon name="search" size={14} />
                      <input className={styles.searchInput} type="search" placeholder={t("find")} aria-label={t("find")} value={find} onChange={(e) => setFind(e.target.value)} spellCheck={false} />
                    </label>
                    {v.areas.length > 1 && area === null && !find.trim() && (
                      <span className={styles.toolbarEnd}>
                        <Button kind="ghost" icon={<Icon name={allFolded ? "expand" : "collapse"} size={14} />} onClick={() => setClosed(repo.path, allFolded ? [] : v.areas.map((a) => a.name))}>
                          {allFolded ? t("expandAll") : t("collapseAll")}
                        </Button>
                      </span>
                    )}
                  </div>
                </div>
                {v.truncated && <Notice tone="info">{t("partial")}</Notice>}
                {v.updates.map((u) => (
                  <Update key={u.id} update={u} onSeen={() => actions.seen.mutate(u.id)} onOpen={open} />
                ))}
                {shown.length === 0 && (
                  <StateCard icon="search" size="inline" title={t("noneTitle")} actions={narrowed && <Button onClick={reset}>{t("showAll")}</Button>}>
                    {find.trim() ? t("noneFound") : t("noneBody")}
                  </StateCard>
                )}
                <div className={styles.areas} ref={grid}>
                  {shown.map((a) => {
                    const label = areaLabel(a.name, lang);
                    const isFolded = folded(a.name);
                    const counted = `area ${a.name}`;
                    return (
                      <section key={a.name} className={styles.area} data-folded={isFolded || undefined} data-span={isFolded ? undefined : areaSpan(a.domains.length, columns)} aria-label={label}>
                        <h2 className={styles.areaHead}>
                          <button type="button" className={styles.areaToggle} aria-expanded={!isFolded} onClick={() => toggle(a.name)}>
                            <span className={styles.areaChevron} data-folded={isFolded || undefined}>
                              <Icon name="down" size={12} />
                            </span>
                            <AreaName name={a.name} className={styles.areaTitle} />
                            <span className={styles.areaCount} data-count-of={counted}>
                              {a.domains.length}
                            </span>
                          </button>
                        </h2>
                        {!isFolded && (
                          <ul className={styles.grid} data-count-list={counted}>
                            {a.domains.map((d) => (
                              <Card key={d.id} card={d} onOpen={() => open(d.id)} />
                            ))}
                          </ul>
                        )}
                      </section>
                    );
                  })}
                </div>
              </>
            )}
          </Page>
        </div>
        {tidying && <TidyReview repo={repo.path} from="map" onClose={() => setTidying(false)} />}
      </div>
    </>
  );
}
