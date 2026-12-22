import { openUrl } from "@tauri-apps/plugin-opener";
import type { LinearIssue, LinearView, RepoInfo } from "@threadline/api-client";
import { Button, Icon, StateCard } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { useT } from "../../shared/i18n";
import { Markdown } from "../../shared/Markdown";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago } from "../../shared/time";
import { useIssueEdit, useIssuePage } from "./api";
import { IssuePicker, type PickKind } from "./IssuePicker";
import styles from "./Issues.module.css";
import { EditFailure } from "./EditFailure";
import { Avatar, Dot, LabelChip, PriorityIcon, progressOf, StateIcon } from "./marks";
import { labelOf, stateOf } from "./model";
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

export function IssuePage({ repo, view, id }: { repo: RepoInfo; view: LinearView; id: string }) {
  const t = useT(text);
  const issue = view.issues.find((i) => i.key.toLowerCase() === id.toLowerCase() || i.id === id);
  const page = useIssuePage(issue?.id ?? id);
  const edit = useIssueEdit(repo.path);
  const [picker, setPicker] = useState<PickKind | null>(null);
  const [copied, setCopied] = useState(false);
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
  const description = page.data?.description ?? "";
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
          </>
        }
      />
      <div className={styles.page}>
        <main className={styles.pageMain}>
          <h1 className={styles.pageTitle}>{issue.title}</h1>
          <section className={styles.description} aria-label={t("description")}>
            {page.isPending ? <span className={styles.bone} /> : description.trim() ? <Markdown text={description} /> : <p className={styles.propNone}>{t("noDescription")}</p>}
          </section>
        </main>
        <Properties view={view} issue={issue} onPick={setPicker} />
      </div>
      {picker && <IssuePicker view={view} issue={issue} kind={picker} onEdit={(patch) => void edit(issue, patch)} onClose={() => setPicker(null)} />}
      <EditFailure />
    </>
  );
}
