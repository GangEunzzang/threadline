import { useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView, type ImageReady } from "@threadline/api-client";
import { Button, StateCard } from "@threadline/ui";
import { useEffect, useId, useRef, useState } from "react";
import { useGuide } from "../../shared/guide";
import { useT } from "../../shared/i18n";
import { imageTitle, pngBase64, setWaitingImage, useImageDesign, type ImageSource } from "../../shared/imageDesign";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { useRoute } from "../../shared/route";
import { keepImage, useDesignImage, useFromImage, useImageReady } from "./api";
import { ImageStage } from "./ImageDrop";
import { imageText } from "./imageText";
import styles from "./ImageDesign.module.css";

const NEW = "new";

/** Features an image can go to right now: the spec is approved and nothing is running. */
export function readyFeatures(features: FeatureView[]): FeatureView[] {
  return features.filter((f) => f.spec_approved && !f.last_run?.running && !f.shipped && !f.parent).sort((a, b) => b.updated_ms - a.updated_ms);
}

/** What stands between the image and an agent that can see it; null when nothing does. */
export function agentGap(ready: ImageReady | undefined, override: string | null): "notInstalled" | "blind" | "none" | null {
  if (!ready || override) return null;
  if (ready.installed && ready.sees_images) return null;
  if (ready.able.length === 0) return "none";
  return ready.installed ? "blind" : "notInstalled";
}

function AgentCard({ ready, override, onUse, onSettings }: { ready: ImageReady | undefined; override: string | null; onUse: (agent: string | null) => void; onSettings: () => void }) {
  const t = useT(imageText);
  const gap = agentGap(ready, override);
  if (ready && override) {
    const label = ready.able.find((a) => a.agent === override)?.label ?? override;
    return (
      <p className={styles.using} role="status">
        <span>{t("usingAgent", { agent: label, own: ready.label })}</span>
        <Button kind="ghost" onClick={() => onUse(null)}>
          {t("undo")}
        </Button>
      </p>
    );
  }
  if (!ready || !gap) return null;
  const other = ready.able[0];
  if (gap === "none" || !other) {
    return (
      <StateCard icon="agents" tone="you" size="inline" role="alert" title={t("noneTitle")} actions={<Button onClick={onSettings}>{t("agentSettings")}</Button>}>
        <p>{t("noneBody")}</p>
      </StateCard>
    );
  }
  return (
    <StateCard
      icon="agents"
      tone="you"
      size="inline"
      role="alert"
      title={t(gap === "blind" ? "blindTitle" : "notInstalledTitle", { agent: ready.label })}
      actions={
        <>
          <Button kind="primary" onClick={() => onUse(other.agent)}>
            {t("useAgent", { agent: other.label })}
          </Button>
          <Button kind="ghost" onClick={onSettings}>
            {t("agentSettings")}
          </Button>
        </>
      }
    >
      <p>{t(gap === "blind" ? "blindBody" : "notInstalledBody", { agent: ready.label, other: other.label })}</p>
    </StateCard>
  );
}

function Dialog({ repo, request, onClose }: { repo: string; request: { image: ImageSource | null; feature?: FeatureId }; onClose: () => void }) {
  const t = useT(imageText);
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const client = useQueryClient();
  const go = useRoute((s) => s.go);
  const showTab = useGuide((s) => s.show);
  const [image, setImage] = useState<ImageSource | null>(request.image);
  const [picked, setPicked] = useState<string | null>(request.feature ?? null);
  const [title, setTitle] = useState<string | null>(null);
  const [note, setNote] = useState("");
  const [agent, setAgent] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const features = useQuery({ queryKey: keys.features(repo), queryFn: () => call("features.list", { repo }) });
  const setup = useQuery({ queryKey: keys.setup(repo), queryFn: () => call("repo.setup", { repo }), staleTime: 60_000 });
  const start = useFromImage(repo);
  const sets = useQuery({ queryKey: keys.designSets(repo, picked ?? request.feature ?? ""), queryFn: () => call("ds.sets", { repo, feature: (picked ?? request.feature) as FeatureId }), enabled: !!(picked ?? request.feature) && (picked ?? request.feature) !== NEW, staleTime: 15_000 });
  useEffect(() => {
    if (ref.current && !ref.current.open) ref.current.showModal();
  }, []);

  const fixed = request.feature ? features.data?.find((f) => f.id === request.feature) : undefined;
  const ready = readyFeatures(features.data ?? []);
  const target = picked ?? (request.feature ? request.feature : ready[0]?.id ?? NEW);
  const toNew = target === NEW;
  const feature = toNew ? undefined : (features.data ?? []).find((f) => f.id === target);
  const waits = !!feature && !feature.spec_approved;
  const check = useImageReady(repo, feature && !waits ? feature.id : null);
  const gap = agentGap(check.data, agent);
  const stored = useDesignImage(repo, (feature?.id ?? request.feature ?? "") as FeatureId, image && "path" in image ? image.path : null);
  const shown: ImageSource | null = image && "path" in image ? (stored.data ? { name: image.name, dataUrl: stored.data } : null) : image;
  const name = (title ?? (image ? imageTitle(image.name, "") : "")).trim();
  const running = !!feature?.last_run?.running;
  const tokens = setup.data?.design.tokens ?? [];
  const set = toNew ? undefined : sets.data?.sets.find((x) => x.id === (sets.data?.for_feature ?? sets.data?.default));
  const namedSet = set && ((sets.data?.sets.length ?? 0) > 1 || set.tokens > 0) ? set : undefined;
  const can = !!image && !busy && !gap && !running && (toNew ? name.length > 0 : !!feature) && !(image && "path" in image && stored.isError);

  const close = () => ref.current?.close();
  const pathOf = async (id: FeatureId) => (image && "path" in image ? image.path : keepImage(repo, id, await pngBase64((image as { dataUrl: string }).dataUrl)));
  const submit = async () => {
    if (!image || !can) return;
    setBusy(true);
    setError(null);
    try {
      if (toNew || waits) {
        const made = feature ?? (await call("feature.create", { repo, description: note.trim() ? `${name}\n\n${note.trim()}` : name }));
        setWaitingImage(repo, made.id, await pathOf(made.id));
        void client.invalidateQueries({ queryKey: keys.features(repo) });
        go({ name: "feature", id: made.id });
      } else if (feature) {
        const view = await start.mutateAsync({ id: feature.id, image: await pathOf(feature.id), note, agent: agent ?? undefined });
        setWaitingImage(repo, view.id, null);
        go({ name: "feature", id: view.id });
        showTab("design");
      }
      close();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
      setBusy(false);
    }
  };

  return (
    <dialog ref={ref} className={styles.dialog} onClose={onClose} aria-labelledby={titleId}>
      <h2 id={titleId} className={styles.dialogTitle}>
        {t("dialogTitle")}
      </h2>
      <p className={styles.dialogLead}>{t("dialogLead")}</p>
      <div className={styles.cols}>
        <div className={styles.col}>
          <ImageStage image={shown} onImage={setImage} />
          {image && "path" in image && stored.isError && (
            <StateCard icon="image" tone="you" size="inline" role="alert" title={t("goneTitle")}>
              <p>{t("goneBody")}</p>
            </StateCard>
          )}
        </div>
        <div className={styles.col}>
          {request.feature ? (
            <p className={styles.target}>
              <span className={styles.label}>{t("forFeature")}</span>
              <span className={styles.choiceId}>{request.feature}</span>
              <span className={styles.choiceTitle}>{fixed?.title}</span>
            </p>
          ) : (
            <>
              <span className={styles.label} id={`${titleId}-which`}>
                {t("whichFeature")}
              </span>
              <ul className={styles.choices} role="radiogroup" aria-labelledby={`${titleId}-which`}>
                {ready.map((f) => (
                  <li key={f.id}>
                    <button type="button" role="radio" aria-checked={target === f.id} className={styles.choice} onClick={() => (setPicked(f.id), setAgent(null))}>
                      <span className={styles.radio} aria-hidden />
                      <span className={styles.choiceId}>{f.id}</span>
                      <span className={styles.choiceTitle}>{f.title}</span>
                    </button>
                  </li>
                ))}
                <li>
                  <button type="button" role="radio" aria-checked={toNew} className={styles.choice} onClick={() => (setPicked(NEW), setAgent(null))}>
                    <span className={styles.radio} aria-hidden />
                    <span className={styles.choiceTitle}>{t("newFeature")}</span>
                  </button>
                </li>
              </ul>
              {features.isSuccess && ready.length === 0 && <p className={styles.help}>{t("noneReady")}</p>}
            </>
          )}
          {toNew && (
            <>
              <label className={styles.label} htmlFor={`${titleId}-name`}>
                {t("newTitle")}
              </label>
              <input id={`${titleId}-name`} className={styles.input} value={title ?? (image ? imageTitle(image.name, "") : "")} placeholder={t("newTitlePlaceholder")} onChange={(e) => setTitle(e.target.value)} />
              <p className={styles.help}>{t("newHelp")}</p>
            </>
          )}
          {waits && <p className={styles.help}>{t("specFirstTitle")}</p>}
          <label className={styles.label} htmlFor={`${titleId}-note`}>
            {t("direction")} <span className={styles.optional}>{t("optional")}</span>
          </label>
          <textarea id={`${titleId}-note`} className={styles.note} rows={3} value={note} placeholder={t("directionPlaceholder")} onChange={(e) => setNote(e.target.value)} />
          <p className={styles.help}>
            {namedSet ? (
              t("designSet", { name: namedSet.name, n: namedSet.tokens })
            ) : tokens.length > 0 ? (
              <>
                {t("tokens")}
                {tokens.map((tok, i) => (
                  <span key={tok}>
                    {i > 0 && ", "}
                    <code>{tok.split("/").slice(-2).join("/")}</code>
                  </span>
                ))}
              </>
            ) : (
              t("noTokens")
            )}
          </p>
          {!toNew && !waits && (
            <AgentCard
              ready={check.data}
              override={agent}
              onUse={setAgent}
              onSettings={() => {
                go({ name: "agents" });
                close();
              }}
            />
          )}
          {running && <Notice tone="info">{t("runningTitle")}</Notice>}
          {error && <Notice onDismiss={() => setError(null)}>{error}</Notice>}
        </div>
      </div>
      <div className={styles.actions}>
        <Button kind="ghost" onClick={close}>
          {t("cancel")}
        </Button>
        <Button kind="primary" disabled={!can} onClick={() => void submit()}>
          {busy ? t("working") : toNew ? t("createKeep") : waits ? t("keepForLater") : t("rebuild")}
        </Button>
      </div>
    </dialog>
  );
}

/** Mounted once by the app: opens wherever "start a design from an image" is asked for. */
export function StartFromImage({ repo }: { repo: string }) {
  const request = useImageDesign((s) => s.request);
  const close = useImageDesign((s) => s.close);
  if (!request) return null;
  return <Dialog key={`${request.feature ?? ""}-${request.image?.name ?? ""}`} repo={repo} request={request} onClose={close} />;
}
