import type { DomainPage as Page, Endpoint, RepoInfo } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { useEffect, useState } from "react";
import { useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { ScreenHeader } from "../../../shared/ScreenHeader";
import { ago } from "../../../shared/time";
import { useDomain, useDomainActions, useDomains } from "./api";
import { domainText } from "./domainText";
import styles from "./Domains.module.css";
import { Source } from "../../../entities/source";
import { EndpointPanel } from "./EndpointPanel";
import { coverage } from "./model";
import { Relations } from "./Relations";

const PAGE = 100;
const nf = new Intl.NumberFormat();

function Section({ title, count, children }: { title: string; count?: number; children: React.ReactNode }) {
  return (
    <section className={styles.section} aria-label={title}>
      <header className={styles.sectionHead}>
        <h2 className={styles.sectionTitle}>{title}</h2>
        {count !== undefined && <span className={styles.sectionCount}>{nf.format(count)}</span>}
      </header>
      {children}
    </section>
  );
}

function EndpointRow({ e, fresh, selected, onOpen }: { e: Endpoint; fresh: boolean; selected: boolean; onOpen: () => void }) {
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
          {e.handler}
        </span>
        <span className={styles.guard} title={e.auth.length ? t("guarded", { who: e.auth.join(", ") }) : undefined}>
          {e.auth.length > 0 && <Icon name="lock" size={12} />}
        </span>
      </button>
    </li>
  );
}

function Edit({ page, areas, repo, onDone }: { page: Page; areas: string[]; repo: string; onDone: () => void }) {
  const t = useT(domainText);
  const actions = useDomainActions(repo);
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
            {a}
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
export function DomainScreen({ repo, id, method, path }: { repo: RepoInfo; id: string; method?: string; path?: string }) {
  const t = useT(domainText);
  const go = useRoute((s) => s.go);
  const [query, setQuery] = useState("");
  const [asked, setAsked] = useState("");
  const [only, setOnly] = useState<string | null>(null);
  const [open, setOpen] = useState<{ method: string; path: string } | null>(method && path ? { method, path } : null);
  const [peek, setPeek] = useState<{ path: string; line: number } | null>(null);
  const [editing, setEditing] = useState(false);
  useEffect(() => {
    const timer = window.setTimeout(() => setAsked(query.trim()), 120);
    return () => window.clearTimeout(timer);
  }, [query]);
  const first = useDomain(repo.path, id, asked, only);
  const all = useDomains(repo.path).data;
  const actions = useDomainActions(repo.path);
  const p = first.data?.pages[0];
  const crumbs = [{ label: t("map"), to: { name: "map" as const } }, ...(p ? [{ label: p.card.area }, { label: p.card.name }] : [{ label: id }])];
  if (first.error && !p) {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        <div className={styles.layout}>
          <div className={styles.page}>
            <StateCard icon="alert" tone="bad" title={first.error.message} actions={<Button onClick={() => go({ name: "map" })}>{t("backToMap")}</Button>} />
          </div>
        </div>
      </>
    );
  }
  const endpoints = first.data?.pages.flatMap((page) => page.endpoints.items) ?? [];
  const left = p ? p.endpoints.matching - endpoints.length : 0;
  const nameOf = (domain: string) => all?.areas.flatMap((a) => a.domains).find((d) => d.id === domain)?.name ?? domain;
  const groupByDomain = (uses: Page["uses"]) => [...new Set(uses.map((u) => u.domain))].map((d) => ({ domain: d, tables: uses.filter((u) => u.domain === d).map((u) => u.table) }));
  const kindWord = { task: t("task"), cron: t("cron"), consumer: t("consumer") };
  return (
    <>
      <ScreenHeader
        crumbs={crumbs}
        right={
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
        <div className={styles.page}>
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
                  <Edit page={p} areas={all?.areas.map((a) => a.name) ?? [p.card.area]} repo={repo.path} onDone={() => setEditing(false)} />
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
                    <span className={styles.methods} role="radiogroup" aria-label={t("method")}>
                      <button role="radio" aria-checked={only === null} className={only === null ? styles.chipOn : styles.chipOff} onClick={() => setOnly(null)}>
                        {t("allMethods")}
                      </button>
                      {p.endpoints.methods.map((m) => (
                        <button key={m.method} role="radio" aria-checked={only === m.method} className={only === m.method ? styles.chipOn : styles.chipOff} onClick={() => setOnly(only === m.method ? null : m.method)}>
                          {m.method}
                          <span className={styles.segCount}>{m.count}</span>
                        </button>
                      ))}
                    </span>
                  </div>
                )}
                {endpoints.length === 0 ? (
                  <p className={styles.emptyLine}>
                    {t("noMatch")}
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
                        key={`${e.method} ${e.path}`}
                        e={e}
                        fresh={p.endpoints.fresh.includes(`${e.method} ${e.path}`)}
                        selected={open?.method === e.method && open.path === e.path}
                        onOpen={() => {
                          setPeek(null);
                          setOpen({ method: e.method, path: e.path });
                        }}
                      />
                    ))}
                  </ul>
                )}
                {left > 0 && (
                  <div className={styles.moreRow}>
                    <span className={styles.muted}>{t("of", { shown: endpoints.length, total: nf.format(p.endpoints.matching) })}</span>
                    <Button kind="ghost" disabled={first.isFetchingNextPage} onClick={() => void first.fetchNextPage()}>
                      {t("showMore", { n: Math.min(PAGE, left) })}
                    </Button>
                  </div>
                )}
              </Section>

              <Section title={t("data")} count={p.tables.length}>
                {p.tables.length === 0 ? (
                  <p className={styles.emptyLine}>{t("noTables")}</p>
                ) : (
                  <div className={styles.dataGrid}>
                    <ul className={styles.rows}>
                      {p.tables.map((tb) => (
                        <li key={`${tb.name}-${tb.file}`}>
                          <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: tb.file, line: tb.line }))} aria-current={peek?.path === tb.file && peek.line === tb.line ? "true" : undefined}>
                            <code className={styles.tableName}>{tb.name}</code>
                            <span className={styles.rowMeta}>{tb.entity}</span>
                            <span className={styles.rowEnd}>{tb.columns > 0 && t.plural(tb.columns, "columnOne", "columnMany")}</span>
                          </button>
                        </li>
                      ))}
                    </ul>
                    <Relations tables={p.tables} />
                  </div>
                )}
                {p.uses.length > 0 && (
                  <p className={styles.uses}>
                    <span className={styles.label}>{t("touches")}</span>
                    {groupByDomain(p.uses).map((g) => (
                      <button key={g.domain} className={styles.useChip} onClick={() => go({ name: "domain", domain: g.domain })} title={g.tables.join(", ")}>
                        {nameOf(g.domain)}
                        <span className={styles.segCount}>{g.tables.length}</span>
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
                        <span className={styles.segCount}>{g.tables.length}</span>
                      </button>
                    ))}
                  </p>
                )}
              </Section>

              <div className={styles.columns}>
                <Section title={t("docs")} count={p.docs.length}>
                  {p.docs.length === 0 ? (
                    <p className={styles.emptyLine}>{t("noDocsBody")}</p>
                  ) : (
                    <>
                      <div className={styles.coverage}>
                        <progress className={styles.meter} max={100} value={Math.round(coverage(p.card) * 100)} aria-label={t("covered", { covered: p.card.covered, total: p.card.coverable })} />
                        <span className={styles.muted}>{t("covered", { covered: p.card.covered, total: p.card.coverable })}</span>
                      </div>
                      <ul className={styles.rows}>
                        {p.docs.map((d) => (
                          <li key={d.path}>
                            <button className={styles.rowButton} onClick={() => go({ name: "docs", path: d.path })}>
                              <span className={styles.rowTitle}>{d.title}</span>
                              <code className={styles.rowMeta}>{d.path}</code>
                              <span className={styles.rowEnd}>
                                {d.stale && (
                                  <span className={styles.stale} title={t("older")}>
                                    <span className={styles.dotYou} aria-hidden />
                                    {t("older")}
                                  </span>
                                )}
                                {!d.stale && d.mentions > 0 && t("mentions", { n: d.mentions })}
                              </span>
                            </button>
                          </li>
                        ))}
                      </ul>
                    </>
                  )}
                </Section>
                <Section title={t("rules")} count={p.rules.length || undefined}>
                  {p.rules.length === 0 ? (
                    <p className={styles.emptyLine}>{t("rulesBody")}</p>
                  ) : (
                    <ul className={styles.rows}>
                      {p.rules.map((r) => (
                        <li key={r.path}>
                          <button className={styles.rowButton} onClick={() => go({ name: "rules", file: r.path })} title={r.rules.slice(0, 3).join(" · ")}>
                            <span className={styles.rowTitle}>{r.title}</span>
                            <code className={styles.rowMeta}>{r.path}</code>
                            <span className={styles.rowEnd}>{t(r.layer)}</span>
                          </button>
                        </li>
                      ))}
                    </ul>
                  )}
                </Section>
              </div>

              <div className={styles.columns}>
                <Section title={t("work")} count={p.card.commits}>
                  {p.work.length === 0 ? (
                    <p className={styles.emptyLine}>{t("noWork")}</p>
                  ) : (
                    <ul className={styles.rows}>
                      {p.work.map((w) => (
                        <li key={w.commit} className={styles.row}>
                          <code className={styles.sha}>{w.commit}</code>
                          <span className={styles.rowTitle} title={w.title}>
                            {w.title}
                          </span>
                          <span className={styles.rowEnd}>
                            {w.pr !== null && `#${w.pr} · `}
                            {ago(Number(w.at_ms))}
                          </span>
                        </li>
                      ))}
                    </ul>
                  )}
                  {p.threads.length > 0 && (
                    <>
                      <h3 className={styles.label}>{t("threads")}</h3>
                      <ul className={styles.rows}>
                        {p.threads.map((th) => (
                          <li key={th.id} className={styles.row}>
                            <span className={styles.rowTitle} title={th.title}>
                              {th.title}
                            </span>
                            <span className={styles.rowEnd}>{ago(Number(th.updated_ms))}</span>
                          </li>
                        ))}
                      </ul>
                    </>
                  )}
                </Section>
                <Section title={t("tests")} count={p.tests_total}>
                  {p.tests.length === 0 ? (
                    <p className={styles.emptyLine}>{t("noTests")}</p>
                  ) : (
                    <ul className={styles.rows}>
                      {p.tests.slice(0, 8).map((f) => (
                        <li key={f}>
                          <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: f, line: 1 }))} aria-current={peek?.path === f ? "true" : undefined}>
                            <code className={styles.rowMeta}>{f}</code>
                          </button>
                        </li>
                      ))}
                      {p.tests_total > 8 && <li className={styles.muted}>{t("testsMore", { n: p.tests_total - 8 })}</li>}
                    </ul>
                  )}
                </Section>
              </div>

              {(p.jobs.length > 0 || p.calls.length > 0) && (
                <div className={styles.columns}>
                  {p.jobs.length > 0 && (
                    <Section title={t("jobs")} count={p.jobs.length}>
                      <ul className={styles.rows}>
                        {p.jobs.map((j) => (
                          <li key={`${j.file}-${j.line}`}>
                            <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: j.file, line: j.line }))} aria-current={peek?.path === j.file && peek.line === j.line ? "true" : undefined}>
                              <code className={styles.tableName}>{j.name}</code>
                              <span className={styles.rowMeta}>{j.schedule ?? ""}</span>
                              <span className={styles.rowEnd}>{kindWord[j.kind]}</span>
                            </button>
                          </li>
                        ))}
                      </ul>
                    </Section>
                  )}
                  {p.calls.length > 0 && (
                    <Section title={t("calls")} count={p.calls.length}>
                      <ul className={styles.rows}>
                        {p.calls.map((c) => (
                          <li key={`${c.file}-${c.line}`}>
                            <button className={styles.rowButton} onClick={() => (setOpen(null), setPeek({ path: c.file, line: c.line }))} aria-current={peek?.path === c.file && peek.line === c.line ? "true" : undefined}>
                              <code className={styles.tableName}>{c.target ?? c.via}</code>
                              <span className={styles.rowMeta}>
                                {c.file}:{c.line}
                              </span>
                              <span className={styles.rowEnd}>{c.via}</span>
                            </button>
                          </li>
                        ))}
                      </ul>
                    </Section>
                  )}
                </div>
              )}
            </>
          )}
        </div>
        {open && <EndpointPanel key={`${open.method} ${open.path}`} repo={repo.path} method={open.method} path={open.path} onClose={() => setOpen(null)} />}
        {!open && peek && (
          <aside className={styles.panel} aria-label={peek.path}>
            <div className={styles.panelHead}>
              <code className={styles.panelPath} title={peek.path}>
                {peek.path}
              </code>
              <button className={styles.iconButton} aria-label={t("close")} onClick={() => setPeek(null)}>
                <Icon name="x" size={14} />
              </button>
            </div>
            <Source repo={repo.path} path={peek.path} line={peek.line} />
          </aside>
        )}
      </div>
    </>
  );
}
