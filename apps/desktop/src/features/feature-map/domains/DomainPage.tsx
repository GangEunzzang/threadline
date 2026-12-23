import type { DomainPage as DomainPageView, Endpoint, RepoInfo } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useLang, useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { ScreenHeader } from "../../../shared/ScreenHeader";
import { ago, relativeTime } from "../../../shared/time";
import { sortAreas } from "../../../shared/areaLabel";
import { CappedList, Page, Segmented, SidePanel } from "../../../shared/ui";
import { useDomain, useDomainActions, useDomains } from "./api";
import { areaLabel, domainText } from "./domainText";
import styles from "./Domains.module.css";
import { Source } from "../../../entities/source";
import { EndpointPanel } from "./EndpointPanel";
import { coverage, pageCounts } from "./model";
import { Relations } from "./Relations";

const FIRST = 25;
const STEP = 50;
const nf = new Intl.NumberFormat();
/** A list a few rows over its cut shows whole: "1 more" saves nothing. */
const roomy = (n: number, limit: number) => (n <= limit + 4 ? n : limit);

/** `countOf` names the list under the head that holds exactly `count` rows, so the layout guard can hold the two together. */
function Section({ title, count, countOf, children }: { title: string; count?: number; countOf?: string; children: React.ReactNode }) {
  return (
    <section className={styles.section} aria-label={title}>
      <header className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{title}</h2>
        {count !== undefined && (
          <span className={styles.sectionCount} data-count-of={countOf} data-count={countOf ? count : undefined}>
            {nf.format(count)}
          </span>
        )}
      </header>
      {children}
    </section>
  );
}

/** `twin`: another file answers the same method and path, so the file says which one this is. */
function EndpointRow({ e, twin, fresh, selected, onOpen }: { e: Endpoint; twin: boolean; fresh: boolean; selected: boolean; onOpen: () => void }) {
  const t = useT(domainText);
  return (
    <li>
      <button className={styles.endpoint} aria-current={selected ? "true" : undefined} onClick={onOpen}>
        <span className={styles.method} data-method={e.method}>
          {e.method}
        </span>
        <code className={styles.path} title={e.path}>
          {e.path}
        </code>
        {fresh && <Badge tone="accent">{t("new")}</Badge>}
        {e.spec === "spec_only" && (
          <span className={styles.hint} title={t("specOnly")}>
            <Icon name="docs" size={12} />
          </span>
        )}
        <span className={styles.handlerName} title={`${e.file}:${e.line}`}>
          {twin ? e.file : e.handler}
        </span>
        <span className={styles.guard} title={e.auth.length ? t("guarded", { who: e.auth.join(", ") }) : undefined}>
          {e.auth.length > 0 && <Icon name="lock" size={12} />}
        </span>
      </button>
    </li>
  );
}

function Edit({ page, areas, repo, onDone }: { page: DomainPageView; areas: string[]; repo: string; onDone: () => void }) {
  const t = useT(domainText);
  const actions = useDomainActions(repo);
  const lang = useLang((s) => s.lang);
  const [name, setName] = useState(page.card.name);
  const [area, setArea] = useState(page.card.area);
  const busy = actions.edit.isPending;
  const save = async () => {
    const id = page.card.id;
    if (name.trim() && name.trim() !== page.card.name) await actions.edit.mutateAsync({ op: "rename", domain: id, name: name.trim() });
    if (area !== page.card.area) await actions.edit.mutateAsync({ op: "move", domain: id, area });
    onDone();
  };
  return (
    <form
      className={styles.edit}
      onSubmit={(e) => {
        e.preventDefault();
        void save().catch(() => undefined);
      }}
    >
      <input className={styles.input} aria-label={t("name")} value={name} onChange={(e) => setName(e.target.value)} autoFocus />
      <select className={styles.select} aria-label={t("moveTo")} value={area} onChange={(e) => setArea(e.target.value)}>
        {areas.map((a) => (
          <option key={a} value={a}>
            {areaLabel(a, lang)}
          </option>
        ))}
      </select>
      <Button kind="ghost" onClick={onDone} disabled={busy}>
        {t("cancel")}
      </Button>
      <Button type="submit" disabled={busy || !name.trim()}>
        {t("save")}
      </Button>
      {actions.edit.error && <Notice onDismiss={() => actions.edit.reset()}>{actions.edit.error.message}</Notice>}
    </form>
  );
}

/** One domain: its endpoints, data, docs, rules, recent work and tests. */
export function DomainScreen({ repo, id, method, path, file }: { repo: RepoInfo; id: string; method?: string; path?: string; file?: string }) {
  const t = useT(domainText);
  const lang = useLang((s) => s.lang);
  const go = useRoute((s) => s.go);
  const [query, setQuery] = useState("");
  const [more, setMore] = useState({ of: "", n: FIRST });
  const [asked, setAsked] = useState("");
  const [only, setOnly] = useState<string | null>(null);
  const [open, setOpen] = useState<{ method: string; path: string; file?: string } | null>(method && path ? { method, path, file } : null);
  const [peek, setPeek] = useState<{ path: string; line: number } | null>(null);
  const [editing, setEditing] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setAsked(query.trim()), 120);
    return () => window.clearTimeout(timer);
  }, [query]);
  const listed = `${id} ${only ?? ""} ${asked}`;
  const cap = more.of === listed ? more.n : FIRST;
  const first = useDomain(repo.path, id, asked, only);
  const all = useDomains(repo.path).data;
  const actions = useDomainActions(repo.path);
  const p = first.data?.pages[0];
  const crumbs = [{ label: t("map"), to: { name: "map" as const } }, ...(p ? [{ label: areaLabel(p.card.area, lang) }, { label: p.card.name }] : [{ label: id }])];
  if (first.error && !p) {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        <div className={styles.layout}>
          <div className={styles.scroll}>
            <Page>
              <StateCard icon="alert" tone="bad" title={first.error.message} actions={<Button onClick={() => go({ name: "map" })}>{t("backToMap")}</Button>} />
            </Page>
          </div>
        </div>
      </>
    );
  }
  const loaded = first.data?.pages.flatMap((page) => page.endpoints.items) ?? [];
  const endpoints = loaded.slice(0, cap);
  const left = p ? p.endpoints.matching - endpoints.length : 0;
  const showMore = () => {
    const next = cap + STEP;
    setMore({ of: listed, n: next });
    if (p && next > loaded.length && loaded.length < p.endpoints.matching && !first.isFetchingNextPage) void first.fetchNextPage();
  };
  const coveredLine = p ? t("coveredLong", { covered: p.card.covered, total: p.card.coverable }) : "";
  const nameOf = (domain: string) => all?.areas.flatMap((a) => a.domains).find((d) => d.id === domain)?.name ?? domain;
  const groupByDomain = (uses: DomainPageView["uses"]) => [...new Set(uses.map((u) => u.domain))].map((d) => ({ domain: d, tables: uses.filter((u) => u.domain === d).map((u) => u.table) }));
  const kindWord = { task: t("task"), cron: t("cron"), consumer: t("consumer") };
  const n = p ? pageCounts(p) : { rules: 0, everywhere: 0, work: 0, workHidden: 0 };
  return (
    <>
      <ScreenHeader
        crumbs={crumbs}
        tools={
          p && (
            <span className={styles.headActions}>
              {p.card.locked && (
                <Button kind="ghost" icon={<Icon name="unlock" size={14} />} disabled={actions.edit.isPending} onClick={() => actions.edit.mutate({ op: "unlock", domain: id })}>
                  {t("unlock")}
                </Button>
              )}
              <Button kind="ghost" icon={<Icon name="edit" size={14} />} onClick={() => setEditing(true)}>
                {t("rename")}
              </Button>
            </span>
          )
        }
      />
      <div className={styles.layout}>
        <div className={styles.scroll}>
          <Page>
            {!p && (
              <div className={styles.skeletonPage} aria-hidden>
                <span className={styles.bar} />
                <span className={`${styles.bar} ${styles.barShort}`} />
              </div>
            )}
            {p && (
              <>
                <section className={styles.domainHead}>
                  {editing ? (
                    <Edit page={p} areas={all ? sortAreas(all.areas.map((a) => a.name), (a) => a, lang) : [p.card.area]} repo={repo.path} onDone={() => setEditing(false)} />
                  ) : (
                    <div className={styles.heroRow}>
                      <h1 className={styles.hero}>{p.card.name}</h1>
                      {p.card.locked && (
                        <span className={styles.lock} title={t("locked")}>
                          <Icon name="lock" size={12} />
                        </span>
                      )}
                      {p.card.mark === "new" && <Badge tone="accent">{t("new")}</Badge>}
                    </div>
                  )}
                  <p className={styles.muted}>
                    {[
                      t.plural(p.card.endpoints, "endpointOne", "endpointMany", { n: nf.format(p.card.endpoints) }),
                      t.plural(p.card.tables, "tableOne", "tableMany"),
                      p.card.jobs > 0 && t.plural(p.card.jobs, "jobOne", "jobMany"),
                      t.plural(p.card.files, "fileOne", "fileMany", { n: nf.format(p.card.files) }),
                      p.card.commits > 0 && p.card.changed_ms !== null ? t("lastChanged", { commits: t.plural(p.card.commits, "commitOne", "commitMany"), when: ago(Number(p.card.changed_ms)) }) : t("quiet"),
                    ]
                      .filter(Boolean)
                      .join(" · ")}
                  </p>
                  <p className={styles.dirs} aria-label={t("folders")}>
                    {p.card.dirs.map((d) => (
                      <code key={d} className={styles.chip}>
                        {d}
                      </code>
                    ))}
                  </p>
                </section>

                <Section title={t("endpoints")} count={p.endpoints.total}>
                  {p.endpoints.total > 0 && (
                    <div className={styles.toolbar}>
                      <label className={styles.searchBox}>
                        <Icon name="search" size={14} />
                        <input className={styles.searchInput} placeholder={t("search")} aria-label={t("search")} value={query} onChange={(e) => setQuery(e.target.value)} spellCheck={false} />
                      </label>
                      <Segmented className={styles.methods} label={t("method")} value={only ?? ""} onChange={(m) => setOnly(m || null)} options={[{ value: "", label: t("allMethods"), count: p.endpoints.total }, ...p.endpoints.methods.map((m) => ({ value: m.method, label: m.method, count: m.count }))]} />
                    </div>
                  )}
                  {endpoints.length === 0 ? (
                    <p className={styles.emptyLine}>
                      {p.endpoints.total === 0 ? t("noEndpoints") : t("noMatch")}
                      {(query || only) && (
                        <button
                          className={styles.link}
                          onClick={() => {
                            setQuery("");
                            setOnly(null);
                          }}
                        >
                          {t("clear")}
                        </button>
                      )}
                    </p>
                  ) : (
                    <ul className={styles.endpoints}>
                      {endpoints.map((e) => (
                        <EndpointRow
                          key={`${e.method} ${e.path} ${e.file}`}
                          e={e}
                          twin={loaded.some((x) => x !== e && x.method === e.method && x.path === e.path)}
                          fresh={p.endpoints.fresh.includes(`${e.method} ${e.path}`)}
                          selected={open?.method === e.method && open.path === e.path && (!open.file || open.file === e.file)}
                          onOpen={() => {
                            setPeek(null);
                            setOpen({ method: e.method, path: e.path, file: e.file });
                          }}
                        />
                      ))}
                    </ul>
                  )}
                  {left > 0 && (
                    <div className={styles.moreRow}>
                      <Button kind="ghost" disabled={first.isFetchingNextPage && cap >= loaded.length} onClick={showMore}>
                        {t("showMore", { n: Math.min(STEP, left) })}
                      </Button>
                      <span className={styles.muted}>{t("of", { shown: endpoints.length, total: nf.format(p.endpoints.matching) })}</span>
                    </div>
                  )}
                </Section>

                <Section title={t("data")} count={p.tables.length} countOf="domain tables">
                  {p.tables.length === 0 ? (
                    <p className={styles.emptyLine}>{t("noTables")}</p>
                  ) : (
                    <div className={styles.dataGrid} data-plain={!p.tables.some((tb) => tb.relations.length > 0) || undefined}>
                      <CappedList
                        countOf="domain tables"
                        className={styles.rows}
                        items={p.tables}
                        limit={roomy(p.tables.length, 12)}
                        step={40}
                        render={(tb) => (
                          <li key={`${tb.name}-${tb.file}`}>
                            <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: tb.file, line: tb.line }))} aria-current={peek?.path === tb.file && peek.line === tb.line ? "true" : undefined}>
                              <code className={styles.tableName} title={tb.name}>
                                {tb.name}
                              </code>
                              <span className={styles.rowMeta} title={tb.entity}>
                                {tb.entity}
                              </span>
                              <span className={styles.rowEnd}>{tb.columns > 0 && t.plural(tb.columns, "columnOne", "columnMany")}</span>
                            </button>
                          </li>
                        )}
                      />
                      <Relations tables={p.tables} />
                    </div>
                  )}
                  {p.uses.length > 0 && (
                    <p className={styles.uses}>
                      <span className={styles.label}>{t("touches")}</span>
                      {groupByDomain(p.uses).map((g) => (
                        <button key={g.domain} className={styles.useChip} onClick={() => go({ name: "domain", domain: g.domain })} title={g.tables.join(", ")}>
                          {nameOf(g.domain)}
                          <span className={styles.useCount}>{g.tables.length}</span>
                        </button>
                      ))}
                    </p>
                  )}
                  {p.used_by.length > 0 && (
                    <p className={styles.uses}>
                      <span className={styles.label}>{t("touchedBy")}</span>
                      {groupByDomain(p.used_by).map((g) => (
                        <button key={g.domain} className={styles.useChip} onClick={() => go({ name: "domain", domain: g.domain })} title={g.tables.join(", ")}>
                          {nameOf(g.domain)}
                          <span className={styles.useCount}>{g.tables.length}</span>
                        </button>
                      ))}
                    </p>
                  )}
                </Section>

                <div className={styles.columns}>
                  <Section title={t("docs")} count={p.docs.length} countOf="domain docs">
                    {p.docs.length === 0 ? (
                      <p className={styles.emptyLine}>{t("noDocsBody")}</p>
                    ) : (
                      <>
                        <div className={styles.coverage}>
                          <progress className={styles.meter} max={100} value={Math.round(coverage(p.card) * 100)} aria-label={coveredLine} />
                          <span className={styles.muted}>{coveredLine}</span>
                        </div>
                        <CappedList
                          countOf="domain docs"
                          className={styles.rows}
                          items={p.docs}
                          limit={roomy(p.docs.length, 8)}
                          step={40}
                          render={(d) => (
                            <li key={d.path}>
                              <button className={styles.rowButton} onClick={() => go({ name: "docs", path: d.path })}>
                                <span className={styles.rowTitle} title={d.title}>
                                  {d.title}
                                </span>
                                <code className={styles.rowMeta} title={d.path}>
                                  {d.path}
                                </code>
                                <span className={styles.rowEnd}>
                                  {d.stale && (
                                    <span className={styles.stale}>
                                      <span className={styles.dotYou} aria-hidden />
                                      {t("older")}
                                    </span>
                                  )}
                                  {!d.stale && d.mentions > 0 && t("mentions", { n: d.mentions })}
                                </span>
                              </button>
                            </li>
                          )}
                        />
                      </>
                    )}
                  </Section>
                  <Section title={t("rules")} count={n.rules || undefined} countOf="domain rules">
                    {n.rules === 0 ? (
                      <p className={styles.emptyLine}>{t("rulesBody")}</p>
                    ) : (
                      <CappedList
                        countOf="domain rules"
                        className={styles.rows}
                        items={p.rules}
                        limit={roomy(p.rules.length, 8)}
                        render={(r) => (
                          <li key={r.path}>
                            <button className={styles.rowButton} onClick={() => go({ name: "rules", file: r.path })} title={r.rules.slice(0, 3).join(" · ")}>
                              <span className={styles.rowTitle}>{r.title}</span>
                              <code className={styles.rowMeta}>{r.path}</code>
                              <span className={styles.rowEnd}>{t(r.layer)}</span>
                            </button>
                          </li>
                        )}
                      />
                    )}
                    {n.everywhere > 0 && (
                      <p className={styles.elsewhere}>
                        {t.plural(n.everywhere, "rulesElsewhereOne", "rulesElsewhereMany")}
                        <button className={styles.link} onClick={() => go({ name: "rules" })}>
                          {t("openRules")}
                        </button>
                      </p>
                    )}
                  </Section>
                </div>

                <div className={styles.columns}>
                  <Section title={t("work")} count={n.work} countOf={n.workHidden ? undefined : "domain work"}>
                    {p.work.length === 0 ? (
                      <p className={styles.emptyLine}>{t("noWork")}</p>
                    ) : (
                      <CappedList
                        countOf="domain work"
                        className={styles.rows}
                        items={p.work}
                        limit={roomy(p.work.length, 8)}
                        step={40}
                        render={(w) => (
                          <li key={w.commit} className={styles.row}>
                            <code className={styles.sha}>{w.commit}</code>
                            <span className={styles.workTitle} title={w.title}>
                              {w.title}
                            </span>
                            <span className={styles.workPr}>{w.pr !== null && t("pr", { n: w.pr })}</span>
                            <span className={styles.workWhen}>{relativeTime(Number(w.at_ms))}</span>
                          </li>
                        )}
                      />
                    )}
                    {n.workHidden > 0 && <p className={styles.muted}>{t("workCapped", { n: p.work.length })}</p>}
                    {p.threads.length > 0 && (
                      <>
                        <h3 className={styles.label}>{t("threads")}</h3>
                        <CappedList
                          className={styles.rows}
                          items={p.threads}
                          limit={roomy(p.threads.length, 8)}
                          step={40}
                          render={(th) => (
                            <li key={th.id} className={styles.row}>
                              <span className={styles.workTitle} title={th.title}>
                                {th.title}
                              </span>
                              <span className={styles.workWhen}>{relativeTime(Number(th.updated_ms))}</span>
                            </li>
                          )}
                        />
                      </>
                    )}
                  </Section>
                  <Section title={t("tests")} count={p.tests_total} countOf={p.tests_total === p.tests.length ? "domain tests" : undefined}>
                    {p.tests.length === 0 ? (
                      <p className={styles.emptyLine}>{t("noTests")}</p>
                    ) : (
                      <>
                        <CappedList
                          countOf="domain tests"
                          className={styles.rows}
                          items={p.tests}
                          limit={roomy(p.tests.length, 8)}
                          step={40}
                          render={(f) => (
                            <li key={f}>
                              <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: f, line: 1 }))} aria-current={peek?.path === f ? "true" : undefined}>
                                <code className={styles.rowMeta} title={f}>
                                  {f}
                                </code>
                              </button>
                            </li>
                          )}
                        />
                        {p.tests_total > p.tests.length && <p className={styles.muted}>{t("testsCapped", { n: p.tests.length })}</p>}
                      </>
                    )}
                  </Section>
                </div>

                {(p.jobs.length > 0 || p.calls.length > 0) && (
                  <div className={styles.columns}>
                    {p.jobs.length > 0 && (
                      <Section title={t("jobs")} count={p.jobs.length} countOf="domain jobs">
                        <CappedList
                          countOf="domain jobs"
                          className={styles.rows}
                          items={p.jobs}
                          limit={roomy(p.jobs.length, 8)}
                          step={40}
                          render={(j) => (
                            <li key={`${j.file}-${j.line}`}>
                              <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: j.file, line: j.line }))} aria-current={peek?.path === j.file && peek.line === j.line ? "true" : undefined}>
                                <code className={styles.tableName}>{j.name}</code>
                                <span className={styles.rowMeta}>{j.schedule ?? ""}</span>
                                <span className={styles.rowEnd}>{kindWord[j.kind]}</span>
                              </button>
                            </li>
                          )}
                        />
                      </Section>
                    )}
                    {p.calls.length > 0 && (
                      <Section title={t("calls")} count={p.calls.length} countOf="domain calls">
                        <CappedList
                          countOf="domain calls"
                          className={styles.rows}
                          items={p.calls}
                          limit={roomy(p.calls.length, 8)}
                          step={40}
                          render={(c) => (
                            <li key={`${c.file}-${c.line}`}>
                              <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: c.file, line: c.line }))} aria-current={peek?.path === c.file && peek.line === c.line ? "true" : undefined}>
                                <code className={styles.tableName}>{c.target ?? c.via}</code>
                                <span className={styles.rowMeta}>
                                  {c.file}:{c.line}
                                </span>
                                <span className={styles.rowEnd}>{c.via}</span>
                              </button>
                            </li>
                          )}
                        />
                      </Section>
                    )}
                  </div>
                )}
              </>
            )}
          </Page>
        </div>
        {open && <EndpointPanel key={`${open.method} ${open.path} ${open.file ?? ""}`} repo={repo.path} domain={id} method={open.method} path={open.path} file={open.file} onClose={() => setOpen(null)} />}
        {!open && peek && (
          <SidePanel title={peek.path.split("/").pop() ?? peek.path} onClose={() => setPeek(null)} className={styles.panel}>
            <div className={styles.panelBody}>
              <Source repo={repo.path} path={peek.path} line={peek.line} />
            </div>
          </SidePanel>
        )}
      </div>
    </>
  );
}
