import { useMutation } from "@tanstack/react-query";
import { call, type HubSkillReview, type ToolsHub } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState } from "react";
import { useT } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { text } from "./copy";
import { Dialog } from "./ServerDialogs";
import styles from "./AgentTools.module.css";

const SKILL_AGENTS = ["claude_code", "codex"];

async function pickFolder(): Promise<string | null> {
  try {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const picked = await open({ directory: true, multiple: false });
    return typeof picked === "string" ? picked : null;
  } catch {
    return null;
  }
}

function bytes(n: number) {
  return n < 1024 ? `${n} B` : n < 1024 * 1024 ? `${(n / 1024).toFixed(1)} KB` : `${(n / 1024 / 1024).toFixed(1)} MB`;
}

export function InstallSkillDialog({ hub, repo, onDone }: { hub: ToolsHub; repo: string; onDone: (next?: ToolsHub) => void }) {
  const t = useT(text);
  const [source, setSource] = useState("");
  const [review, setReview] = useState<HubSkillReview | null>(null);
  const [targets, setTargets] = useState<Set<string>>(new Set());
  const name = (id: string) => hub.agents.find((a) => a.id === id)?.name ?? id;
  const look = useMutation({
    mutationFn: () => call("tools_hub.skill_review", { source }),
    onSuccess: (r) => {
      setReview(r);
      setTargets(new Set(SKILL_AGENTS.filter((a) => hub.agents.some((x) => x.id === a && x.found) && !r.exists_for.includes(a))));
    },
  });
  const install = useMutation({ mutationFn: () => call("tools_hub.skill_install", { review: review?.id ?? "", agents: [...targets], repo }), onSuccess: (v) => onDone(v) });
  const options = SKILL_AGENTS.filter((a) => hub.agents.some((x) => x.id === a && x.found)).flatMap((a) => [a, `${a}@project`]);
  const label = (o: string) => (o.endsWith("@project") ? t("thisRepo", { agent: name(o.replace("@project", "")) }) : name(o));

  if (review) {
    return (
      <Dialog
        wide
        title={t("reviewTitle", { name: review.name })}
        onClose={() => onDone()}
        actions={
          <>
            <Button kind="ghost" onClick={() => (setReview(null), install.reset())}>
              {t("back")}
            </Button>
            <Button kind="primary" disabled={targets.size === 0 || install.isPending} onClick={() => install.mutate()}>
              {t("install")}
            </Button>
          </>
        }
      >
        {install.error && <Notice>{install.error.message}</Notice>}
        {review.description && <p className={styles.reviewDesc}>{review.description}</p>}
        <p className={styles.keychainLine}>
          <Icon name="info" size={12} />
          {t("noRun")}
        </p>
        <ul className={styles.fileList} aria-label={t("files", { n: review.files.length })}>
          {review.files.map((f) => (
            <li key={f.path} className={styles.fileRow}>
              <span className={styles.filePath} title={f.path}>
                {f.path}
              </span>
              {f.script && (
                <span className={styles.tag}>
                  <Icon name="terminal" size={12} />
                  {t("scriptMark")}
                </span>
              )}
              <span className={styles.fileSize}>{bytes(f.bytes)}</span>
            </li>
          ))}
        </ul>
        {review.exists_for.length > 0 && <p className={styles.help}>{t("existsFor", { list: review.exists_for.map(name).join(", ") })}</p>}
        <div className={styles.field}>
          <span>{t("installTo")}</span>
          <div className={styles.checks}>
            {options.map((o) => (
              <label key={o} className={styles.check}>
                <input
                  type="checkbox"
                  checked={targets.has(o)}
                  disabled={!o.endsWith("@project") && review.exists_for.includes(o)}
                  onChange={() =>
                    setTargets((s) => {
                      const next = new Set(s);
                      if (next.has(o)) next.delete(o);
                      else next.add(o);
                      return next;
                    })
                  }
                />
                {label(o)}
              </label>
            ))}
          </div>
        </div>
      </Dialog>
    );
  }
  return (
    <Dialog
      wide
      title={t("installSkill")}
      onClose={() => onDone()}
      actions={
        <>
          <Button kind="ghost" onClick={() => onDone()}>
            {t("cancel")}
          </Button>
          <Button kind="primary" disabled={!source.trim() || look.isPending} onClick={() => look.mutate()}>
            {t("review")}
          </Button>
        </>
      }
    >
      {look.error && <Notice onDismiss={() => look.reset()}>{look.error.message}</Notice>}
      <div className={styles.form}>
        <label className={styles.field}>
          {t("source")}
          <span className={styles.inputRow}>
            <input
              className={`${styles.input} ${styles.mono}`}
              value={source}
              placeholder={t("sourcePh")}
              onChange={(e) => setSource(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && !e.nativeEvent.isComposing && source.trim() && look.mutate()}
              autoFocus
              spellCheck={false}
            />
            <Button onClick={() => void pickFolder().then((p) => p && setSource(p))}>{t("chooseFolder")}</Button>
          </span>
        </label>
      </div>
    </Dialog>
  );
}

export function ExportDialog({ hub, paths, onDone }: { hub: ToolsHub; paths: string[]; onDone: (saved?: string) => void }) {
  const t = useT(text);
  const [dest, setDest] = useState(hub.downloads);
  const [zip, setZip] = useState(true);
  const run = useMutation({ mutationFn: () => call("tools_hub.skill_export", { paths, dest, zip }), onSuccess: (r) => onDone(r.path) });
  return (
    <Dialog
      title={t("exportTitle", { n: paths.length })}
      onClose={() => onDone()}
      actions={
        <>
          <Button kind="ghost" onClick={() => onDone()}>
            {t("cancel")}
          </Button>
          <Button kind="primary" disabled={!dest.trim() || run.isPending} onClick={() => run.mutate()}>
            {t("export")}
          </Button>
        </>
      }
    >
      {run.error && <Notice onDismiss={() => run.reset()}>{run.error.message}</Notice>}
      <div className={styles.form}>
        <label className={styles.field}>
          {t("exportTo")}
          <span className={styles.inputRow}>
            <input className={`${styles.input} ${styles.mono}`} value={dest} onChange={(e) => setDest(e.target.value)} spellCheck={false} />
            <Button onClick={() => void pickFolder().then((p) => p && setDest(p))}>{t("chooseFolder")}</Button>
          </span>
        </label>
        <span className={styles.segment} role="radiogroup" aria-label={t("export")}>
          <button role="radio" aria-checked={zip} className={zip ? styles.segOn : styles.seg} onClick={() => setZip(true)}>
            {t("asZip")}
          </button>
          <button role="radio" aria-checked={!zip} className={!zip ? styles.segOn : styles.seg} onClick={() => setZip(false)}>
            {t("asFolder")}
          </button>
        </span>
      </div>
    </Dialog>
  );
}
