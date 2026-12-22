import type { LinearIssue, LinearPatch, LinearView } from "@threadline/api-client";
import { useT } from "../../shared/i18n";
import { Avatar, Dot, PriorityIcon, progressOf, StateIcon } from "../../entities/linear";
import { labelsFor, PRIORITIES } from "./model";
import { Picker, type Option } from "./Picker";
import { text, type Key } from "./text";

export type PickKind = "status" | "priority" | "assignee" | "labels" | "project" | "cycle" | "estimate";

const NONE = "";
const ESTIMATES = [1, 2, 3, 5, 8, 13, 21];

/** One property of one issue as a command menu; picking sends the change. */
export function IssuePicker({ view, issue, kind, onEdit, onClose }: { view: LinearView; issue: LinearIssue; kind: PickKind; onEdit: (patch: LinearPatch) => void; onClose: () => void }) {
  const t = useT(text);
  const team = view.teams.find((x) => x.id === issue.team);
  let title: Key = "setStatus";
  let options: Option[] = [];
  let selected: string[] = [];
  let pick: (id: string) => void = () => undefined;
  if (kind === "status") {
    const states = team?.states ?? [];
    options = states.map((s) => ({ id: s.id, label: s.name, mark: <StateIcon kind={s.kind} color={s.color} progress={progressOf(s, states)} /> }));
    selected = [issue.state];
    pick = (id) => id !== issue.state && onEdit({ state: id });
  } else if (kind === "priority") {
    title = "setPriority";
    options = PRIORITIES.map((p) => ({ id: String(p), label: t(`p${p}`), mark: <PriorityIcon priority={p} /> }));
    selected = [String(issue.priority)];
    pick = (id) => Number(id) !== issue.priority && onEdit({ priority: Number(id) });
  } else if (kind === "assignee") {
    title = "setAssignee";
    const members = view.people.filter((p) => p.active && (!team?.members.length || team.members.includes(p.id)));
    options = [{ id: NONE, label: t("unassigned"), mark: <Avatar person={undefined} /> }, ...members.map((p) => ({ id: p.id, label: p.name, hint: p.id === view.workspace?.me ? t("current") : undefined, mark: <Avatar person={p} /> }))];
    selected = [issue.assignee ?? NONE];
    pick = (id) => (id === NONE ? issue.assignee && onEdit({ clear: ["assignee"] }) : id !== issue.assignee && onEdit({ assignee: id }));
  } else if (kind === "labels") {
    title = "setLabels";
    options = labelsFor(view, issue.team).map((l) => ({ id: l.id, label: l.name, mark: <Dot color={l.color} /> }));
    selected = issue.labels;
    pick = (id) => onEdit({ labels: issue.labels.includes(id) ? issue.labels.filter((l) => l !== id) : [...issue.labels, id] });
  } else if (kind === "project") {
    title = "setProject";
    options = [{ id: NONE, label: t("noProject") }, ...view.projects.filter((p) => !p.teams.length || p.teams.includes(issue.team)).map((p) => ({ id: p.id, label: p.name, mark: <Dot color={p.color} /> }))];
    selected = [issue.project ?? NONE];
    pick = (id) => (id === NONE ? issue.project && onEdit({ clear: ["project"] }) : id !== issue.project && onEdit({ project: id }));
  } else if (kind === "cycle") {
    title = "setCycle";
    options = [{ id: NONE, label: t("noCycle") }, ...(team?.cycles ?? []).map((c) => ({ id: c.id, label: c.name ?? t("cycleN", { n: c.number }), hint: c.id === team?.active_cycle ? t("current") : undefined }))];
    selected = [issue.cycle ?? NONE];
    pick = (id) => (id === NONE ? issue.cycle && onEdit({ clear: ["cycle"] }) : id !== issue.cycle && onEdit({ cycle: id }));
  } else {
    title = "setEstimate";
    options = [{ id: NONE, label: t("noEstimate") }, ...ESTIMATES.map((n) => ({ id: String(n), label: t("points", { n }) }))];
    selected = [issue.estimate == null ? NONE : String(issue.estimate)];
    pick = (id) => (id === NONE ? issue.estimate != null && onEdit({ clear: ["estimate"] }) : Number(id) !== issue.estimate && onEdit({ estimate: Number(id) }));
  }
  return <Picker title={`${t(title)} · ${issue.key || t("newIssue")}`} placeholder={t("type")} empty={t("nothing")} options={options} selected={selected} multi={kind === "labels"} onPick={pick} onClose={onClose} />;
}
