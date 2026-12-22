import { openUrl } from "@tauri-apps/plugin-opener";
import type { Decision, DecisionDraft, DecisionsView, FeatureId, RepoInfo } from "@threadline/api-client";
import { Badge, Button, Icon, StateCard } from "@threadline/ui";
import { useEffect, useId, useMemo, useRef, useState, type ReactNode } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { useDecisionActions, useDecisions } from "./api";
import styles from "./Decisions.module.css";
import { areasOf, byMonth, counts, filter, FILTERS, sourceRoute, tone, type StatusFilter } from "./model";
import { text } from "./text";

type Actions = ReturnType<typeof useDecisionActions>;

function monthLabel(month: string, undated: string): string {
  if (!month) return undated;
  const [y, m] = month.split("-").map(Number);
  return new Date(y ?? 1970, (m ?? 1) - 1, 1).toLocaleDateString(undefined, { year: "numeric", month: "long" });
}

function From({ draft }: { draft: DecisionDraft }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const to = sourceRoute(draft.link);
  const label = t("from", { kind: t(draft.kind), from: draft.from });
  if (!to) return <span className={styles.meta}>{label}</span>;
  const open = () => ("url" in to ? void openUrl(to.url) : go(to.name === "feature" ? { name: "feature", id: to.id as FeatureId } : { name: "thread", id: to.id }));
  return (
    <button className={styles.metaLink} title={label} onClick={open}>
      {label}
    </button>
  );
}

function Field({ label, children }: { label: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className={styles.field}>
      <label className={styles.fieldLabel} htmlFor={id}>
        {label}
      </label>
      {children(id)}
    </div>
  );
}

export function ProposalCard({ draft, view, actions, focused }: { draft: DecisionDraft; view: DecisionsView; actions: Actions; focused: boolean }) {
  const t = useT(text);
  const [edit, setEdit] = useState(focused);
  const [d, setD] = useState(draft);
  const ref = useRef<HTMLElement>(null);
  useEffect(() => {
    if (focused) ref.current?.scrollIntoView({ block: "center" });
  }, [focused]);
  const busy = actions.accept.isPending || actions.dismiss.isPending;
  const where = view.private ? t("writesPrivate") : t("writesTo", { dir: view.convention.dir });
  const replaceable = view.decisions.filter((x) => x.status === "accepted" || x.status === "proposed");
  return (
    <section ref={ref} className={focused ? `${styles.card} ${styles.focused}` : styles.card} aria-label={d.title}>
      <span className={styles.cardIcon} aria-hidden>
        <Icon name="decision" size={16} />
      </span>
      <div className={styles.cardText}>
        <h2 className={styles.cardTitle}>{d.title}</h2>
        <p className={styles.cardMeta}>
          <From draft={draft} />
          <span className={styles.meta}>{ago(draft.at_ms)}</span>
          {d.area && <span className={styles.chip}>{d.area}</span>}
        </p>
        {edit ? (
          <div className={styles.form}>
            <Field label={t("fieldTitle")}>{(id) => <input id={id} className={styles.input} value={d.title} onChange={(e) => setD({ ...d, title: e.target.value })} />}</Field>
            <div className={styles.formRow}>
              <Field label={t("fieldArea")}>
                {(id) => (
                  <select id={id} className={styles.select} value={d.area ?? ""} onChange={(e) => setD({ ...d, area: e.target.value || null })}>
                    <option value="">{t("noArea")}</option>
                    {areasOf(view).map((a) => (
                      <option key={a} value={a}>
                        {a}
                      </option>
                    ))}
                  </select>
                )}
              </Field>
              <Field label={t("fieldSupersedes")}>
                {(id) => (
                  <select id={id} className={styles.select} value={d.supersedes ?? ""} onChange={(e) => setD({ ...d, supersedes: e.target.value || null })}>
                    <option value="">{t("nothing")}</option>
                    {replaceable.map((x) => (
                      <option key={x.path} value={x.path}>
                        {x.number != null ? `${x.number}. ${x.title}` : x.title}
                      </option>
                    ))}
                  </select>
                )}
              </Field>
            </div>
            <Field label={t("fieldContext")}>{(id) => <textarea id={id} className={styles.textarea} rows={2} value={d.context} onChange={(e) => setD({ ...d, context: e.target.value })} />}</Field>
            <Field label={t("fieldDecision")}>{(id) => <textarea id={id} className={styles.textarea} rows={2} value={d.decision} onChange={(e) => setD({ ...d, decision: e.target.value })} />}</Field>
            <Field label={t("fieldConsequences")}>{(id) => <textarea id={id} className={styles.textarea} rows={2} value={d.consequences} onChange={(e) => setD({ ...d, consequences: e.target.value })} />}</Field>
          </div>
        ) : (
          <dl className={styles.sections}>
            <dt>{t("context")}</dt>
            <dd>{d.context}</dd>
            <dt>{t("decision")}</dt>
            <dd>{d.decision}</dd>
            {d.consequences && (
              <>
                <dt>{t("consequences")}</dt>
                <dd>{d.consequences}</dd>
              </>
            )}
          </dl>
        )}
        <p className={styles.where}>{where}</p>
      </div>
      <div className={styles.cardActions}>
        <Button kind="ghost" disabled={busy} onClick={() => actions.dismiss.mutate(draft.id)}>
          {t("dismiss")}
        </Button>
        <Button kind="ghost" onClick={() => setEdit(!edit)}>
          {edit ? t("doneEditing") : t("edit")}
        </Button>
        <Button disabled={busy} onClick={() => actions.accept.mutate(d)}>
          {t("keep")}
        </Button>
      </div>
    </section>
  );
}

function Row({ d, all, open, onToggle, onJump, view, actions }: { d: Decision; all: Decision[]; open: boolean; onToggle: () => void; onJump: (path: string) => void; view: DecisionsView; actions: Actions }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const titleOf = (path: string) => all.find((x) => x.path === path)?.title ?? path;
  const detail = useId();
  return (
    <li className={styles.item} id={`decision-${d.path}`}>
      <button className={open ? `${styles.row} ${styles.rowOpen}` : styles.row} aria-expanded={open} aria-controls={detail} onClick={onToggle}>
        <span className={styles.num}>{d.number != null ? String(d.number).padStart(4, "0") : "—"}</span>
        <span className={d.status === "superseded" || d.status === "deprecated" ? styles.titleOld : styles.title} title={d.title}>
          {d.title}
        </span>
        <span className={styles.areas}>
          {d.areas.slice(0, 2).map((a) => (
            <span key={a} className={styles.chip}>
              {a}
            </span>
          ))}
        </span>
        <span className={styles.status}>
          <Badge tone={tone(d.status)}>{t(d.status)}</Badge>
        </span>
        <span className={styles.date}>{d.date ?? ""}</span>
      </button>
      {open && (
        <div id={detail} className={styles.detail}>
          <dl className={styles.sections}>
            {d.context && (
              <>
                <dt>{t("context")}</dt>
                <dd>{d.context}</dd>
              </>
            )}
            {d.decision && (
              <>
                <dt>{t("decision")}</dt>
                <dd>{d.decision}</dd>
              </>
            )}
            {d.consequences && (
              <>
                <dt>{t("consequences")}</dt>
                <dd>{d.consequences}</dd>
              </>
            )}
            {d.supersedes.length > 0 && (
              <>
                <dt>{t("supersedesLabel")}</dt>
                <dd>
                  {d.supersedes.map((p) => (
                    <button key={p} className={styles.link} onClick={() => onJump(p)}>
                      {titleOf(p)}
                    </button>
                  ))}
                </dd>
              </>
            )}
            {d.superseded_by.length > 0 && (
              <>
                <dt>{t("supersededBy")}</dt>
                <dd>
                  {d.superseded_by.map((p) => (
                    <button key={p} className={styles.link} onClick={() => onJump(p)}>
                      {titleOf(p)}
                    </button>
                  ))}
                </dd>
              </>
            )}
          </dl>
          <div className={styles.detailActions}>
            <code className={styles.path}>{d.path}</code>
            {d.status === "accepted" && (
              <Button kind="ghost" disabled={actions.status.isPending} onClick={() => actions.status.mutate({ path: d.path, status: "deprecated" })}>
                {t("markDeprecated")}
              </Button>
            )}
            {(d.status === "deprecated" || d.status === "proposed") && (
              <Button kind="ghost" disabled={actions.status.isPending} onClick={() => actions.status.mutate({ path: d.path, status: "accepted" })}>
                {t("markAccepted")}
              </Button>
            )}
            {!view.private && (
              <Button kind="ghost" onClick={() => go({ name: "docs", path: d.path })}>
                {t("openInDocs")}
              </Button>
            )}
          </div>
        </div>
      )}
    </li>
  );
}

function Timeline({ view, actions }: { view: DecisionsView; actions: Actions }) {
  const t = useT(text);
  const [query, setQuery] = useState("");
  const [status, setStatus] = useState<StatusFilter>("all");
  const [area, setArea] = useState("");
  const [open, setOpen] = useState<string | null>(null);
  const shown = useMemo(() => filter(view.decisions, query, status, area), [view.decisions, query, status, area]);
  const n = counts(view.decisions);
  const jump = (path: string) => {
    setStatus("all");
    setQuery("");
    setArea("");
    setOpen(path);
    requestAnimationFrame(() => document.getElementById(`decision-${path}`)?.scrollIntoView({ block: "center" }));
  };
  return (
    <section className={styles.timeline} aria-label={t("decisions")}>
      <div className={styles.filters}>
        <label className={styles.search}>
          <Icon name="search" size={14} />
          <input aria-label={t("search")} placeholder={t("search")} value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
        <span className={styles.segment} role="tablist" aria-label={t("statusFilter")}>
          {FILTERS.map((f) => (
            <button key={f} role="tab" aria-selected={status === f} className={status === f ? styles.segOn : styles.seg} onClick={() => setStatus(f)}>
              {t(f)}
              <span className={styles.segCount}>{n[f]}</span>
            </button>
          ))}
        </span>
        <select aria-label={t("fieldArea")} className={styles.select} value={area} onChange={(e) => setArea(e.target.value)}>
          <option value="">{t("allAreas")}</option>
          {areasOf(view).map((a) => (
            <option key={a} value={a}>
              {a}
            </option>
          ))}
        </select>
      </div>
      {shown.length === 0 ? (
        <div className={styles.noMatch}>
          <span>{t("noMatch")}</span>
          <Button kind="ghost" onClick={() => (setQuery(""), setStatus("all"), setArea(""))}>
            {t("clear")}
          </Button>
        </div>
      ) : (
        byMonth(shown).map((g) => (
          <div key={g.month} className={styles.month}>
            <h3 className={styles.monthTitle}>{monthLabel(g.month, t("undated"))}</h3>
            <ul className={styles.items}>
              {g.items.map((d) => (
                <Row key={d.path} d={d} all={view.decisions} open={open === d.path} onToggle={() => setOpen(open === d.path ? null : d.path)} onJump={jump} view={view} actions={actions} />
              ))}
            </ul>
          </div>
        ))
      )}
    </section>
  );
}

export function DecisionsScreen({ repo, id }: { repo: RepoInfo; id?: string }) {
  const t = useT(text);
  const q = useDecisions(repo.path);
  const actions = useDecisionActions(repo.path);
  const view = q.data;
  const header = <ScreenHeader crumbs={[{ label: t("decisions") }]} right={view && view.decisions.length > 0 ? <span className={styles.total}>{view.decisions.length === 1 ? t("countOne") : t("count", { n: view.decisions.length })}</span> : undefined} />;
  if (q.isError && !view) {
    return (
      <>
        {header}
        <div className={styles.emptyPage}>
          <StateCard icon="alert" tone="bad" size="page" title={t("loadFailed")} role="alert" actions={<Button onClick={() => void q.refetch()}>{t("retry")}</Button>}>
            {q.error.message}
          </StateCard>
        </div>
      </>
    );
  }
  if (!view) {
    return (
      <>
        {header}
        <div className={styles.page} aria-busy="true" aria-label={t("loading")}>
          {[0, 1, 2, 3, 4].map((i) => (
            <span key={i} className={styles.skeleton} />
          ))}
        </div>
      </>
    );
  }
  const error = actions.accept.error ?? actions.dismiss.error ?? actions.status.error;
  const empty = view.decisions.length === 0 && view.proposals.length === 0;
  return (
    <>
      {header}
      <div className={styles.body}>
        {empty ? (
          <div className={styles.emptyPage}>
            <StateCard icon="decision" size="page" title={t("emptyTitle")}>
              {t("emptyHelp")}
            </StateCard>
          </div>
        ) : (
          <div className={styles.page}>
            {error && <Notice onDismiss={() => [actions.accept, actions.dismiss, actions.status].forEach((m) => m.reset())}>{error.message}</Notice>}
            {view.proposals.length > 0 && (
              <section className={styles.proposals} aria-label={t("caught")}>
                <header className={styles.sectionHead}>
                  <h2 className={styles.sectionTitle}>{t("caught")}</h2>
                  <span className={styles.count}>{view.proposals.length}</span>
                  <span className={styles.sectionHint}>{t("caughtHint")}</span>
                </header>
                {view.proposals.map((p) => (
                  <ProposalCard key={p.id} draft={p} view={view} actions={actions} focused={p.id === id} />
                ))}
              </section>
            )}
            {view.decisions.length > 0 && <Timeline view={view} actions={actions} />}
          </div>
        )}
      </div>
    </>
  );
}
