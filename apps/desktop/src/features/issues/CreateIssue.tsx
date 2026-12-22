import { useQuery } from "@tanstack/react-query";
import { call, type LinearIssue, type LinearPatch, type LinearTemplate, type LinearView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useT } from "../../shared/i18n";
import { showKeys } from "../../shared/keymap";
import { Notice } from "../../shared/Notice";
import { useIssueCreate } from "./api";
import { IssuePicker, type PickKind } from "./IssuePicker";
import styles from "./Issues.module.css";
import { Avatar, LabelChip, PriorityIcon, progressOf, StateIcon } from "../../entities/linear";
import { applyPatch, labelOf, picked } from "./model";
import { Picker } from "./Picker";
import { text } from "./text";

export type Start = { team?: string; state?: string; project?: string | null; cycle?: string | null; assignee?: string | null };

function blank(view: LinearView, start: Start): LinearIssue {
  const team = picked(view).find((t) => t.id === start.team) ?? picked(view)[0];
  const first = team?.states.find((s) => s.id === start.state) ?? team?.states.find((s) => s.kind === "unstarted") ?? team?.states.find((s) => s.kind === "backlog") ?? team?.states[0];
  return { id: "", key: "", number: 0, title: "", url: "", priority: 0, estimate: null, sort_order: 0, branch: "", due: null, labels: [], created_ms: 0, updated_ms: 0, done_ms: null, archived: false, state: first?.id ?? "", team: team?.id ?? "", assignee: start.assignee ?? null, creator: null, cycle: start.cycle ?? null, project: start.project ?? null, parent: null };
}

/** A new issue, the way Linear asks for one: a title, a description, and the properties as chips. */
export function CreateIssue({ repo, view, start, onClose, onCreated }: { repo: string; view: LinearView; start: Start; onClose: () => void; onCreated: (issue: LinearIssue) => void }) {
  const t = useT(text);
  const create = useIssueCreate(repo);
  const ref = useRef<HTMLDialogElement>(null);
  const [draft, setDraft] = useState(() => blank(view, start));
  const [description, setDescription] = useState("");
  const [picker, setPicker] = useState<PickKind | "template" | null>(null);
  const [template, setTemplate] = useState<LinearTemplate | null>(null);
  const templates = useQuery({ queryKey: ["linear-templates"], queryFn: () => call("linear.templates"), staleTime: 5 * 60_000 });
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const titleId = useId();
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);
  const teams = picked(view);
  const team = teams.find((x) => x.id === draft.team);
  const state = team?.states.find((s) => s.id === draft.state);
  const assignee = view.people.find((p) => p.id === draft.assignee);
  const project = view.projects.find((p) => p.id === draft.project);
  const submit = () => {
    if (!draft.title.trim() || busy || !team) return;
    setBusy(true);
    setError(null);
    const fields: LinearPatch = { state: draft.state || undefined, priority: draft.priority || undefined, labels: draft.labels.length ? draft.labels : undefined, assignee: draft.assignee ?? undefined, project: draft.project ?? undefined, cycle: draft.cycle ?? undefined, estimate: draft.estimate ?? undefined, description: description.trim() ? description : undefined };
    create({ team: team.id, title: draft.title.trim(), template: template?.id, fields }).then(
      (issue) => {
        onCreated(issue);
        ref.current?.close();
      },
      (e: Error) => {
        setError(t("createFailed", { message: e.message }));
        setBusy(false);
      },
    );
  };
  const usable = (templates.data ?? []).filter((x) => !x.team || x.team === draft.team);
  const applyTemplate = (id: string) => {
    const tpl = usable.find((x) => x.id === id) ?? null;
    setTemplate(tpl);
    if (!tpl) return;
    setDraft((d) => ({ ...d, title: d.title.trim() ? d.title : tpl.title, priority: tpl.priority ?? d.priority, labels: tpl.labels.length ? tpl.labels : d.labels, state: tpl.state && team?.states.some((s) => s.id === tpl.state) ? tpl.state : d.state }));
    setDescription((d) => (d.trim() ? d : tpl.description));
  };
  const setTeam = (id: string) => setDraft({ ...blank(view, { ...start, team: id, state: undefined }), title: draft.title, priority: draft.priority, assignee: draft.assignee });
  return (
    <dialog
      ref={ref}
      className={styles.create}
      aria-labelledby={titleId}
      onClose={onClose}
      onKeyDown={(e) => {
        if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing) {
          e.preventDefault();
          submit();
        }
      }}
    >
      <div className={styles.createHead}>
        {teams.length > 1 ? (
          <select className={styles.teamSelect} aria-label={t("team")} value={draft.team} onChange={(e) => setTeam(e.target.value)}>
            {teams.map((x) => (
              <option key={x.id} value={x.id}>
                {x.key}
              </option>
            ))}
          </select>
        ) : (
          <span className={styles.teamTag}>{team?.key}</span>
        )}
        <h2 id={titleId} className={styles.createTitle}>
          {t("createTitle")}
        </h2>
        <span className={styles.grow} />
        {usable.length > 0 && (
          <button type="button" className={styles.chip} onClick={() => setPicker("template")}>
            {template?.name ?? t("template")}
            <Icon name="down" size={12} />
          </button>
        )}
      </div>
      <input className={styles.titleInput} autoFocus value={draft.title} placeholder={t("titlePlaceholder")} aria-label={t("titlePlaceholder")} onChange={(e) => setDraft({ ...draft, title: e.target.value })} />
      <textarea className={styles.descInput} value={description} rows={5} placeholder={t("descriptionPlaceholder")} aria-label={t("description")} onChange={(e) => setDescription(e.target.value)} />
      <div className={styles.chips}>
        <button type="button" className={styles.chip} onClick={() => setPicker("status")}>
          {state && <StateIcon kind={state.kind} color={state.color} progress={progressOf(state, team?.states ?? [])} />}
          {state?.name ?? t("status")}
        </button>
        <button type="button" className={styles.chip} onClick={() => setPicker("priority")}>
          <PriorityIcon priority={draft.priority} />
          {draft.priority ? t(`p${draft.priority as 1 | 2 | 3 | 4}`) : t("priority")}
        </button>
        <button type="button" className={styles.chip} onClick={() => setPicker("assignee")}>
          <Avatar person={assignee} />
          {assignee?.name ?? t("assignee")}
        </button>
        <button type="button" className={styles.chip} onClick={() => setPicker("labels")}>
          {draft.labels.length ? draft.labels.map((l) => labelOf(view, l)).map((l) => l && <LabelChip key={l.id} label={l} bare />) : t("labels")}
        </button>
        {view.projects.length > 0 && (
          <button type="button" className={styles.chip} onClick={() => setPicker("project")}>
            {project?.name ?? t("projectField")}
          </button>
        )}
      </div>
      {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
      <div className={styles.createFoot}>
        <Button kind="ghost" onClick={() => ref.current?.close()}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={busy || !draft.title.trim()} onClick={submit}>
          {busy ? t("creating") : t("create")}
          <span className={styles.keyHintOn}>{showKeys("Mod+Enter")}</span>
        </Button>
      </div>
      {picker === "template" && (
        <Picker title={t("pickTemplate")} placeholder={t("type")} empty={t("nothing")} options={[{ id: "", label: t("noTemplate") }, ...usable.map((x) => ({ id: x.id, label: x.name }))]} selected={[template?.id ?? ""]} onPick={applyTemplate} onClose={() => setPicker(null)} />
      )}
      {picker && picker !== "template" && <IssuePicker view={view} issue={draft} kind={picker} onEdit={(patch) => setDraft((d) => applyPatch(d, patch))} onClose={() => setPicker(null)} />}
    </dialog>
  );
}
