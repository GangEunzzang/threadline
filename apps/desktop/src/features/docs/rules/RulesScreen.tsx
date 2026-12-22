import type { ConsentAsk, EnforceView, FeatureView, RepoInfo, RuleCheck, RuleFile, RuleFinding, RulePointer, RulesView } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { Fragment, useMemo, useRef, useState, type ReactNode } from "react";
import { useHookConsent } from "../../../entities/term-agent";
import { useT } from "../../../shared/i18n";
import { useMachine } from "../../../shared/machine";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { ScreenHeader } from "../../../shared/ScreenHeader";
import { ago } from "../../../shared/time";
import { DocMarkdown, type DocContext } from "../DocMarkdown";
import { docBody, withTitle } from "../model";
import { planContextHook, suggestCheck, useContextHook, useEnforce, useEnforceActions, useRuleActions, useRuleText, useRules } from "./api";
import { CheckEditor, CorrectionCard, EnforcedPanel, type EnforceActions, type EnforceRule, type OpenEditor } from "./Enforce";
import { checkFor, checksFor, draftFor, ordered } from "./enforceModel";
import { enforceText } from "./enforceText";
import { appliesTo, fileName, groups, inRepo, loadedInRuns, needsStarter, pairs, type Group } from "./model";
import styles from "./Rules.module.css";
import { text } from "./text";

type Actions = ReturnType<typeof useRuleActions>;
type Open = (path: string) => void;

function Applies({ file, max }: { file: RuleFile; max?: number }) {
  const t = useT(text);
  const { shown, more } = appliesTo(file, max);
  if (shown.length === 0) return <span className={styles.everywhere}>{t("everywhere")}</span>;
  return (
    <span className={styles.chips}>
      {shown.map((s) => (
        <span key={`${s.path}${s.label}`} className={s.path ? styles.pathChip : styles.chip} title={s.label}>
          {s.label}
        </span>
      ))}
      {more > 0 && <span className={styles.moreChip}>{t("moreApplies", { n: more })}</span>}
    </span>
  );
}

function Row({ file, tag, enforced = 0, onOpen }: { file: RuleFile; tag?: string; enforced?: number; onOpen: Open }) {
  const t = useT(text);
  const te = useT(enforceText);
  const lines = file.rules.length > 0 ? file.rules.slice(0, 4).join(" · ") : file.summary;
  const loaded = loadedInRuns(file, useMachine().data?.prefs.user_tools);
  return (
    <li>
      <button className={styles.row} onClick={() => onOpen(file.path)} title={file.path}>
        <span className={styles.cellFile}>
          <span className={styles.fileTitle}>
            <span className={styles.ellipsis}>{file.title}</span>
            {tag && <span className={styles.tag}>{tag}</span>}
            {!loaded && (
              <span className={styles.tag} title={file.kind === "instructions" || file.kind === "linked" ? t("notInRunsHelp") : t("notInRunsTools")}>
                {t("notInRuns")}
              </span>
            )}
            {enforced > 0 && (
              <span className={styles.tag}>
                <span className={styles.dotOk} aria-hidden />
                {te("enforcedCount", { n: enforced })}
              </span>
            )}
          </span>
          <code className={styles.filePath}>{file.path}</code>
        </span>
        <span className={lines ? styles.cellRules : styles.cellNone}>{lines || t("noRules")}</span>
        <span className={styles.cellApplies}>
          <Applies file={file} />
        </span>
        <span className={styles.cellChanged}>{file.changed_ms ? ago(file.changed_ms) : ""}</span>
      </button>
    </li>
  );
}

function GroupSection({ group, enforce, onOpen }: { group: Group; enforce?: EnforceView; onOpen: Open }) {
  const t = useT(text);
  const [linked, setLinked] = useState(false);
  const layered = group.key === "skills" || group.key === "agents" || group.key === "commands";
  return (
    <section className={styles.group} aria-label={t(group.key)}>
      <header className={styles.groupHead}>
        <h2 className={styles.groupTitle}>{t(group.key)}</h2>
        <span className={styles.groupCount}>{group.files.length}</span>
        <span className={styles.groupHint}>{t(`${group.key}Hint`)}</span>
      </header>
      <ul className={styles.rows}>
        {group.files.map((f) => (
          <Row key={f.path} file={f} tag={layered ? t(f.layer) : undefined} enforced={checksFor(enforce, f.path).length} onOpen={onOpen} />
        ))}
      </ul>
      {group.linked.length > 0 && (
        <>
          <button className={styles.linkedToggle} aria-expanded={linked} onClick={() => setLinked(!linked)}>
            <span className={linked ? styles.chevOpen : styles.chev} aria-hidden>
              <Icon name="chev" size={12} />
            </span>
            {group.linked.length === 1 ? t("linkedDocsOne") : t("linkedDocs", { n: group.linked.length })}
          </button>
          {linked && (
            <ul className={`${styles.rows} ${styles.linkedRows}`}>
              {group.linked.map((f) => (
                <Row key={f.path} file={f} enforced={checksFor(enforce, f.path).length} onOpen={onOpen} />
              ))}
            </ul>
          )}
        </>
      )}
    </section>
  );
}

function AskCard({ ask, primary, actions }: { ask: ConsentAsk; primary: boolean; actions: Actions }) {
  const t = useT(text);
  const from = ask.pointers[0]?.file ?? "";
  const shown = ask.pointers.slice(0, 3);
  const busy = actions.consent.isPending;
  return (
    <section className={styles.card} aria-label={t("askTitle", { folder: ask.folder })}>
      <span className={`${styles.cardIcon} ${styles.you}`} aria-hidden>
        <Icon name="folder" size={16} />
      </span>
      <div className={styles.cardText}>
        <h2 className={styles.cardTitle}>{t("askTitle", { folder: ask.folder })}</h2>
        <p className={styles.cardBody}>{ask.pointers.length === 1 ? t("askBodyOne", { file: from }) : t("askBody", { file: from, n: ask.pointers.length })}</p>
        <ul className={styles.cardList}>
          {shown.map((p) => (
            <li key={`${p.file}${p.text}`}>
              <code className={styles.mono}>{p.text}</code>
            </li>
          ))}
          {ask.pointers.length > shown.length && <li className={styles.cardMeta}>{t("andMore", { n: ask.pointers.length - shown.length })}</li>}
        </ul>
        <p className={styles.cardNote}>
          <Icon name="lock" size={12} />
          {t("askNote")}
        </p>
      </div>
      <div className={styles.cardActions}>
        <Button kind="ghost" disabled={busy} onClick={() => actions.consent.mutate({ folder: ask.folder, allow: false })}>
          {t("refuse")}
        </Button>
        <Button kind={primary ? "primary" : "secondary"} disabled={busy} onClick={() => actions.consent.mutate({ folder: ask.folder, allow: true })}>
          {t("allow")}
        </Button>
      </div>
    </section>
  );
}

function FindingCard({ finding, actions, onOpen, onSettled }: { finding: RuleFinding; actions: Actions; onOpen: Open; onSettled: (f: FeatureView) => void }) {
  const t = useT(text);
  const [a, b] = [fileName(finding.files[0] ?? ""), fileName(finding.files[1] ?? "")];
  const n = finding.count;
  const busy = actions.dismiss.isPending || actions.repoint.isPending || actions.settle.isPending;
  const settle = () => actions.settle.mutate(finding.id, { onSuccess: onSettled });
  const head =
    finding.kind === "broken"
      ? { title: t("brokenTitle", { file: a }), body: t("brokenBody") }
      : finding.kind === "conflict"
        ? { title: t("conflictTitle", { a, b }), body: t("conflictBody") }
        : finding.kind === "differs"
          ? { title: t("differsTitle", { a, b }), body: n === 1 ? t("differsBodyOne") : t("differsBody", { n }) }
          : { title: t("duplicateTitle", { a, b }), body: n === 1 ? t("duplicateBodyOne") : t("duplicateBody", { n }) };
  const first = finding.lines[0];
  return (
    <section className={styles.card} aria-label={head.title}>
      <span className={`${styles.cardIcon} ${finding.kind === "broken" || finding.kind === "conflict" ? styles.bad : styles.you}`} aria-hidden>
        <Icon name={finding.kind === "broken" ? "alert" : "rules"} size={16} />
      </span>
      <div className={styles.cardText}>
        <h2 className={styles.cardTitle}>{head.title}</h2>
        <p className={styles.cardBody}>{head.body}</p>
        {finding.kind === "broken" && first ? (
          <ul className={styles.cardList}>
            <li>
              <code className={styles.mono}>{finding.target ?? first.text}</code>
              <span className={styles.cardMeta}>
                {first.file} · {t("line", { n: first.line })}
              </span>
            </li>
          </ul>
        ) : (
          <ul className={styles.pairs}>
            {pairs(finding).map(([x, y]) => (
              <li key={`${x.line}-${y.line}`} className={styles.pair}>
                <span className={styles.pairFile}>{fileName(x.file)}</span>
                <span className={styles.pairText}>{x.text}</span>
                <span className={styles.pairFile}>{fileName(y.file)}</span>
                <span className={styles.pairText}>{y.text}</span>
              </li>
            ))}
            {n > pairs(finding).length && <li className={styles.cardMeta}>{t("andMore", { n: n - pairs(finding).length })}</li>}
          </ul>
        )}
        {!inRepo(finding) && <p className={styles.cardMeta}>{t("settleHint")}</p>}
      </div>
      <div className={styles.cardActions}>
        <Button kind="ghost" disabled={busy} onClick={() => actions.dismiss.mutate(finding.id)}>
          {t("dismiss")}
        </Button>
        {first && (
          <Button kind="ghost" onClick={() => onOpen(first.file)}>
            {t("openFile")}
          </Button>
        )}
        {finding.kind === "broken" && finding.suggest ? (
          <Button disabled={busy} onClick={() => actions.repoint.mutate(finding.id)}>
            {t("pointTo", { path: finding.suggest })}
          </Button>
        ) : (
          inRepo(finding) && (
            <Button disabled={busy} onClick={settle}>
              {t("settle")}
            </Button>
          )
        )}
      </div>
    </section>
  );
}

function Starter({ view, page, primary, actions }: { view: RulesView; page: boolean; primary: boolean; actions: Actions }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const size = page ? "page" : "inline";
  if (view.draft_ready) {
    return (
      <StateCard
        icon="docs"
        tone="you"
        size={size}
        title={t("draftReady")}
        actions={
          <Button kind={primary ? "primary" : "secondary"} onClick={() => go({ name: "docs", path: "AGENTS.md" })}>
            {t("reviewDraft")}
          </Button>
        }
      >
        {t("draftReadyHelp")}
      </StateCard>
    );
  }
  if (view.drafting) {
    return (
      <StateCard icon="rules" size={size} title={t("drafting")} role="status">
        {t("draftingHelp")}
      </StateCard>
    );
  }
  return (
    <StateCard
      icon="rules"
      size={size}
      title={page ? t("emptyTitle") : t("starterTitle")}
      actions={
        <Button kind={primary ? "primary" : "secondary"} size={page ? "large" : "default"} disabled={actions.draft.isPending} onClick={() => actions.draft.mutate()}>
          {t("draft")}
        </Button>
      }
    >
      {page ? t("emptyHelp") : t("starterHelp")}
    </StateCard>
  );
}

/** A sentence with `{name}` slots filled by elements, so translations can order them freely. */
function Mixed({ template, slots }: { template: string; slots: Record<string, ReactNode> }) {
  return (
    <>
      {template.split(/(\{\w+\})/).map((part, i) => {
        const key = /^\{(\w+)\}$/.exec(part)?.[1];
        return <Fragment key={i}>{key && slots[key] ? slots[key] : part}</Fragment>;
      })}
    </>
  );
}

function Outside({ view, actions }: { view: RulesView; actions: Actions }) {
  const t = useT(text);
  const busy = actions.consent.isPending;
  const nothing = view.allowed.length === 0 && view.refused.length === 0 && view.secrets.length === 0;
  return (
    <section className={styles.panel} aria-label={t("outside")}>
      <header className={styles.panelHead}>
        <h2 className={styles.groupTitle}>{t("outside")}</h2>
        <span className={styles.panelHint}>{t("outsideHelp")}</span>
      </header>
      {nothing && <p className={styles.panelEmpty}>{t("noOutside")}</p>}
      <ul className={styles.settings}>
        {view.allowed.map((f) => (
          <li key={f} className={styles.setting}>
            <span className={styles.settingLabel}>{t("reading")}</span>
            <code className={styles.settingPath}>{f}</code>
            <Button kind="ghost" disabled={busy} onClick={() => actions.consent.mutate({ folder: f, allow: null })}>
              {t("stopReading")}
            </Button>
          </li>
        ))}
        {view.refused.map((f) => (
          <li key={f} className={styles.setting}>
            <span className={styles.settingLabel}>{t("refused")}</span>
            <code className={styles.settingPath}>{f}</code>
            <Button kind="ghost" disabled={busy} onClick={() => actions.consent.mutate({ folder: f, allow: null })}>
              {t("askAgain")}
            </Button>
          </li>
        ))}
        {view.secrets.map((s) => (
          <li key={`${s.file}${s.text}`} className={styles.setting}>
            <span className={styles.settingLabel}>
              <Icon name="lock" size={12} />
              {t("neverRead")}
            </span>
            <code className={styles.settingPath}>{s.text}</code>
            <span className={styles.settingMeta}>{t("namedIn", { file: fileName(s.file) })}</span>
          </li>
        ))}
      </ul>
      {view.secrets.length > 0 && <p className={styles.panelFoot}>{t("neverReadHelp")}</p>}
    </section>
  );
}

function ContextSetting({ repo, actions }: { repo: string; actions: Actions }) {
  const t = useT(text);
  const hook = useContextHook(repo);
  const consent = useHookConsent();
  const on = hook.data?.on ?? false;
  const error = actions.onStart.error ?? consent.error;
  const flip = () =>
    on ? actions.onStart.mutate({ on: false }) : void consent.ask({ plan: () => planContextHook(repo), why: t("contextWhy"), run: (given) => actions.onStart.mutateAsync({ on: true, consent: given }) });
  return (
    <section className={styles.panel} aria-label={t("contextTitle")}>
      <header className={styles.panelHead}>
        <h2 className={styles.groupTitle}>{t("contextTitle")}</h2>
      </header>
      <div className={styles.switchRow}>
        <div className={styles.switchText}>
          <span className={styles.switchTitle} id="context-on-start">
            {t("contextSwitch")}
          </span>
          <span className={styles.switchHelp}>{t("contextHelp")}</span>
        </div>
        <button role="switch" aria-checked={on} aria-labelledby="context-on-start" className={on ? styles.switchOn : styles.switch} disabled={!hook.data || actions.onStart.isPending || consent.busy || (!on && !hook.data.ready)} onClick={flip} />
      </div>
      {error && <Notice onDismiss={() => (actions.onStart.reset(), consent.reset())}>{error.message}</Notice>}
      {consent.dialog}
      {hook.data && !hook.data.ready && <p className={styles.panelFoot}>{t("hookNoCli")}</p>}
      {on && hook.data && (
        <ul className={styles.hooks}>
          {hook.data.agents.map((a) => (
            <li key={a.agent} className={styles.hookLine}>
              <span className={a.installed ? styles.dotOk : styles.dot} aria-hidden />
              {a.error ?? (a.installed ? t("hookIn", { agent: a.name, file: a.config }) : a.found ? t("hookMissing", { agent: a.name, file: a.config }) : t("hookAbsent", { agent: a.name }))}
            </li>
          ))}
        </ul>
      )}
      <p className={styles.panelFoot}>
        <Mixed template={t("contextHow")} slots={{ command: <code className={styles.mono}>threadline context &lt;area&gt;</code>, tool: <code className={styles.mono}>get_context</code> }} />
      </p>
    </section>
  );
}

function Overview({ repo, view, actions, enforce, enforceActions, onEdit, onEnforce, onOpen }: { repo: RepoInfo; view: RulesView; actions: Actions; enforce?: EnforceView; enforceActions: EnforceActions; onEdit: OpenEditor; onEnforce: EnforceRule; onOpen: Open }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const corrections = useMemo(() => ordered(enforce?.corrections ?? []), [enforce?.corrections]);
  const correctionError = enforceActions.accept.error ?? enforceActions.dismiss.error ?? enforceActions.name.error;
  const [settled, setSettled] = useState<FeatureView | null>(null);
  const grouped = useMemo(() => groups(view.files), [view.files]);
  const starter = needsStarter(view);
  const empty = view.files.length === 0 && view.asks.length === 0;
  const error = actions.consent.error ?? actions.dismiss.error ?? actions.repoint.error ?? actions.settle.error ?? actions.draft.error;
  const clear = () => [actions.consent, actions.dismiss, actions.repoint, actions.settle, actions.draft].forEach((m) => m.reset());
  const banners = (
    <>
      {error && <Notice onDismiss={clear}>{error.message}</Notice>}
      {correctionError && <Notice onDismiss={() => [enforceActions.accept, enforceActions.dismiss, enforceActions.name].forEach((m) => m.reset())}>{correctionError.message}</Notice>}
      {settled && (
        <Notice tone="info" onDismiss={() => setSettled(null)} action={<Button kind="ghost" onClick={() => go({ name: "feature", id: settled.id })}>{t("openFeature", { id: settled.id })}</Button>}>
          {t("started", { id: settled.id, title: settled.title })}
        </Notice>
      )}
    </>
  );
  if (empty) {
    return (
      <div className={styles.emptyPage}>
        <Starter view={view} page primary actions={actions} />
        {banners}
        {enforce && corrections.length > 0 && (
          <div className={`${styles.cards} ${styles.emptyExtras}`}>
            {corrections.map((g) => (
              <CorrectionCard key={g.id} group={g} view={enforce} actions={enforceActions} onEnforce={onEnforce} />
            ))}
          </div>
        )}
        <div className={styles.emptyExtras}>
          <ContextSetting repo={repo.path} actions={actions} />
        </div>
      </div>
    );
  }
  return (
    <div className={styles.page}>
      {banners}
      {(view.asks.length > 0 || view.findings.length > 0 || corrections.length > 0) && (
        <div className={styles.cards}>
          {view.asks.map((a, i) => (
            <AskCard key={a.folder} ask={a} primary={i === 0} actions={actions} />
          ))}
          {view.findings.map((f) => (
            <FindingCard key={f.id} finding={f} actions={actions} onOpen={onOpen} onSettled={setSettled} />
          ))}
          {enforce && corrections.map((g) => <CorrectionCard key={g.id} group={g} view={enforce} actions={enforceActions} onEnforce={onEnforce} />)}
        </div>
      )}
      {starter && <Starter view={view} page={false} primary={view.asks.length === 0} actions={actions} />}
      <div className={styles.table}>
        <div className={styles.columns} aria-hidden>
          <span>{t("colFile")}</span>
          <span>{t("colRules")}</span>
          <span>{t("colApplies")}</span>
          <span className={styles.colChanged}>{t("colChanged")}</span>
        </div>
        {grouped.map((g) => (
          <GroupSection key={g.key} group={g} enforce={enforce} onOpen={onOpen} />
        ))}
      </div>
      {enforce && <EnforcedPanel view={enforce} actions={enforceActions} onEdit={onEdit} />}
      <Outside view={view} actions={actions} />
      <ContextSetting repo={repo.path} actions={actions} />
    </div>
  );
}

function PointerLine({ pointer, known, onOpen }: { pointer: RulePointer; known: boolean; onOpen: Open }) {
  const t = useT(text);
  const state = pointer.state === "ok" ? null : pointer.state === "missing" ? t("stateMissing") : pointer.state === "ask" ? t("stateAsk") : pointer.state === "refused" ? t("stateRefused") : t("stateSecret");
  const label = (
    <>
      <code className={styles.ref}>{pointer.target}</code>
      {pointer.folder && pointer.state === "ok" && <span className={styles.railMeta}>{t("folder")}</span>}
      {state && (
        <span className={styles.railMeta}>
          <span className={pointer.state === "missing" ? styles.dotBad : pointer.state === "ask" ? styles.dotYou : styles.dot} aria-hidden />
          {state}
        </span>
      )}
    </>
  );
  return known ? (
    <button className={styles.railLink} title={pointer.target} onClick={() => onOpen(pointer.target)}>
      {label}
    </button>
  ) : (
    <span className={styles.railItem} title={pointer.target}>
      {label}
    </span>
  );
}

function KeyRule({ rule, file, enforce, onEnforce }: { rule: string; file: string; enforce?: EnforceView; onEnforce: (rule: string) => void }) {
  const te = useT(enforceText);
  const on = checkFor(enforce, file, rule);
  return (
    <li className={styles.keyRule}>
      <span className={styles.keyRuleText}>{rule}</span>
      {on ? (
        <span className={styles.enforcedMark}>
          <span className={styles.dotOk} aria-hidden />
          {te("enforcedTag")}
        </span>
      ) : (
        enforce && (
          <button className={styles.enforceLink} aria-label={`${te("enforce")}: ${rule}`} onClick={() => onEnforce(rule)}>
            {te("enforce")}
          </button>
        )
      )}
    </li>
  );
}

function Detail({ repo, view, file, actions, enforce, onEnforce, onOpen }: { repo: RepoInfo; view: RulesView; file: RuleFile; actions: Actions; enforce?: EnforceView; onEnforce: (rule: string) => void; onOpen: Open }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const body = useRuleText(repo.path, file.path);
  const articleRef = useRef<HTMLElement>(null);
  const known = useMemo(() => new Set(view.files.map((f) => f.path)), [view.files]);
  const ctx: DocContext = useMemo(
    () => ({
      repo: repo.path,
      path: file.path,
      openDoc: (path) => (known.has(path) ? onOpen(path) : go({ name: "docs", path })),
      scrollTo: (id) => articleRef.current?.querySelector(`[id="${CSS.escape(id)}"]`)?.scrollIntoView({ block: "start" }),
    }),
    [repo.path, file.path, known, onOpen, go],
  );
  const kind = file.kind === "instructions" ? t("kindInstructions") : file.kind === "skill" ? t("kindSkill") : file.kind === "agent" ? t("kindAgent") : file.kind === "command" ? t("kindCommand") : t("kindLinked");
  const summarising = view.summarising.includes(file.path) || actions.summarise.isPending;
  const loaded = loadedInRuns(file, useMachine().data?.prefs.user_tools);
  return (
    <div className={styles.detail}>
      <div className={styles.docGrid}>
        <article ref={articleRef} className={styles.article} aria-label={file.title}>
          <div className={styles.docMeta}>
            <code className={styles.docPath}>{file.path}</code>
            <span className={styles.tag}>{t(file.layer)}</span>
            {file.place !== "repo" && <span className={styles.tag}>{file.place === "home" ? t("placeHome") : t("placeOutside")}</span>}
          </div>
          {actions.summarise.error && <Notice onDismiss={() => actions.summarise.reset()}>{actions.summarise.error.message}</Notice>}
          {body.isError && <Notice>{body.error.message}</Notice>}
          {body.isSuccess ? (
            <DocMarkdown source={withTitle(docBody(body.data), file.title)} ctx={ctx} />
          ) : (
            body.isLoading && (
              <div aria-busy="true">
                {[0, 1, 2, 3].map((i) => (
                  <span key={i} className={styles.skeletonLine} />
                ))}
              </div>
            )
          )}
        </article>
        <aside className={styles.rail} aria-label={t("about")}>
          <div className={styles.prop}>
            <span className={styles.propLabel}>{t("layer")}</span>
            <span className={styles.propValue}>{t(file.layer)}</span>
          </div>
          <div className={styles.prop}>
            <span className={styles.propLabel}>{t("kind")}</span>
            <span className={styles.propValue}>{kind}</span>
          </div>
          <div className={styles.prop}>
            <span className={styles.propLabel}>{t("readBy")}</span>
            <span className={styles.propValue}>{file.agent}</span>
          </div>
          <div className={styles.prop}>
            <span className={styles.propLabel}>{t("changed")}</span>
            <span className={styles.propValue}>{file.changed_ms ? ago(file.changed_ms) : t("unknown")}</span>
          </div>
          <div className={styles.propBlock}>
            <span className={styles.propLabel}>{t("applies")}</span>
            <Applies file={file} max={12} />
          </div>
          {!loaded && (
            <div className={styles.propBlock}>
              <span className={styles.propLabel}>{t("inRuns")}</span>
              <span className={styles.propText}>{file.kind === "instructions" || file.kind === "linked" ? t("notInRunsHelp") : t("notInRunsTools")}</span>
              <button className={styles.railAction} onClick={() => go({ name: "agent-tools" })}>
                {t("agentTools")}
              </button>
            </div>
          )}
          {file.summary && (
            <div className={styles.propBlock}>
              <span className={styles.propLabel}>{t("summary")}</span>
              <span className={styles.propText}>{file.summary}</span>
            </div>
          )}
          {file.rules.length > 0 && (
            <div className={styles.propBlock}>
              <span className={styles.propLabel}>{t("keyRules")}</span>
              <ul className={styles.keyRules}>
                {file.rules.map((r) => (
                  <KeyRule key={r} rule={r} file={file.path} enforce={file.place === "repo" || file.place === "home" ? enforce : undefined} onEnforce={onEnforce} />
                ))}
              </ul>
            </div>
          )}
          {file.links.length > 0 && (
            <div className={styles.propBlock}>
              <span className={styles.propLabel}>{t("pointsTo")}</span>
              <ul className={styles.railList}>
                {file.links.map((l) => (
                  <li key={l.target}>
                    <PointerLine pointer={l} known={known.has(l.target)} onOpen={onOpen} />
                  </li>
                ))}
              </ul>
            </div>
          )}
          {file.linked_from.length > 0 && (
            <div className={styles.propBlock}>
              <span className={styles.propLabel}>{t("pointedBy")}</span>
              <ul className={styles.railList}>
                {file.linked_from.map((p) => (
                  <li key={p}>
                    <button className={styles.railLink} title={p} onClick={() => onOpen(p)}>
                      <code className={styles.ref}>{p}</code>
                    </button>
                  </li>
                ))}
              </ul>
            </div>
          )}
          <div className={styles.railActions}>
            <Button kind="ghost" disabled={summarising} onClick={() => actions.summarise.mutate(file.path)}>
              {summarising ? t("summarising") : t("summarise")}
            </Button>
            {file.in_docs && (
              <Button kind="ghost" onClick={() => go({ name: "docs", path: file.path })}>
                {t("openInDocs")}
              </Button>
            )}
          </div>
        </aside>
      </div>
    </div>
  );
}

export function RulesScreen({ repo, file }: { repo: RepoInfo; file?: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const rules = useRules(repo.path);
  const actions = useRuleActions(repo.path);
  const enforce = useEnforce(repo.path);
  const enforceActions = useEnforceActions(repo.path);
  const [editing, setEditing] = useState<RuleCheck | null>(null);
  const open: Open = (path) => go({ name: "rules", file: path });
  const enforceRule: EnforceRule = (rule, path) => {
    void suggestCheck(repo.path, rule)
      .catch(() => null)
      .then((guess) => setEditing(draftFor(rule, path, guess)));
  };
  const view = rules.data;
  const current = file ? (view?.files.find((f) => f.path === file) ?? null) : null;
  const header = <ScreenHeader crumbs={file ? [{ label: t("rules"), to: { name: "rules" } }, { label: current?.title ?? fileName(file) }] : [{ label: t("rules") }]} right={view && !file && view.files.length > 0 ? <span className={styles.total}>{view.files.length === 1 ? t("countOne") : t("count", { n: view.files.length })}</span> : undefined} />;
  if (rules.isError && !view) {
    return (
      <>
        {header}
        <div className={styles.emptyPage}>
          <StateCard icon="alert" tone="bad" title={t("loadFailed")} role="alert" actions={<Button onClick={() => void rules.refetch()}>{t("retry")}</Button>}>
            {rules.error.message}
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
          {[0, 1, 2, 3, 4, 5].map((i) => (
            <span key={i} className={styles.skeletonRow} />
          ))}
        </div>
      </>
    );
  }
  return (
    <>
      {header}
      <div className={styles.body}>
        {file && current ? (
          <Detail repo={repo} view={view} file={current} actions={actions} enforce={enforce.data} onEnforce={(rule) => enforceRule(rule, current.path)} onOpen={open} />
        ) : file ? (
          <div className={styles.emptyPage}>
            <StateCard icon="docs" title={t("notRead")} actions={<Button onClick={() => go({ name: "rules" })}>{t("back")}</Button>}>
              {t("gone")}
            </StateCard>
          </div>
        ) : (
          <Overview repo={repo} view={view} actions={actions} enforce={enforce.data} enforceActions={enforceActions} onEdit={setEditing} onEnforce={enforceRule} onOpen={open} />
        )}
      </div>
      {editing && <CheckEditor key={editing.id || editing.rule} initial={editing} repo={repo.path} view={enforce.data} actions={enforceActions} onClose={() => setEditing(null)} />}
    </>
  );
}
