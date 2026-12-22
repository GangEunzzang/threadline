import { useMutation, useQuery } from "@tanstack/react-query";
import { call, type HubChangeInput, type HubPlan, type ToolsHub } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useId, useRef, useState, type ReactNode } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { text } from "./copy";
import { columns, diffLines, looksSecret, splitCommand, validServerName } from "./model";
import styles from "./AgentTools.module.css";

export function Dialog({ title, children, actions, onClose, wide }: { title: string; children: ReactNode; actions: ReactNode; onClose: () => void; wide?: boolean }) {
  const ref = useRef<HTMLDialogElement>(null);
  const id = useId();
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  return (
    <dialog ref={ref} className={wide ? `${styles.dialog} ${styles.dialogWide}` : styles.dialog} onClose={onClose} aria-labelledby={id}>
      <h2 id={id} className={styles.dialogTitle}>
        {title}
      </h2>
      <div className={styles.dialogBody}>{children}</div>
      <div className={styles.dialogActions}>{actions}</div>
    </dialog>
  );
}

export function PlanView({ plan, hub }: { plan: HubPlan; hub: ToolsHub }) {
  const t = useT(text);
  const name = (id: string) => hub.agents.find((a) => a.id === id)?.name ?? id;
  return (
    <div className={styles.plan}>
      {plan.files.length === 0 && <p className={styles.help}>{t("nothing")}</p>}
      {plan.secrets.length > 0 && (
        <p className={styles.keychainLine}>
          <Icon name="lock" size={12} />
          {t("willKeychain", { list: plan.secrets.join(", ") })}
        </p>
      )}
      {plan.files.map((f) => (
        <section key={f.path} className={styles.fileDiff} aria-label={f.path}>
          <header className={styles.fileHead}>
            <span className={styles.fileAgent}>{name(f.agent)}</span>
            <span className={styles.filePath} title={f.path}>
              {f.path}
            </span>
            <span className={styles.fileCount}>
              <span className={styles.plus}>{t("added", { n: f.added })}</span> <span className={styles.minus}>{t("removed", { n: f.removed })}</span>
            </span>
          </header>
          <pre className={styles.diff}>
            {diffLines(f.diff).map((l, i) => (
              <span key={i} className={styles[l.kind]}>
                {l.kind === "add" ? "+ " : l.kind === "del" ? "− " : l.kind === "hunk" ? "" : "  "}
                {l.text}
                {"\n"}
              </span>
            ))}
          </pre>
        </section>
      ))}
      {plan.skipped.length > 0 && (
        <p className={styles.help}>
          {t("skipped")}: {plan.skipped.join(" ")}
        </p>
      )}
    </div>
  );
}

/** One cell of the matrix: copy a server to an agent, or take it out, after seeing the change. */
export function ChangeDialog({ hub, repo, change, title, body, onDone }: { hub: ToolsHub; repo: string; change: HubChangeInput; title: string; body?: string; onDone: (next?: ToolsHub) => void }) {
  const t = useT(text);
  const plan = useQuery({ queryKey: ["tools-hub-plan", change], queryFn: () => call("tools_hub.plan", { change }), gcTime: 0 });
  const apply = useMutation({ mutationFn: () => call("tools_hub.apply", { change, repo }), onSuccess: (v) => onDone(v) });
  const error = plan.error ?? apply.error;
  return (
    <Dialog
      wide
      title={title}
      onClose={() => onDone()}
      actions={
        <>
          <Button kind="ghost" onClick={() => onDone()} autoFocus>
            {t("cancel")}
          </Button>
          <Button kind={change.remove ? "danger" : "primary"} disabled={!plan.data || plan.data.files.length === 0 || apply.isPending} onClick={() => apply.mutate()}>
            {t("apply")}
          </Button>
        </>
      }
    >
      {body && <p className={styles.help}>{body}</p>}
      {error && <Notice>{error.message}</Notice>}
      {plan.data && <PlanView plan={plan.data} hub={hub} />}
      {plan.isLoading && <div className={styles.skeleton} role="status" />}
    </Dialog>
  );
}

type Var = { key: string; value: string; secret: boolean; touched: boolean };

/** Add a server once and pick the agents that get it. */
export function AddServerDialog({ hub, repo, onDone }: { hub: ToolsHub; repo: string; onDone: (next?: ToolsHub) => void }) {
  const t = useT(text);
  const agents = columns(hub.agents).filter((a) => !a.error);
  const [name, setName] = useState("");
  const [http, setHttp] = useState(false);
  const [line, setLine] = useState("");
  const [vars, setVars] = useState<Var[]>([]);
  const [chosen, setChosen] = useState<Set<string>>(() => new Set(agents.filter((a) => a.id === "claude_code" || a.id === "codex").map((a) => a.id)));
  const [plan, setPlan] = useState<HubPlan | null>(null);
  const change = (): HubChangeInput => {
    const cmd = splitCommand(line);
    return {
      name: name.trim(),
      agents: agents.filter((a) => chosen.has(a.id) && (!http || a.http)).map((a) => a.id),
      remove: false,
      command: http ? undefined : cmd.command,
      args: http ? [] : cmd.args,
      url: http ? line.trim() : undefined,
      env: http ? [] : vars.filter((v) => v.key.trim()).map(({ key, value, secret }) => ({ key: key.trim(), value, secret })),
    };
  };
  const preview = useMutation({ mutationFn: () => call("tools_hub.plan", { change: change() }), onSuccess: setPlan });
  const apply = useMutation({ mutationFn: () => call("tools_hub.apply", { change: change(), repo }), onSuccess: (v) => onDone(v) });
  const ready = validServerName(name) && line.trim() !== "" && change().agents.length > 0;
  const setVar = (i: number, next: Partial<Var>) => setVars((vs) => vs.map((v, j) => (j === i ? { ...v, ...next, secret: next.key !== undefined && !v.touched ? looksSecret(next.key) : (next.secret ?? v.secret) } : v)));
  const error = preview.error ?? apply.error;

  if (plan) {
    return (
      <Dialog
        wide
        title={plan.files.length === 1 ? t("diffTitleOne") : t("diffTitle", { n: plan.files.length })}
        onClose={() => onDone()}
        actions={
          <>
            <Button kind="ghost" onClick={() => (setPlan(null), apply.reset())}>
              {t("back")}
            </Button>
            <Button kind="primary" disabled={plan.files.length === 0 || apply.isPending} onClick={() => apply.mutate()}>
              {t("apply")}
            </Button>
          </>
        }
      >
        {error && <Notice>{error.message}</Notice>}
        <PlanView plan={plan} hub={hub} />
      </Dialog>
    );
  }
  return (
    <Dialog
      wide
      title={t("addTitle")}
      onClose={() => onDone()}
      actions={
        <>
          <Button kind="ghost" onClick={() => onDone()}>
            {t("cancel")}
          </Button>
          <Button kind="primary" disabled={!ready || preview.isPending} onClick={() => preview.mutate()}>
            {t("preview")}
          </Button>
        </>
      }
    >
      {error && <Notice onDismiss={() => preview.reset()}>{error.message}</Notice>}
      <div className={styles.form}>
        <label className={styles.field}>
          {t("name")}
          <input className={styles.input} value={name} placeholder={t("namePh")} onChange={(e) => setName(e.target.value)} autoFocus spellCheck={false} />
        </label>
        <div className={styles.field}>
          <span>{t("kind")}</span>
          <span className={styles.segment} role="radiogroup" aria-label={t("kind")}>
            <button role="radio" aria-checked={!http} className={!http ? styles.segOn : styles.seg} onClick={() => setHttp(false)}>
              {t("command")}
            </button>
            <button role="radio" aria-checked={http} className={http ? styles.segOn : styles.seg} onClick={() => setHttp(true)}>
              {t("url")}
            </button>
          </span>
        </div>
        <label className={styles.field}>
          {http ? t("url") : t("command")}
          <input className={`${styles.input} ${styles.mono}`} value={line} placeholder={http ? t("urlPh") : t("commandPh")} onChange={(e) => setLine(e.target.value)} spellCheck={false} />
        </label>
        {!http && (
          <div className={styles.field}>
            <span>{t("env")}</span>
            {vars.map((v, i) => (
              <div key={i} className={styles.varRow}>
                <input className={`${styles.input} ${styles.mono}`} aria-label={t("key")} placeholder={t("key")} value={v.key} onChange={(e) => setVar(i, { key: e.target.value })} spellCheck={false} />
                <input className={`${styles.input} ${styles.mono}`} aria-label={t("value")} placeholder={t("value")} type={v.secret ? "password" : "text"} value={v.value} onChange={(e) => setVar(i, { value: e.target.value })} spellCheck={false} />
                <label className={styles.check}>
                  <input type="checkbox" checked={v.secret} aria-label={t("secretLabel", { key: v.key || t("value") })} onChange={(e) => setVars((vs) => vs.map((x, j) => (j === i ? { ...x, secret: e.target.checked, touched: true } : x)))} />
                  <Icon name="lock" size={12} />
                  {t("secret")}
                </label>
                <button className={styles.iconButton} aria-label={t("removeVar", { key: v.key || t("value") })} onClick={() => setVars((vs) => vs.filter((_, j) => j !== i))}>
                  <Icon name="x" size={12} />
                </button>
              </div>
            ))}
            <span>
              <button className={styles.textLink} onClick={() => setVars((vs) => [...vs, { key: "", value: "", secret: false, touched: false }])}>
                {t("addVar")}
              </button>
            </span>
          </div>
        )}
        <div className={styles.field}>
          <span>{t("agents")}</span>
          <div className={styles.checks}>
            {agents.map((a) => (
              <label key={a.id} className={styles.check}>
                <input
                  type="checkbox"
                  disabled={http && !a.http}
                  checked={chosen.has(a.id) && (!http || a.http)}
                  onChange={() =>
                    setChosen((s) => {
                      const next = new Set(s);
                      if (next.has(a.id)) next.delete(a.id);
                      else next.add(a.id);
                      return next;
                    })
                  }
                />
                {a.name}
                {http && !a.http && <span className={styles.muted}>{t("noHttp")}</span>}
              </label>
            ))}
          </div>
        </div>
      </div>
    </Dialog>
  );
}
