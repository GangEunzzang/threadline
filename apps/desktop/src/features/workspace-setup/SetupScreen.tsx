import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoConfig, type RepoInfo, type SetupReport } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState, type ReactNode } from "react";
import { GUIDE_URL } from "../../shared/links";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { useTrySample } from "../../shared/useTrySample";
import styles from "./Setup.module.css";

type State = "ok" | "fix" | "optional";

function Row({ state, title, children, action }: { state: State; title: string; children: ReactNode; action?: ReactNode }) {
  return (
    <li className={styles.row}>
      <span className={`${styles.mark} ${styles[state]}`} aria-label={state === "ok" ? "Ready" : state === "fix" ? "Needs attention" : "Optional"}>
        {state === "ok" ? <Icon name="check" size={12} /> : state === "fix" ? "!" : null}
      </span>
      <span className={styles.rowText}>
        <span className={styles.rowTitle}>{title}</span>
        <span className={styles.rowBody}>{children}</span>
      </span>
      {action && <span className={styles.rowAction}>{action}</span>}
    </li>
  );
}

function Form({ repo, report, onDone }: { repo: RepoInfo; report: SetupReport; onDone: (next: "sample" | "feature" | "list") => void }) {
  const client = useQueryClient();
  const [config, setConfig] = useState<RepoConfig>(report.config);
  const save = useMutation({
    mutationFn: (next: "sample" | "feature" | "list") => call("config.save", { repo: repo.path, config }).then((r) => ({ r, next })),
    onSuccess: ({ r, next }) => {
      client.setQueryData(keys.setup(repo.path), r);
      onDone(next);
    },
  });
  const installed = report.agents.filter((a) => a.installed);
  const set = (patch: Partial<RepoConfig>) => setConfig((c) => ({ ...c, ...patch }));
  const preview = config.preview ?? { command: "", url: "" };
  const ready = [installed.length > 0, !!config.checks?.trim(), !!config.preview?.url, report.design.tokens.length > 0, !report.github_blocked];
  const done = ready.filter(Boolean).length;

  return (
    <>
      <div className={styles.progress}>
        <span role="progressbar" aria-valuenow={done} aria-valuemin={0} aria-valuemax={ready.length} aria-label="Setup progress" className={styles.track}>
          <span className={`${styles.fill} ${styles[`fill${done}`]}`} />
        </span>
        <span className={styles.count}>
          {done} of {ready.length} ready
        </span>
      </div>
      <ul className={styles.list}>
        <Row state="ok" title="Repository">
          <span>
            {report.name} {report.branch === "HEAD" ? "is on a detached HEAD" : <>on <code>{report.branch}</code></>}
            {report.clean ? "." : ", with uncommitted changes."} Your main checkout stays as it is. Agents work in their own folders.
          </span>
        </Row>
        <Row
          state={installed.length > 0 ? "ok" : "fix"}
          title="Agent"
          action={
            installed.length > 1 && (
              <select className={styles.select} value={config.agent ?? ""} onChange={(e) => set({ agent: e.target.value })} aria-label="Default agent">
                {installed.map((a) => (
                  <option key={a.agent} value={a.agent}>
                    {a.label}
                  </option>
                ))}
              </select>
            )
          }
        >
          {installed.length > 0
            ? `${installed.map((a) => `${a.label} ${a.version ?? ""}`.trim()).join(" and ")} ${installed.length > 1 ? "are" : "is"} installed.`
            : "No agent found. Install Claude Code or Codex, sign in once in a terminal, then reopen Threadline."}
        </Row>
        <Row state={config.checks?.trim() ? "ok" : "fix"} title="Checks">
          <span>The command QA runs on each feature’s branch.</span>
          <input
            className={styles.input}
            value={config.checks ?? ""}
            onChange={(e) => set({ checks: e.target.value })}
            placeholder="npm test"
            spellCheck={false}
            aria-label="Checks command"
          />
        </Row>
        <Row state={config.preview?.url ? "ok" : "optional"} title="App preview">
          <span>How to start your app, so Threadline can show and capture screens.</span>
          <span className={styles.pair}>
            <input
              className={styles.input}
              value={preview.command}
              onChange={(e) => set({ preview: { ...preview, command: e.target.value } })}
              placeholder="npm run dev"
              spellCheck={false}
              aria-label="Command that starts the app"
            />
            <input
              className={styles.input}
              value={preview.url}
              onChange={(e) => set({ preview: { ...preview, url: e.target.value } })}
              placeholder="http://localhost:3000"
              spellCheck={false}
              aria-label="Address of the running app"
            />
          </span>
        </Row>
        <Row state={config.setup?.trim() || (config.copy?.length ?? 0) > 0 ? "ok" : "optional"} title="Feature folders">
          <span>Each feature gets its own folder. Prepare it the way your app needs before the agent starts.</span>
          <span className={styles.pair}>
            <input
              className={styles.input}
              value={config.setup ?? ""}
              onChange={(e) => set({ setup: e.target.value || null })}
              placeholder="npm install"
              spellCheck={false}
              aria-label="Setup command for new feature folders"
            />
            <input
              className={styles.input}
              value={(config.copy ?? []).join(", ")}
              onChange={(e) => set({ copy: e.target.value.split(",").map((s) => s.trim()).filter(Boolean) })}
              placeholder=".env, .env.local"
              spellCheck={false}
              aria-label="Untracked files to copy into each feature folder"
            />
          </span>
          <span className={styles.hint}>The command runs once in each new folder. Listed files (comma-separated) are copied from your repository, since git doesn’t carry them.</span>
        </Row>
        <Row state={report.design.tokens.length > 0 ? "ok" : "optional"} title="Design system">
          {report.design.tokens.length > 0 ? (
            <span>
              Found {report.design.tokens.map((t, i) => (
                <span key={t}>
                  {i > 0 && ", "}
                  <code>{t}</code>
                </span>
              ))}
              {report.design.components && (
                <>
                  {" "}and components in <code>{report.design.components}</code>
                </>
              )}
              . Agents design with these.
            </span>
          ) : (
            "No design tokens found. Agents will follow the look of your existing screens."
          )}
        </Row>
        <Row state={report.github_blocked ? "optional" : "ok"} title="GitHub">
          <span>{report.github_blocked ?? "Signed in. You can open pull requests from Threadline."}</span>
          {report.github_blocked?.includes("gh auth login") && <span className={styles.hint}>Run it in a terminal, then come back.</span>}
        </Row>
      </ul>
      {save.error && <Notice onDismiss={() => save.reset()}>{save.error.message}</Notice>}
      <div className={styles.actions}>
        <Button kind="primary" onClick={() => save.mutate("sample")} disabled={save.isPending}>
          Try it with a sample feature
        </Button>
        <Button onClick={() => save.mutate("feature")} disabled={save.isPending}>
          Start my own feature
        </Button>
        <span className={styles.spacer} />
        <span className={styles.note}>
          Saved to <code>threadline/config.json</code>, so your team gets the same setup.
        </span>
      </div>
    </>
  );
}

export function SetupScreen({ repo, onClose }: { repo: RepoInfo; onClose?: () => void }) {
  const report = useQuery({ queryKey: keys.setup(repo.path), queryFn: () => call("repo.setup", { repo: repo.path }) });
  const go = useRoute((s) => s.go);
  const sample = useTrySample();
  const done = (next: "sample" | "feature" | "list") => {
    onClose?.();
    if (next === "sample") sample.mutate();
    else go({ name: next === "feature" ? "new" : "features" });
  };

  return (
    <div className={styles.screen}>
      <div className={styles.top} data-tauri-drag-region>
        <a className={styles.link} href={GUIDE_URL} target="_blank" rel="noreferrer">
          Read the guide
        </a>
        {onClose && (
          <Button kind="ghost" onClick={onClose}>
            Close
          </Button>
        )}
      </div>
      <main className={styles.main}>
        <div className={styles.column}>
          <div className={styles.intro}>
            <span className={styles.eyebrow}>Setting up {repo.name}</span>
            <h1 className={styles.title}>{report.data?.configured ? "Repository setup" : "Almost ready. Here’s what Threadline found."}</h1>
            <p className={styles.lead}>We checked your repository and filled in what we could. Change anything that looks wrong.</p>
          </div>
          {report.error && <Notice>{report.error.message}</Notice>}
          {!report.data && !report.error && <p className={styles.note}>Looking at your repository…</p>}
          {report.data && <Form repo={repo} report={report.data} onDone={done} />}
          {sample.error && <Notice onDismiss={() => sample.reset()}>{sample.error.message}</Notice>}
        </div>
      </main>
    </div>
  );
}
