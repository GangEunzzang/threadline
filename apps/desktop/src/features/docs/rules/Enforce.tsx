import type { CheckKind, CheckRow, CorrectionCluster, EnforceView, FeatureId, RuleCheck, RuleLayer } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useId, useState, type ReactNode } from "react";
import { ConfirmDialog } from "../../../shared/ConfirmDialog";
import { useT } from "../../../shared/i18n";
import { Notice } from "../../../shared/Notice";
import { useRoute } from "../../../shared/route";
import { ago } from "../../../shared/time";
import { useCheckId, useEnforceActions } from "./api";
import styles from "./Enforce.module.css";
import { blank, detail, idOf, KINDS, levels, linkOf, list, sum, type KindName } from "./enforceModel";
import { enforceText } from "./enforceText";

export type EnforceActions = ReturnType<typeof useEnforceActions>;
export type OpenEditor = (check: RuleCheck) => void;
export type EnforceRule = (rule: string, file: string) => void;

const LEVEL = [styles.l0, styles.l1, styles.l2, styles.l3, styles.l4];

export function Trend({ weeks }: { weeks: number[] }) {
  const t = useT(enforceText);
  const n = sum(weeks);
  return (
    <span className={styles.trend} role="img" aria-label={t("trend", { n })} title={t("trend", { n })}>
      {levels(weeks).map((l, i) => (
        <span key={i} className={`${styles.bar} ${LEVEL[l]}`} />
      ))}
    </span>
  );
}

function From({ from, link }: { from: string; link: string | null }) {
  const t = useT(enforceText);
  const go = useRoute((s) => s.go);
  const to = linkOf(link);
  const label = t("from", { from });
  if (!to) return <span className={styles.quoteFrom}>{label}</span>;
  return (
    <button className={styles.quoteLink} title={label} onClick={() => go(to.name === "feature" ? { name: "feature", id: to.id as FeatureId } : { name: "thread", id: to.id })}>
      {label}
    </button>
  );
}

export function CorrectionCard({ group, view, actions, onEnforce }: { group: CorrectionCluster; view: EnforceView; actions: EnforceActions; onEnforce: EnforceRule }) {
  const t = useT(enforceText);
  const [layer, setLayer] = useState<RuleLayer>("team");
  const naming = view.naming.includes(group.id) || (actions.name.isPending && actions.name.variables === group.id);
  const busy = actions.accept.isPending || actions.dismiss.isPending;
  const proposal = group.proposal;
  const target = layer === "personal" ? personalFile(proposal?.file) : proposal?.file;
  const enforced = group.rule && view.checks.some((r) => r.check.file === group.rule?.file && r.check.rule === group.rule?.text);
  return (
    <section className={styles.card} aria-label={t("correctedTitle", { label: group.label })}>
      <span className={styles.cardIcon} aria-hidden>
        <Icon name="comment" size={16} />
      </span>
      <div className={styles.cardText}>
        <h2 className={styles.cardTitle}>{t("correctedTitle", { label: group.label })}</h2>
        <p className={styles.cardBody}>
          {group.sessions === 1 ? t("correctedBodyOne", { n: group.count }) : t("correctedBody", { n: group.count, sessions: group.sessions })}
          <Trend weeks={group.weeks} />
          {group.named && <span className={styles.meta}>{t("named")}</span>}
        </p>
        <ul className={styles.quotes}>
          {group.quotes.map((q) => (
            <li key={`${q.at_ms}${q.text}`} className={styles.quote}>
              <span className={styles.quoteText}>“{q.text}”</span>
              <From from={q.from} link={q.link} />
              <span className={styles.quoteAgo}>{ago(q.at_ms)}</span>
            </li>
          ))}
        </ul>
        {group.rule ? (
          <p className={styles.cardNote}>
            <Icon name="rules" size={12} />
            <span>{t("alreadySays", { file: group.rule.file, rule: group.rule.text })}</span>
          </p>
        ) : (
          proposal && (
            <div className={styles.proposal}>
              <div className={styles.proposalHead}>
                <code className={styles.proposalFile}>{target}</code>
                <span className={styles.segment} role="tablist" aria-label={t("fieldRule")}>
                  {(["team", "personal"] as const).map((l) => (
                    <button key={l} role="tab" aria-selected={layer === l} className={layer === l ? styles.segOn : styles.seg} onClick={() => setLayer(l)}>
                      {l === "team" ? t("layerTeam") : t("layerPersonal")}
                    </button>
                  ))}
                </span>
              </div>
              <pre className={styles.diff} aria-label={`${target}`}>
                {(layer === "team" ? proposal.diff : [{ added: true, text: `- ${proposal.line}` }]).map((d, i) => (
                  <span key={i} className={d.added ? styles.added : styles.context}>
                    <span className={styles.sign} aria-hidden>
                      {d.added ? "+" : " "}
                    </span>
                    {d.text}
                  </span>
                ))}
              </pre>
            </div>
          )
        )}
      </div>
      <div className={styles.cardActions}>
        <Button kind="ghost" disabled={busy} onClick={() => actions.dismiss.mutate(group.id)}>
          {t("dismiss")}
        </Button>
        {!group.rule && (
          <Button kind="ghost" disabled={naming} onClick={() => actions.name.mutate(group.id)}>
            {naming ? t("naming") : t("nameIt")}
          </Button>
        )}
        {group.rule ? (
          !enforced && <Button onClick={() => group.rule && onEnforce(group.rule.text, group.rule.file)}>{t("enforce")}</Button>
        ) : (
          proposal && (
            <Button disabled={busy} onClick={() => actions.accept.mutate({ id: group.id, layer })}>
              {proposal.create && layer === "team" ? t("createFile", { file: target ?? "" }) : t("addTo", { file: fileOnly(target) })}
            </Button>
          )
        )}
      </div>
    </section>
  );
}

function fileOnly(path: string | undefined): string {
  return (path ?? "").split("/").pop() ?? "";
}

function personalFile(team: string | undefined): string {
  if (!team) return "CLAUDE.local.md";
  return team.startsWith(".claude/") ? ".claude/CLAUDE.local.md" : "CLAUDE.local.md";
}

function Hooks({ view, actions }: { view: EnforceView; actions: EnforceActions }) {
  const t = useT(enforceText);
  const h = view.hooks;
  const busy = actions.hooks.isPending;
  const lost = h.files.filter((f) => !f.ours).map((f) => f.name);
  const tracked = h.files.some((f) => f.tracked);
  return (
    <div className={styles.hooks}>
      <span className={h.state === "on" ? styles.dotOk : h.state === "partial" ? styles.dotYou : styles.dot} aria-hidden />
      <div className={styles.hooksText}>
        <span className={styles.hooksTitle}>{h.state === "on" ? t("hooksOn", { dir: h.dir }) : h.state === "partial" ? t("hooksPartial", { names: lost.join(", "), dir: h.dir }) : t("hooksOff")}</span>
        {h.state === "off" && <span className={styles.hooksHelp}>{t("hooksOffHelp", { dir: h.dir })}</span>}
        {tracked && <span className={styles.hooksHelp}>{t("hooksTracked")}</span>}
        {!view.ready && h.state !== "on" && <span className={styles.hooksHelp}>{t("noCli")}</span>}
      </div>
      {h.state === "on" ? (
        <Button kind="ghost" disabled={busy} onClick={() => actions.hooks.mutate(false)}>
          {t("uninstall")}
        </Button>
      ) : (
        <Button disabled={busy || !view.ready} onClick={() => actions.hooks.mutate(true)}>
          {h.state === "partial" ? t("reinstall") : t("install")}
        </Button>
      )}
    </div>
  );
}

function CheckLine({ row, hooksOn, densityMin, actions, onEdit }: { row: CheckRow; hooksOn: boolean; densityMin: number; actions: EnforceActions; onEdit: OpenEditor }) {
  const t = useT(enforceText);
  const last = row.last.find((e) => !e.overridden) ?? row.last[0];
  return (
    <li className={styles.checkRow}>
      <span className={styles.cellRule}>
        <span className={styles.ruleText} title={row.check.rule}>
          {row.check.rule}
        </span>
        <code className={styles.ruleFile} title={`${row.check.file} · ${row.check.id}`}>
          {row.check.file} · {row.check.id}
        </code>
      </span>
      <span className={styles.cellCheck}>
        <span className={styles.kind}>{t(row.check.check.kind)}</span>
        <code className={styles.kindDetail} title={detail(row.check.check, densityMin > 1 ? t("densityShort", { n: densityMin }) : undefined)}>
          {detail(row.check.check, densityMin > 1 ? t("densityShort", { n: densityMin }) : undefined)}
        </code>
      </span>
      <span className={styles.cellStatus}>
        <span className={hooksOn ? styles.dotOk : styles.dot} aria-hidden />
        {hooksOn ? t("statusOn") : t("statusShip")}
      </span>
      <span className={styles.cellLast} title={last ? `${last.stage}: ${last.reason}` : undefined}>
        {row.blocked > 0 && last ? t("blocked", { n: row.blocked, ago: ago(last.at_ms) }) : t("neverBlocked")}
        {row.overridden > 0 && <span className={styles.meta}>{t("letThrough", { n: row.overridden })}</span>}
      </span>
      <span className={styles.cellTrend}>{row.corrections.length > 0 ? <Trend weeks={row.corrections} /> : <span className={styles.meta}>–</span>}</span>
      <span className={styles.cellActions}>
        <Button kind="ghost" onClick={() => onEdit(row.check)}>
          {t("edit")}
        </Button>
        <Button kind="ghost" disabled={actions.remove.isPending} aria-label={`${t("remove")} ${row.check.rule}`} onClick={() => actions.remove.mutate(row.check.id)}>
          <Icon name="trash" size={14} />
        </Button>
      </span>
    </li>
  );
}

export function EnforcedPanel({ view, actions, onEdit }: { view: EnforceView; actions: EnforceActions; onEdit: OpenEditor }) {
  const t = useT(enforceText);
  const error = actions.hooks.error ?? actions.remove.error;
  const hooksOn = view.hooks.state === "on";
  return (
    <section className={styles.panel} aria-label={t("enforced")}>
      <header className={styles.panelHead}>
        <h2 className={styles.panelTitle}>{t("enforced")}</h2>
        {view.checks.length > 0 && <span className={styles.count}>{view.checks.length}</span>}
        <span className={styles.panelHint}>{t("enforcedHint")}</span>
      </header>
      {error && <Notice onDismiss={() => [actions.hooks, actions.remove].forEach((m) => m.reset())}>{error.message}</Notice>}
      {view.error && <Notice>{view.error}</Notice>}
      {view.checks.length === 0 ? (
        <p className={styles.empty}>
          {t("enforcedEmpty")} {t("enforcedEmptyHow")}
        </p>
      ) : (
        <>
          <div className={styles.columns} aria-hidden>
            <span>{t("colRule")}</span>
            <span>{t("colCheck")}</span>
            <span>{t("colStatus")}</span>
            <span>{t("colLast")}</span>
            <span>{t("colTrend")}</span>
            <span />
          </div>
          <ul className={styles.checkRows}>
            {view.checks.map((r) => (
              <CheckLine key={r.check.id} row={r} hooksOn={hooksOn} densityMin={view.density_min} actions={actions} onEdit={onEdit} />
            ))}
          </ul>
        </>
      )}
      {(view.checks.length > 0 || view.hooks.state !== "off") && <Hooks view={view} actions={actions} />}
      {view.checks.length > 0 && (
        <p className={styles.foot}>
          {view.private ? (
            t("private")
          ) : (
            <>
              {t("ci")} <code className={styles.code}>threadline check-rules --from origin/main</code>
            </>
          )}
        </p>
      )}
    </section>
  );
}

function Field({ label, hint, children }: { label: string; hint?: string; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className={styles.field}>
      <label className={styles.fieldLabel} htmlFor={id}>
        {label}
      </label>
      {children(id)}
      {hint && <span className={styles.fieldHint}>{hint}</span>}
    </div>
  );
}

export function CheckEditor({ initial, repo, view, actions, onClose }: { initial: RuleCheck; repo: string; view?: EnforceView; actions: EnforceActions; onClose: () => void }) {
  const t = useT(enforceText);
  const fresh = !initial.id;
  const [rule, setRule] = useState(initial.rule);
  const [typed, setId] = useState<string | null>(null);
  const suggested = useCheckId(repo, initial.rule, fresh);
  const id = fresh ? (typed ?? suggested.data ?? "") : initial.id;
  const wanted = idOf(id);
  const taken = fresh && wanted !== "" && !!view?.checks.some((r) => r.check.id === wanted);
  const [check, setCheck] = useState<CheckKind>(initial.check);
  const [paths, setPaths] = useState(() => listOf(initial.check));
  const [other, setOther] = useState(() => otherOf(initial.check));
  const save = () => {
    const built = build(check, paths, other);
    actions.save.mutate({ ...initial, id: fresh ? wanted : initial.id, rule, check: built }, { onSuccess: onClose });
  };
  const set = (k: KindName) => {
    const c = blank(k);
    setCheck(c);
    setPaths(listOf(c));
    setOther(otherOf(c));
  };
  return (
    <ConfirmDialog title={initial.id ? t("editorEdit") : t("editorTitle")} action={t("save")} busy={actions.save.isPending || taken} wide onConfirm={save} onClose={() => (actions.save.reset(), onClose())}>
      <div className={styles.form}>
        {actions.save.error && <Notice>{actions.save.error.message}</Notice>}
        {taken && <Notice>{t("idTaken", { id: wanted })}</Notice>}
        <Field label={t("fieldRule")}>{(id) => <input id={id} className={styles.input} value={rule} onChange={(e) => setRule(e.target.value)} />}</Field>
        <Field label={t("fieldKind")}>
          {(id) => (
            <select id={id} className={styles.select} value={check.kind} onChange={(e) => set(e.target.value as KindName)}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(k)}
                </option>
              ))}
            </select>
          )}
        </Field>
        {(check.kind === "diff_pattern" || check.kind === "message_pattern") && (
          <Field label={t("fieldPattern")}>{(id) => <input id={id} className={styles.mono} value={check.pattern} spellCheck={false} onChange={(e) => setCheck({ ...check, pattern: e.target.value })} />}</Field>
        )}
        {check.kind === "protect_branch" && <Field label={t("fieldBranches")}>{(id) => <input id={id} className={styles.mono} value={other} spellCheck={false} onChange={(e) => setOther(e.target.value)} />}</Field>}
        {check.kind === "touch_together" && (
          <>
            <Field label={t("fieldWhen")} hint={t("fieldPathsHint")}>
              {(id) => <input id={id} className={styles.mono} value={paths} spellCheck={false} onChange={(e) => setPaths(e.target.value)} />}
            </Field>
            <Field label={t("fieldRequire")}>{(id) => <input id={id} className={styles.mono} value={other} spellCheck={false} onChange={(e) => setOther(e.target.value)} />}</Field>
            <label className={styles.checkbox}>
              <input type="checkbox" checked={check.new_only} onChange={(e) => setCheck({ ...check, new_only: e.target.checked })} />
              {t("fieldNewOnly")}
            </label>
          </>
        )}
        {check.kind === "comment_density" && (
          <Field label={t("fieldMax")} hint={view && view.density_min > 1 ? t("densityMin", { n: view.density_min }) : undefined}>
            {(id) => <input id={id} type="number" min={1} max={100} className={styles.number} value={check.max_percent} onChange={(e) => setCheck({ ...check, max_percent: Number(e.target.value) })} />}
          </Field>
        )}
        {(check.kind === "diff_pattern" || check.kind === "comment_density") && (
          <Field label={t("fieldPaths")} hint={t("fieldPathsHint")}>
            {(id) => <input id={id} className={styles.mono} value={paths} spellCheck={false} onChange={(e) => setPaths(e.target.value)} />}
          </Field>
        )}
        {check.kind === "command" && <Field label={t("fieldRun")}>{(id) => <input id={id} className={styles.mono} value={check.run} spellCheck={false} onChange={(e) => setCheck({ ...check, run: e.target.value })} />}</Field>}
        <Field label={t("fieldId")} hint={fresh ? t("fieldIdHint", { id: wanted || "…" }) : t("fieldIdEdit")}>
          {(fieldId) => <input id={fieldId} className={styles.mono} value={id} readOnly={!fresh} spellCheck={false} onChange={(e) => setId(e.target.value)} />}
        </Field>
        <p className={styles.formFoot}>{t("editorFoot", { file: initial.file })}</p>
      </div>
    </ConfirmDialog>
  );
}

function listOf(c: CheckKind): string {
  if (c.kind === "diff_pattern" || c.kind === "comment_density") return c.paths.join(", ");
  if (c.kind === "touch_together") return c.when.join(", ");
  return "";
}

function otherOf(c: CheckKind): string {
  if (c.kind === "protect_branch") return c.branches.join(", ");
  if (c.kind === "touch_together") return c.require.join(", ");
  return "";
}

function build(c: CheckKind, paths: string, other: string): CheckKind {
  switch (c.kind) {
    case "diff_pattern":
    case "comment_density":
      return { ...c, paths: list(paths) };
    case "protect_branch":
      return { ...c, branches: list(other) };
    case "touch_together":
      return { ...c, when: list(paths), require: list(other) };
    default:
      return c;
  }
}
