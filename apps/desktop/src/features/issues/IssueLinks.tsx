import { useQueryClient } from "@tanstack/react-query";
import { openUrl } from "@tauri-apps/plugin-opener";
import { call, type LinearIssue, type LinearIssuePage, type LinearRelationKind, type LinearView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useIssueCreate } from "./api";
import type { PickKind } from "./IssuePicker";
import styles from "./Issues.module.css";
import { Avatar, progressOf, StateIcon } from "../../entities/linear";
import { stateOf } from "./model";
import { Picker } from "./Picker";
import { text } from "./text";

const KINDS: LinearRelationKind[] = ["blocks", "blocked_by", "related", "duplicate", "duplicated_by"];

function IssueLine({ view, issue, onPick }: { view: LinearView; issue: LinearIssue; onPick?: (kind: PickKind, issue: LinearIssue) => void }) {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const state = stateOf(view, issue);
  const all = view.teams.find((x) => x.id === issue.team)?.states ?? [];
  const icon = <StateIcon kind={state?.kind ?? "backlog"} color={state?.color} progress={state ? progressOf(state, all) : 0} />;
  return (
    <div className={styles.line} data-issue={issue.key}>
      {onPick ? (
        <button type="button" className={styles.cellButton} aria-label={`${t("status")}: ${state?.name ?? ""}`} title={`${t("status")}: ${state?.name ?? ""}`} onClick={() => onPick("status", issue)}>
          {icon}
        </button>
      ) : (
        <span className={styles.cellButton}>{icon}</span>
      )}
      <span className={styles.key}>{issue.key}</span>
      <button type="button" className={styles.title} title={issue.title} onClick={() => go({ name: "issues", id: issue.key })}>
        {issue.title}
      </button>
      <Avatar person={view.people.find((p) => p.id === issue.assignee)} />
    </div>
  );
}

/** Sub-issues, relations and links of an issue: what it is made of and what it hangs on. */
export function IssueLinks({ repo, view, issue, page, onPick }: { repo: string; view: LinearView; issue: LinearIssue; page: LinearIssuePage; onPick: (kind: PickKind, issue: LinearIssue) => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const create = useIssueCreate(repo);
  const [adding, setAdding] = useState<"sub" | "link" | null>(null);
  const [title, setTitle] = useState("");
  const [link, setLink] = useState({ url: "", title: "" });
  const [relate, setRelate] = useState<"kind" | LinearRelationKind | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const children = view.issues.filter((i) => i.parent === issue.id).sort((a, b) => a.number - b.number);
  const closed = children.filter((i) => ["completed", "canceled"].includes(stateOf(view, i)?.kind ?? "")).length;
  const set = (p: LinearIssuePage) => client.setQueryData(keys.linearIssue(issue.id), p);
  const failed = (e: Error) => setError(t("changeFailed", { message: e.message }));
  const run = (work: Promise<LinearIssuePage>, before?: LinearIssuePage) => {
    setError(null);
    setBusy(true);
    return work
      .then(set, (e: Error) => {
        if (before) set(before);
        failed(e);
      })
      .finally(() => setBusy(false));
  };

  const addSub = () => {
    if (!title.trim() || busy) return;
    setBusy(true);
    setError(null);
    create({ team: issue.team, title: title.trim(), fields: { parent: issue.id } })
      .then(() => {
        setTitle("");
        setAdding(null);
      }, failed)
      .finally(() => setBusy(false));
  };
  const addLink = () => {
    if (!/^https?:\/\/\S+$/.test(link.url.trim()) || busy) return;
    void run(call("linear.link_add", { issue: issue.id, url: link.url.trim(), title: link.title.trim() || undefined })).then(() => {
      setLink({ url: "", title: "" });
      setAdding(null);
    });
  };

  return (
    <>
      <section className={styles.section} aria-label={t("subIssues")}>
        <div className={styles.sectionHead}>
          <h2 className={styles.sectionTitle}>{t("subIssues")}</h2>
          {children.length > 0 && <span className={styles.groupCount}>{t("doneOf", { done: closed, all: children.length })}</span>}
          <span className={styles.grow} />
          <button type="button" className={styles.iconButton} aria-label={t("addSubIssue")} title={t("addSubIssue")} onClick={() => setAdding(adding === "sub" ? null : "sub")}>
            <Icon name="plus" size={14} />
          </button>
        </div>
        {children.map((c) => (
          <IssueLine key={c.id} view={view} issue={c} onPick={onPick} />
        ))}
        {adding === "sub" && (
          <form
            className={styles.inlineForm}
            onSubmit={(e) => {
              e.preventDefault();
              addSub();
            }}
          >
            <input className={styles.input} autoFocus value={title} placeholder={t("subIssueTitle")} aria-label={t("subIssueTitle")} onChange={(e) => setTitle(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setAdding(null)} />
            <Button type="submit" disabled={busy || !title.trim()}>
              {t("add")}
            </Button>
          </form>
        )}
      </section>

      <section className={styles.section} aria-label={t("relations")}>
        <div className={styles.sectionHead}>
          <h2 className={styles.sectionTitle}>{t("relations")}</h2>
          <span className={styles.grow} />
          <button type="button" className={styles.iconButton} aria-label={t("addRelation")} title={t("addRelation")} onClick={() => setRelate("kind")}>
            <Icon name="plus" size={14} />
          </button>
        </div>
        {page.relations.map((r) => {
          const other = view.issues.find((i) => i.id === r.issue);
          return (
            <div key={r.id} className={styles.relation} data-relation={r.kind}>
              <span className={styles.relationKind}>{t(r.kind)}</span>
              {other ? (
                <IssueLine view={view} issue={other} />
              ) : (
                <div className={styles.line}>
                  <span className={styles.key}>{r.key}</span>
                  <span className={styles.title}>{r.title}</span>
                </div>
              )}
              <button type="button" className={styles.iconButton} aria-label={`${t("remove")}: ${t(r.kind)} ${r.key}`} title={t("remove")} onClick={() => void run(call("linear.unrelate", { issue: issue.id, relation: r.id }), page)}>
                <Icon name="x" size={14} />
              </button>
            </div>
          );
        })}
      </section>

      <section className={styles.section} aria-label={t("links")}>
        <div className={styles.sectionHead}>
          <h2 className={styles.sectionTitle}>{t("links")}</h2>
          <span className={styles.grow} />
          <button type="button" className={styles.iconButton} aria-label={t("addLink")} title={t("addLink")} onClick={() => setAdding(adding === "link" ? null : "link")}>
            <Icon name="plus" size={14} />
          </button>
        </div>
        {page.attachments.map((a) => (
          <div key={a.id} className={styles.line}>
            <span className={styles.cellButton}>
              <Icon name="globe" size={14} />
            </span>
            <button type="button" className={styles.title} title={a.url} onClick={() => void openUrl(a.url)}>
              {a.title || a.url}
            </button>
            <span className={styles.lineMeta}>{a.subtitle ?? a.source}</span>
            <button type="button" className={styles.iconButton} aria-label={`${t("remove")}: ${a.title || a.url}`} title={t("remove")} onClick={() => void run(call("linear.link_remove", { issue: issue.id, attachment: a.id }), page)}>
              <Icon name="x" size={14} />
            </button>
          </div>
        ))}
        {adding === "link" && (
          <form
            className={styles.inlineForm}
            onSubmit={(e) => {
              e.preventDefault();
              addLink();
            }}
          >
            <input className={styles.input} autoFocus type="url" value={link.url} placeholder={t("linkUrl")} aria-label={t("addLink")} onChange={(e) => setLink({ ...link, url: e.target.value })} onKeyDown={(e) => e.key === "Escape" && setAdding(null)} />
            <input className={styles.input} value={link.title} placeholder={t("linkTitle")} aria-label={t("linkTitle")} onChange={(e) => setLink({ ...link, title: e.target.value })} />
            <Button type="submit" disabled={busy || !/^https?:\/\/\S+$/.test(link.url.trim())}>
              {t("add")}
            </Button>
          </form>
        )}
      </section>
      {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}

      {relate === "kind" && <Picker title={t("addRelation")} placeholder={t("type")} empty={t("nothing")} options={KINDS.map((k) => ({ id: k, label: t(k) }))} selected={[]} onPick={(k) => setRelate(k as LinearRelationKind)} onClose={() => setRelate((r) => (r === "kind" ? null : r))} />}
      {relate && relate !== "kind" && (
        <Picker
          title={`${t(relate)} · ${t("pickIssue")}`}
          placeholder={t("type")}
          empty={t("nothing")}
          options={view.issues.filter((i) => i.id !== issue.id).map((i) => ({ id: i.id, label: `${i.key} ${i.title}` }))}
          selected={[]}
          onPick={(other) => void run(call("linear.relate", { issue: issue.id, other, kind: relate }))}
          onClose={() => setRelate(null)}
        />
      )}
    </>
  );
}
