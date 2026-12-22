import { openUrl } from "@tauri-apps/plugin-opener";
import type { LinearIssue, LinearView, RepoInfo } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { useT } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { useIssueEdit, useIssuePage } from "./api";
import { IssueDescription } from "./IssueDescription";
import { IssueLinks } from "./IssueLinks";
import { IssuePicker, type PickKind } from "./IssuePicker";
import { IssueWork, PostUpdate, StartWork, useIssueWork } from "./IssueWork";
import { IssueThread } from "./IssueThread";
import styles from "./Issues.module.css";
import { EditFailure } from "./EditFailure";
import { Avatar, Dot, LabelChip, PriorityIcon, progressOf, StateIcon } from "../../entities/linear";
import { labelOf, stateOf } from "./model";
import { hasWork } from "./work";
import { text } from "./text";

function Prop({ label, onClick, children }: { label: string; onClick: () => void; children: ReactNode }) {
  return (
    <div className={styles.prop}>
      <span className={styles.propLabel}>{label}</span>
      <button type="button" className={styles.propValue} aria-label={label} onClick={onClick}>
        {children}
      </button>
    </div>
  );
}

/** The properties of an issue as rows that open the same menus the list's keys do. */
export function Properties({ view, issue, onPick }: { view: LinearView; issue: LinearIssue; onPick: (kind: PickKind) => void }) {
  const t = useT(text);
  const team = view.teams.find((x) => x.id === issue.team);
  const state = stateOf(view, issue);
  const assignee = view.people.find((p) => p.id === issue.assignee);
  const project = view.projects.find((p) => p.id === issue.project);
  const cycle = team?.cycles.find((c) => c.id === issue.cycle);
  const labels = issue.labels.map((l) => labelOf(view, l)).filter((l) => !!l);
  return (
    <aside className={styles.rail} aria-label={t("properties")}>
      <Prop label={t("status")} onClick={() => onPick("status")}>
        <StateIcon kind={state?.kind ?? "backlog"} color={state?.color} progress={state ? progressOf(state, team?.states ?? []) : 0} />
        {state?.name ?? ""}
      </Prop>
      <Prop label={t("priority")} onClick={() => onPick("priority")}>
        <PriorityIcon priority={issue.priority} />
        {t(`p${issue.priority as 0 | 1 | 2 | 3 | 4}`)}
      </Prop>
      <Prop label={t("assignee")} onClick={() => onPick("assignee")}>
        <Avatar person={assignee} />
        {assignee?.name ?? t("unassigned")}
      </Prop>
      <Prop label={t("labels")} onClick={() => onPick("labels")}>
        {labels.length ? labels.map((l) => <LabelChip key={l.id} label={l} />) : <span className={styles.propNone}>{t("noLabels")}</span>}
      </Prop>
      {team?.cycles_enabled && (
        <Prop label={t("cycleField")} onClick={() => onPick("cycle")}>
          {cycle ? (cycle.name ?? t("cycleN", { n: cycle.number })) : <span className={styles.propNone}>{t("noCycle")}</span>}
        </Prop>
      )}
      <Prop label={t("projectField")} onClick={() => onPick("project")}>
        {project ? (
          <>
            <Dot color={project.color} />
            {project.name}
          </>
        ) : (
          <span className={styles.propNone}>{t("noProject")}</span>
        )}
      </Prop>
      {team?.estimates && (
        <Prop label={t("estimate")} onClick={() => onPick("estimate")}>
          {issue.estimate != null ? t("points", { n: issue.estimate }) : <span className={styles.propNone}>{t("noEstimate")}</span>}
        </Prop>
      )}
    </aside>
  );
}

/** The title as a field that looks like a heading: Enter or leaving it saves, Esc puts the old one back. */
function Title({ issue, onSave }: { issue: LinearIssue; onSave: (title: string) => void }) {
  const t = useT(text);
  const [value, setValue] = useState(issue.title);
  const [seen, setSeen] = useState(issue.title);
  const focused = useRef(false);
  if (seen !== issue.title) {
    setSeen(issue.title);
    setValue(issue.title);
  }
  const commit = () => {
    const next = value.trim();
    if (!next) setValue(issue.title);
    else if (next !== issue.title) onSave(next);
  };
  return (
    <div className={styles.titleGrow} data-value={`${value} `}>
      <textarea
        className={styles.pageTitle}
        rows={1}
        value={value}
        aria-label={t("titleLabel")}
        onFocus={() => (focused.current = true)}
        onChange={(e) => setValue(e.target.value.replace(/\n/g, " "))}
        onBlur={() => {
          focused.current = false;
          commit();
        }}
        onKeyDown={(e) => {
          if (e.nativeEvent.isComposing) return;
          if (e.key === "Enter") {
            e.preventDefault();
            e.currentTarget.blur();
          } else if (e.key === "Escape") {
            e.stopPropagation();
            setValue(issue.title);
            const el = e.currentTarget;
            setTimeout(() => el.blur(), 0);
          }
        }}
      />
    </div>
  );
}

export function IssuePage({ repo, view, id }: { repo: RepoInfo; view: LinearView; id: string }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const issue = view.issues.find((i) => i.key.toLowerCase() === id.toLowerCase() || i.id === id);
  const page = useIssuePage(issue?.id ?? id);
  const edit = useIssueEdit(repo.path);
  const [picker, setPicker] = useState<{ kind: PickKind; issue: string } | null>(null);
  const [copied, setCopied] = useState(false);
  const [sheet, setSheet] = useState<"start" | "post" | null>(null);
  const { work, details, links } = useIssueWork(repo.path, issue);
  const refetch = page.refetch;
  const changed = issue?.updated_ms;
  useEffect(() => {
    if (changed) void refetch();
  }, [changed, refetch]);
  const crumbs = [{ label: t("back"), to: { name: "issues" as const } }, { label: issue?.key ?? id }];
  if (!issue) {
    return (
      <>
        <ScreenHeader crumbs={crumbs} />
        <div className={styles.body}>
          <div className={styles.cardPage}>
            <StateCard icon="issue" title={t("notFound")}>
              <p>{t("notFoundBody")}</p>
            </StateCard>
          </div>
        </div>
      </>
    );
  }
  const parent = view.issues.find((i) => i.id === issue.parent);
  const feature = work?.features[0];
  const picking = picker ? view.issues.find((i) => i.id === picker.issue) : undefined;
  return (
    <>
      <ScreenHeader
        crumbs={crumbs}
        right={
          <>
            <span className={styles.synced}>{t("updated", { when: ago(issue.updated_ms) })}</span>
            {issue.branch && (
              <Button
                kind="ghost"
                title={issue.branch}
                onClick={() => {
                  void navigator.clipboard?.writeText(issue.branch).then(() => {
                    setCopied(true);
                    setTimeout(() => setCopied(false), 1500);
                  });
                }}
              >
                <Icon name="branch" size={14} />
                {copied ? t("copied") : t("copyBranch")}
              </Button>
            )}
            <Button kind="ghost" onClick={() => void openUrl(issue.url)}>
              <Icon name="popOut" size={14} />
              {t("openInLinear")}
            </Button>
            {work && hasWork(work) && (
              <Button kind="ghost" onClick={() => setSheet("post")}>
                <Icon name="comment" size={14} />
                {t("postUpdate")}
              </Button>
            )}
            {feature ? (
              <Button kind="primary" onClick={() => go({ name: "feature", id: feature.id })}>
                {t("openFeature")}
              </Button>
            ) : (
              <Button kind="primary" disabled={!page.data} onClick={() => setSheet("start")}>
                <Icon name="play" size={14} />
                {t("startWork")}
              </Button>
            )}
          </>
        }
      />
      <div className={styles.page}>
        <main className={styles.pageMain}>
          {parent && (
            <p className={styles.parentLine}>
              {t("subIssueOf")}
              <button type="button" className={styles.parentLink} onClick={() => go({ name: "issues", id: parent.key })}>
                <span className={styles.key}>{parent.key}</span>
                {parent.title}
              </button>
            </p>
          )}
          <Title issue={issue} onSave={(title) => void edit(issue, { title })} />
          {page.data ? (
            <>
              <IssueDescription key={issue.id} repo={repo.path} issue={issue} source={page.data.description} onSaved={(description) => client.setQueryData<typeof page.data>(keys.linearIssue(issue.id), (p) => (p ? { ...p, description } : p))} />
              {work && <IssueWork repo={repo.path} work={work} details={details} links={links} />}
              <IssueLinks repo={repo.path} view={view} issue={issue} page={page.data} onPick={(kind, target) => setPicker({ kind, issue: target.id })} />
              <IssueThread repo={repo.path} view={view} issue={issue} page={page.data} />
            </>
          ) : page.error ? (
            <StateCard size="inline" icon="alert" tone="bad" title={page.error.message} actions={<Button onClick={() => void page.refetch()}>{t("retry")}</Button>} />
          ) : (
            <div className={styles.skeleton} aria-busy="true">
              <span className={styles.bone} />
              <span className={styles.bone} />
              <span className={styles.bone} />
            </div>
          )}
        </main>
        <Properties view={view} issue={issue} onPick={(kind) => setPicker({ kind, issue: issue.id })} />
      </div>
      {picker && picking && <IssuePicker view={view} issue={picking} kind={picker.kind} onEdit={(patch) => void edit(picking, patch)} onClose={() => setPicker(null)} />}
      {sheet === "start" && page.data && <StartWork repo={repo.path} view={view} issue={issue} description={page.data.description} onClose={() => setSheet(null)} />}
      {sheet === "post" && work && <PostUpdate repo={repo.path} issue={issue} work={work} details={details} links={links} onClose={() => setSheet(null)} />}
      <EditFailure />
    </>
  );
}
