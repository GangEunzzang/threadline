import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureView, type LinkedStatus } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { openUrl } from "@tauri-apps/plugin-opener";
import { useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { projectOf, repoLabel, useProjects } from "../../shared/projects";
import { keys } from "../../shared/queryKeys";
import { diffLines } from "./diffLines";
import { stateOf } from "./linkedState";
import styles from "./LinkedRepos.module.css";

const text: Dict<
  | "title" | "help" | "helpShip" | "home" | "filesOne" | "files" | "working" | "done" | "noChanges" | "checksOk" | "checksBad" | "runChecks"
  | "running" | "remove" | "add" | "only" | "loading" | "pr" | "merged" | "folderGone" | "removeLabel" | "noCommand" | "output"
  | "planned" | "plannedMeta" | "place" | "prMerged" | "prClosed" | "prFailing" | "prRunning" | "prOpen"
> = {
  en: {
    title: "Repositories in this feature",
    help: "The agent works in every folder below, on the same branch. Each repository gets its own pull request.",
    helpShip: "Pull requests link to each other and merge in this order: backends first, then what calls them.",
    planned: "Not started",
    plannedMeta: "Its folder is made when the agent starts",
    place: "Merges {n}",
    home: "Home",
    filesOne: "{n} file",
    files: "{n} files",
    working: "Working",
    done: "Done",
    noChanges: "No changes",
    checksOk: "Checks passed",
    checksBad: "Checks failed",
    runChecks: "Run checks",
    running: "Running…",
    remove: "Take out",
    removeLabel: "Take {name} out of this feature (its folder and branch stay)",
    add: "Add a repo from {project}…",
    only: "Only {name} so far. Add another repo of {project} and the agent works in both.",
    loading: "Reading the other folders…",
    pr: "Pull request",
    merged: "Shipped",
    folderGone: "Folder missing",
    noCommand: "No check command in {name}'s setup",
    output: "Check output",
    prMerged: "Merged",
    prClosed: "PR closed",
    prFailing: "PR checks failing",
    prRunning: "PR checks running",
    prOpen: "PR open",
  },
  ko: {
    title: "이 기능의 저장소",
    help: "에이전트가 아래 폴더 모두에서 같은 브랜치로 작업해요. 저장소마다 PR이 따로 열려요.",
    helpShip: "PR끼리 서로 연결되고 이 순서로 병합해요. 백엔드가 먼저, 그걸 쓰는 화면이 다음이에요.",
    planned: "시작 전",
    plannedMeta: "에이전트가 시작하면 폴더를 만들어요",
    place: "병합 순서 {n}",
    home: "기준",
    filesOne: "파일 {n}개",
    files: "파일 {n}개",
    working: "작업 중",
    done: "완료",
    noChanges: "변경 없음",
    checksOk: "점검 통과",
    checksBad: "점검 실패",
    runChecks: "점검 실행",
    running: "실행 중…",
    remove: "빼기",
    removeLabel: "이 기능에서 {name} 빼기 (폴더와 브랜치는 남아요)",
    add: "{project}의 저장소 추가…",
    only: "지금은 {name}만 있어요. {project}의 다른 저장소를 넣으면 에이전트가 함께 작업해요.",
    loading: "다른 폴더 읽는 중…",
    pr: "PR",
    merged: "출시됨",
    folderGone: "폴더 없음",
    noCommand: "{name} 설정에 점검 명령 없음",
    output: "점검 출력",
    prMerged: "병합됨",
    prClosed: "PR 닫힘",
    prFailing: "PR 점검 실패",
    prRunning: "PR 점검 중",
    prOpen: "PR 열림",
  },
};

function LinkedDiff({ repo, id, other, path, version }: { repo: string; id: string; other: string; path: string; version: number }) {
  const diff = useQuery({ queryKey: keys.linkedDiff(repo, id, other, path, version), queryFn: () => call("linked.diff", { repo, id, other, path }) });
  if (diff.error) return <Notice>{diff.error.message}</Notice>;
  if (!diff.data) return <div className={styles.skeleton} aria-hidden />;
  return (
    <pre className={styles.diff} data-selectable>
      {diffLines(diff.data).map((l, i) => (
        <span key={i} className={styles[l.kind]}>
          {l.text}
          {"\n"}
        </span>
      ))}
    </pre>
  );
}

function Place({ n }: { n: number }) {
  const t = useT(text);
  return (
    <span className={styles.place} aria-label={t("place", { n })}>
      {n}
    </span>
  );
}

function PlannedRow({ repo, feature, name, other }: { repo: string; feature: FeatureView; name: string; other: string }) {
  const t = useT(text);
  const client = useQueryClient();
  const remove = useMutation({
    mutationFn: () => call("linked.remove", { repo, id: feature.id, other }),
    onSuccess: (view) => client.setQueryData(keys.feature(repo, feature.id), view),
  });
  return (
    <li className={styles.repo}>
      <div className={styles.repoHead}>
        <span className={styles.repoText}>
          <span className={styles.repoName}>{name}</span>
          <span className={styles.repoMeta}>{t("plannedMeta")}</span>
        </span>
        <Badge tone="neutral">{t("planned")}</Badge>
        <Button kind="ghost" aria-label={t("removeLabel", { name })} disabled={!!feature.last_run?.running || remove.isPending} onClick={() => remove.mutate()}>
          {t("remove")}
        </Button>
      </div>
      {remove.error && <Notice onDismiss={() => remove.reset()}>{remove.error.message}</Notice>}
    </li>
  );
}

function LinkedRow({ repo, feature, status, ship }: { repo: string; feature: FeatureView; status: LinkedStatus; ship: boolean }) {
  const t = useT(text);
  const client = useQueryClient();
  const [open, setOpen] = useState(false);
  const [showOutput, setShowOutput] = useState(false);
  const [diffs, setDiffs] = useState<Set<string>>(new Set());
  const running = !!feature.last_run?.running;
  const after = () => {
    void client.invalidateQueries({ queryKey: keys.linked(repo, feature.id) });
    void client.invalidateQueries({ queryKey: keys.feature(repo, feature.id) });
  };
  const checks = useMutation({ mutationFn: () => call("linked.checks", { repo, id: feature.id, other: status.link.repo }), onSuccess: after });
  const remove = useMutation({ mutationFn: () => call("linked.remove", { repo, id: feature.id, other: status.link.repo }), onSuccess: after });
  const state = stateOf(status, running);
  const added = status.files.reduce((n, f) => n + f.added, 0);
  const removed = status.files.reduce((n, f) => n + f.removed, 0);
  const url = status.link.shipped?.url;
  return (
    <li className={styles.repo}>
      <div className={styles.repoHead}>
        {ship && <Place n={status.place} />}
        <button className={styles.toggle} aria-expanded={open} onClick={() => setOpen((o) => !o)} title={status.link.folder}>
          <span className={styles.chev} aria-hidden>
            <Icon name="chev" size={12} />
          </span>
          <span className={styles.repoText}>
            <span className={styles.repoName}>{status.link.name}</span>
            <span className={styles.repoMeta}>
              {status.link.branch} · {t.plural(status.files.length, "filesOne", "files")}
              {status.files.length > 0 && (
                <>
                  {" "}
                  <span className={styles.add}>+{added}</span> <span className={styles.del}>−{removed}</span>
                </>
              )}
            </span>
          </span>
        </button>
        <Badge tone={state.tone}>{t(state.key)}</Badge>
      </div>
      {open && (
        <div className={styles.body}>
          {status.error && <Notice tone="info">{status.error}</Notice>}
          {status.files.length > 0 && (
            <ul className={styles.files}>
              {status.files.map((f) => (
                <li key={f.path}>
                  <button
                    className={styles.file}
                    aria-expanded={diffs.has(f.path)}
                    onClick={() =>
                      setDiffs((prev) => {
                        const next = new Set(prev);
                        if (next.has(f.path)) next.delete(f.path);
                        else next.add(f.path);
                        return next;
                      })
                    }
                  >
                    <span className={styles.path}>{f.path}</span>
                    <span>
                      <span className={styles.add}>+{f.added}</span> <span className={styles.del}>−{f.removed}</span>
                    </span>
                  </button>
                  {diffs.has(f.path) && <LinkedDiff repo={repo} id={feature.id} other={status.link.repo} path={f.path} version={feature.updated_ms} />}
                </li>
              ))}
            </ul>
          )}
          {status.link.checks && (
            <button className={styles.textLink} onClick={() => setShowOutput((s) => !s)} aria-expanded={showOutput}>
              {t("output")} · <code>{status.link.checks.command}</code>
            </button>
          )}
          {showOutput && status.link.checks && <pre className={styles.output}>{status.link.checks.output || "—"}</pre>}
          {(checks.error || remove.error) && <Notice onDismiss={() => (checks.reset(), remove.reset())}>{(checks.error ?? remove.error)?.message ?? ""}</Notice>}
          <div className={styles.actions}>
            {!status.check_command && <span className={styles.hint}>{t("noCommand", { name: status.link.name })}</span>}
            <Button disabled={running || checks.isPending || !!status.error} onClick={() => checks.mutate()}>
              {checks.isPending ? t("running") : t("runChecks")}
            </Button>
            {!ship && (
              <Button kind="ghost" aria-label={t("removeLabel", { name: status.link.name })} disabled={running || remove.isPending} onClick={() => remove.mutate()}>
                {t("remove")}
              </Button>
            )}
          </div>
        </div>
      )}
      {url && (
        <button className={styles.prLink} onClick={() => void openUrl(url)}>
          {t("pr")} · {url.replace(/^https:\/\/github\.com\//, "")}
        </button>
      )}
    </li>
  );
}

export function LinkedRepos({ repo, repoName, feature, ship = false }: { repo: string; repoName: string; feature: FeatureView; ship?: boolean }) {
  const t = useT(text);
  const client = useQueryClient();
  const projects = useProjects();
  const project = projectOf(projects.data, repo);
  const linkedKeys = [...feature.linked, ...feature.planned].map((l) => l.repo);
  const candidates = (project?.repos ?? []).filter((r) => r !== repo && !linkedKeys.includes(r));
  const status = useQuery({ queryKey: keys.linked(repo, feature.id), queryFn: () => call("linked.status", { repo, id: feature.id }), enabled: feature.linked.length > 0 });
  const add = useMutation({
    mutationFn: (other: string) => call("linked.add", { repo, id: feature.id, other }),
    onSuccess: () => {
      void client.invalidateQueries({ queryKey: keys.linked(repo, feature.id) });
      void client.invalidateQueries({ queryKey: keys.feature(repo, feature.id) });
    },
  });
  if (linkedKeys.length === 0 && (!project || candidates.length === 0)) return null;
  if (ship && feature.linked.length === 0) return null;
  const running = !!feature.last_run?.running;
  const shown = [...(status.data ?? [])].sort((a, b) => a.place - b.place);
  const homePlace = shown.findIndex((s, i) => s.place !== i + 1) + 1 || shown.length + 1;
  const before = ship ? shown.filter((s) => s.place < homePlace) : [];
  const after = shown.filter((s) => !before.includes(s));
  const homePr = feature.shipped?.url ? (feature.shipped.merged_ms != null ? "prMerged" : feature.shipped.closed ? "prClosed" : "prOpen") : null;
  return (
    <section className={styles.section} aria-label={t("title")}>
      <div className={styles.head}>
        <span className={styles.title}>{t("title")}</span>
        <span className={styles.count}>{linkedKeys.length + 1}</span>
      </div>
      <p className={styles.help}>{ship ? t("helpShip") : t("help")}</p>
      <ul className={styles.repos}>
        {before.map((s) => (
          <LinkedRow key={s.link.repo} repo={repo} feature={feature} status={s} ship={ship} />
        ))}
        <li className={styles.repo}>
          <div className={styles.repoHead}>
            {ship && status.data && <Place n={homePlace} />}
            <span className={styles.repoText}>
              <span className={styles.repoName}>{repoName}</span>
              <span className={styles.repoMeta}>
                {feature.last_run?.branch ?? "—"} · {t.plural(feature.files.length, "filesOne", "files")}
              </span>
            </span>
            {ship && homePr && <Badge tone={homePr === "prMerged" ? "ok" : homePr === "prClosed" ? "neutral" : "accent"}>{t(homePr)}</Badge>}
            <Badge tone="neutral">{t("home")}</Badge>
          </div>
        </li>
        {feature.linked.length > 0 && status.isPending && (
          <li className={styles.repo} aria-busy>
            <span className={styles.hint}>{t("loading")}</span>
          </li>
        )}
        {after.map((s) => (
          <LinkedRow key={s.link.repo} repo={repo} feature={feature} status={s} ship={ship} />
        ))}
        {!ship && feature.planned.map((p) => <PlannedRow key={p.repo} repo={repo} feature={feature} name={p.name} other={p.repo} />)}
      </ul>
      {status.error && <Notice>{status.error.message}</Notice>}
      {add.error && <Notice onDismiss={() => add.reset()}>{add.error.message}</Notice>}
      {!ship && project && linkedKeys.length === 0 && <p className={styles.help}>{t("only", { name: repoName, project: project.name })}</p>}
      {!ship && project && candidates.length > 0 && (
        <select className={styles.select} value="" disabled={running || add.isPending} aria-label={t("add", { project: project.name })} onChange={(e) => e.target.value && add.mutate(e.target.value)}>
          <option value="">{t("add", { project: project.name })}</option>
          {candidates.map((r) => (
            <option key={r} value={r}>
              {repoLabel(r)}
            </option>
          ))}
        </select>
      )}
    </section>
  );
}
