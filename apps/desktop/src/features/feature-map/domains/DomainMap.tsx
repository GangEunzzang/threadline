import type { DomainCard, DomainUpdate, DomainsView, RepoInfo } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { type ReactNode, useState } from "react";
import { TidyButton, TidyReview } from "../../../entities/tidy";
import { useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { ScreenHeader } from "../../../shared/ScreenHeader";
import { ago } from "../../../shared/time";
import { useDomainActions, useDomains } from "./api";
import { domainText } from "./domainText";
import styles from "./Domains.module.css";
import { changeCounts, counts, coverage, filterAreas, touched, type Filter } from "./model";

const nf = new Intl.NumberFormat();

function Meter({ value, label }: { value: number; label: string }) {
  return <progress className={styles.meter} max={100} value={Math.round(value * 100)} aria-label={label} />;
}

function Card({ card, onOpen }: { card: DomainCard; onOpen: () => void }) {
  const t = useT(domainText);
  const fresh = card.mark === "new" ? t("new") : card.fresh > 0 ? t.plural(card.fresh, "freshOne", "freshMany") : null;
  const docsDetail = card.docs_stale > 0 ? t.plural(card.docs_stale, "staleOne", "staleMany") : card.coverable > 0 ? t("covered", { covered: card.covered, total: card.coverable }) : "";
  const docsLine = card.docs === 0 ? t("noDocsYet") : [t.plural(card.docs, "docOne", "docMany"), docsDetail].filter(Boolean).join(" · ");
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
        <span className={styles.cardDocs}>
          <Meter value={card.docs === 0 ? 0 : coverage(card)} label={docsLine} />
          <span className={styles.cardDocsText} data-none={card.docs === 0 || undefined}>
            {docsLine}
          </span>
          {card.docs_stale > 0 && <span className={styles.dotYou} aria-hidden />}
        </span>
        <span className={styles.cardFoot}>
          {card.commits > 0 && card.changed_ms !== null ? (
            <span className={styles.activity}>
              <Icon name="branch" size={12} />
              {t("lastChanged", { commits: t.plural(card.commits, "commitOne", "commitMany"), when: ago(Number(card.changed_ms)) })}
            </span>
          ) : (
            <span className={styles.quiet}>{t("quiet")}</span>
          )}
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
          <span className={styles.muted}>{from}</span>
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

/** A backend's map: areas of domains, each with what it serves, how documented it is and how lately it changed. */
export function DomainMap({ repo, tabs, view }: { repo: RepoInfo; tabs?: ReactNode; view: DomainsView | undefined }) {
  const t = useT(domainText);
  const go = useRoute((s) => s.go);
  const query = useDomains(repo.path);
  const actions = useDomainActions(repo.path);
  const [filter, setFilter] = useState<Filter>("all");
  const [area, setArea] = useState<string | null>(null);
  const [tidying, setTidying] = useState(false);
  const v = view;
  const shown = v ? filterAreas(v.areas, filter, area) : [];
  const n = v ? counts(v.areas) : { all: 0, changed: 0, noDocs: 0 };
  const open = (id: string) => go({ name: "domain", domain: id });
  const filters: [Filter, string, number][] = [["all", t("all"), n.all], ["changed", t("changed"), n.changed], ["noDocs", t("noDocs"), n.noDocs]];
  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("map") }]}
        right={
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
        <div className={styles.page}>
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
              <section className={styles.summary}>
                <div className={styles.summaryText}>
                  <h1 className={styles.hero}>{t.plural(n.all, "domainOne", "domainMany")}</h1>
                  <p className={styles.muted}>
                    {t("summary", {
                      endpoints: t.plural(v.endpoints, "endpointOne", "endpointMany", { n: nf.format(v.endpoints) }),
                      tables: t.plural(v.tables, "tableOne", "tableMany", { n: nf.format(v.tables) }),
                      frameworks: v.frameworks.join(", "),
                    })}
                  </p>
                </div>
                <div className={styles.filters}>
                  <span className={styles.segment} role="radiogroup" aria-label={t("filter")}>
                    {filters.map(([id, label, count]) => (
                      <button key={id} role="radio" aria-checked={filter === id} className={filter === id ? styles.segOn : styles.seg} onClick={() => setFilter(id)}>
                        {label}
                        <span className={styles.segCount}>{count}</span>
                      </button>
                    ))}
                  </span>
                  {v.areas.length > 1 && (
                    <select className={styles.select} aria-label={t("area")} value={area ?? ""} onChange={(e) => setArea(e.target.value || null)}>
                      <option value="">{t("allAreas")}</option>
                      {v.areas.map((a) => (
                        <option key={a.name} value={a.name}>
                          {a.name}
                        </option>
                      ))}
                    </select>
                  )}
                </div>
              </section>
              {v.truncated && <Notice tone="info">{t("partial")}</Notice>}
              {v.updates.map((u) => (
                <Update key={u.id} update={u} onSeen={() => actions.seen.mutate(u.id)} onOpen={open} />
              ))}
              {shown.length === 0 && (
                <StateCard
                  icon="search"
                  size="inline"
                  title={t("noneTitle")}
                  actions={
                    <Button
                      onClick={() => {
                        setFilter("all");
                        setArea(null);
                      }}
                    >
                      {t("showAll")}
                    </Button>
                  }
                >
                  {t("noneBody")}
                </StateCard>
              )}
              {shown.map((a) => (
                <section key={a.name} className={styles.area} aria-label={a.name}>
                  <header className={styles.areaHead}>
                    <h2 className={styles.areaTitle}>{a.name}</h2>
                    <span className={styles.areaCount}>{t.plural(a.domains.length, "domainOne", "domainMany")}</span>
                  </header>
                  <ul className={styles.grid}>
                    {a.domains.map((d) => (
                      <Card key={d.id} card={d} onOpen={() => open(d.id)} />
                    ))}
                  </ul>
                </section>
              ))}
            </>
          )}
        </div>
        {tidying && <TidyReview repo={repo.path} from="map" onClose={() => setTidying(false)} />}
      </div>
    </>
  );
}
