import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type RepoInfo, type ScreenVersion, type ScreenView } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { DesignFrame } from "../../shared/DesignFrame";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { ago, relativeTime } from "../../shared/time";
import { useCapture, useLastCapture, useLibrary, useVersionHtml } from "./api";
import styles from "./Designs.module.css";
import { STATUS } from "./status";

function Compare({ repo, screen, version }: { repo: RepoInfo; screen: ScreenView; version: ScreenVersion }) {
  const html = useVersionHtml(repo.path, version.feature, version.path);
  const last = useLastCapture(repo.path, screen.screen);
  const setup = useQuery({ queryKey: keys.setup(repo.path), queryFn: () => call("repo.setup", { repo: repo.path }), staleTime: 60_000 });
  const capture = useCapture(repo.path, screen.screen);
  const [url, setUrl] = useState<string | null>(null);
  const value = url ?? last.data?.url ?? setup.data?.config.preview?.url ?? "http://localhost:3000";
  const built = last.data;
  return (
    <div className={styles.compare}>
      <form
        className={styles.captureBar}
        onSubmit={(e) => {
          e.preventDefault();
          capture.mutate(value);
        }}
      >
        <label className={styles.captureLabel} htmlFor="capture-url">
          Running app
        </label>
        <input id="capture-url" className={styles.captureInput} value={value} onChange={(e) => setUrl(e.target.value)} spellCheck={false} />
        <Button type="submit" disabled={capture.isPending}>
          {capture.isPending ? "Capturing…" : built ? "Capture again" : "Capture"}
        </Button>
      </form>
      {capture.error && <Notice onDismiss={() => capture.reset()}>{capture.error.message}</Notice>}
      <div className={styles.pair}>
        <figure className={styles.side2}>
          <figcaption className={styles.pairHead}>
            <span>Design · v{version.round}</span>
            <span className={styles.muted}>{version.feature}</span>
          </figcaption>
          <DesignFrame html={html.data} title={version.title} large error={html.error?.message} />
        </figure>
        <figure className={styles.side2}>
          <figcaption className={styles.pairHead}>
            <span>Built</span>
            <span className={styles.muted}>{built ? `${built.url} · ${ago(built.at_ms)}` : "not captured yet"}</span>
          </figcaption>
          {built ? (
            <img className={styles.shot} src={`data:image/png;base64,${built.png_base64}`} alt={`The running app at ${built.url}`} />
          ) : (
            <div className={styles.noShot}>
              <p>Start your app{setup.data?.config.preview?.command ? <> with <code>{setup.data.config.preview.command}</code></> : null}, enter the page’s address above, and capture it to compare.</p>
            </div>
          )}
        </figure>
      </div>
    </div>
  );
}

export function ScreenDetail({ repo, screen: name }: { repo: RepoInfo; screen: string }) {
  const library = useLibrary(repo.path);
  const go = useRoute((s) => s.go);
  const client = useQueryClient();
  const [picked, setPicked] = useState<number>(0);
  const screen = library.data?.find((s) => s.screen === name);
  const match = useMutation({
    mutationFn: (version: ScreenVersion) =>
      call("feature.create", {
        repo: repo.path,
        description: `Make the "${screen?.title}" screen match its design\n\nThe design is ${version.path} (${version.title}, from ${version.feature}). Compare the running screen with it and change the code until they match. Keep using the project's components and design tokens.`,
      }),
    onSuccess: (feature) => {
      void client.invalidateQueries({ queryKey: keys.features(repo.path) });
      go({ name: "feature", id: feature.id });
    },
  });

  if (library.error) return <Notice>{library.error.message}</Notice>;
  if (!library.data) return <p className={styles.loading}>Loading…</p>;
  if (!screen) return <Notice>This screen has no designs anymore.</Notice>;
  const version = screen.versions[picked] ?? screen.latest;
  const status = STATUS[screen.status];

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: "Designs", to: { name: "designs" } }, { label: screen.title }]}
        right={
          <span className={`${styles.status} ${styles[status.tone]}`}>
            <span className={styles.dot} />
            {status.label}
          </span>
        }
      />
      <div className={styles.body}>
        <nav className={styles.versions} aria-label="Versions">
          <span className={styles.versionsTitle}>
            {screen.versions.length} version{screen.versions.length === 1 ? "" : "s"}
          </span>
          <ol className={styles.versionList}>
            {screen.versions.map((v, i) => (
              <li key={`${v.feature}-${v.round}`}>
                <button className={i === picked ? styles.versionOn : styles.version} aria-current={i === picked} onClick={() => setPicked(i)}>
                  <span className={styles.versionTitle}>
                    v{v.round} · {v.title}
                  </span>
                  <span className={styles.versionMeta}>
                    {v.feature} · {relativeTime(v.at_ms)}
                  </span>
                  <span className={v.approved ? styles.versionApproved : styles.versionMeta}>{v.approved ? "Approved" : `${v.options} options`}</span>
                </button>
              </li>
            ))}
          </ol>
        </nav>
        <div className={styles.center}>
          <Compare key={`${version.feature}-${version.round}`} repo={repo} screen={screen} version={version} />
        </div>
        <aside className={styles.side} aria-label="About this version">
          <h2 className={styles.sideTitle}>File</h2>
          <code className={styles.path}>{version.path}</code>
          <h2 className={styles.sideTitle}>Made in</h2>
          <button className={styles.link} onClick={() => go({ name: "feature", id: version.feature })}>
            {version.feature} · {version.feature_title}
          </button>
          <p className={styles.sideNote}>Its spec, chat and checks are in that feature.</p>
          <span className={styles.spacer} />
          {match.error && <Notice onDismiss={() => match.reset()}>{match.error.message}</Notice>}
          <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={match.isPending} onClick={() => match.mutate(version)}>
            Ask an agent to match this design
          </Button>
          <span className={styles.hint}>Starts a new feature with this design as its goal.</span>
        </aside>
      </div>
    </>
  );
}
