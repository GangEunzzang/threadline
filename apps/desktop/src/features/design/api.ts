import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type BuildFile, type FeatureId, type FeatureView } from "@threadline/api-client";
import { useEffect, useRef, useState } from "react";
import { tr, type Dict } from "../../shared/i18n";
import { keys } from "../../shared/queryKeys";

const text: Dict<"dialogTitle" | "images"> = {
  en: { dialogTitle: "Add your own design", images: "Images" },
  ko: { dialogTitle: "직접 만든 디자인 추가", images: "이미지" },
};

export const NO_IMAGE = "No image picked.";

function useFeatureMutation<T>(repo: string, id: FeatureId, fn: (arg: T) => Promise<FeatureView>) {
  const client = useQueryClient();
  return useMutation({ mutationFn: fn, onSuccess: (view) => client.setQueryData(keys.feature(repo, id), view) });
}

export function useStartDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ brief, references, set }: { brief: string; references: string[]; set?: string }) =>
    call("design.start", { repo, id, brief, allow_commands: true, references, ...(set ? { set } : {}) }),
  );
}

export async function pickImages(title: string): Promise<string[]> {
  const { open } = await import("@tauri-apps/plugin-dialog");
  const picked = await open({ title, multiple: true, filters: [{ name: tr(text)("images"), extensions: ["png", "jpg", "jpeg", "webp", "gif"] }] });
  return Array.isArray(picked) ? picked : typeof picked === "string" ? [picked] : [];
}

export function useCaptureFeature(repo: string, id: FeatureId) {
  return useMutation({ mutationFn: ({ url, reference }: { url: string; reference: boolean }) => call("design.capture", { repo, id, url, reference }) });
}

export function useSignIn(repo: string) {
  return useMutation({ mutationFn: (url: string) => call("designs.sign_in", { repo, url }) });
}

export function useApproveDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ round, key }: { round: number; key: string }) => call("design.approve", { repo, id, round, key }));
}

export function useSkipDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("design.skip", { repo, id }));
}

export function useLiveVariants(repo: string, id: FeatureId, round: number, running: boolean) {
  return useQuery({
    queryKey: keys.designVariants(repo, id, round),
    queryFn: () => call("design.variants", { repo, id, round }),
    enabled: running,
    refetchInterval: running ? 1500 : false,
  });
}

export function useDesignHtml(repo: string, id: FeatureId, path: string, version: number, enabled = true) {
  return useQuery({
    queryKey: keys.designFile(repo, id, path, version),
    queryFn: () => call("design.file", { repo, id, path }),
    staleTime: Infinity,
    enabled,
  });
}

const BUILD_EVERY_MS = 280;

/** The option files of the design run in progress, as far as the agent has written them. Only what changed crosses the wire. */
export function useDesignBuild(repo: string, id: FeatureId, on: boolean): BuildFile[] {
  const [files, setFiles] = useState<BuildFile[]>([]);
  const stamp = useRef<number | null>(null);
  useEffect(() => {
    if (!on) return;
    let stopped = false;
    let timer = 0;
    stamp.current = null;
    const poll = async () => {
      const view = await call("design.build", { repo, id, since: stamp.current }).catch(() => null);
      if (stopped) return;
      if (view?.files) {
        const changed = view.files;
        const fresh = stamp.current == null;
        stamp.current = view.stamp;
        setFiles((before) => (fresh ? changed : [...before.filter((f) => !changed.some((c) => c.path === f.path)), ...changed].sort((a, b) => a.path.localeCompare(b.path))));
      }
      timer = window.setTimeout(() => void poll(), BUILD_EVERY_MS);
    };
    void poll();
    return () => {
      stopped = true;
      window.clearTimeout(timer);
    };
  }, [repo, id, on]);
  return files;
}

export function useDesignTimeline(repo: string, id: FeatureId, path: string | null, version: number) {
  return useQuery({
    queryKey: ["design-timeline", repo, id, path, version],
    queryFn: () => call("design.timeline", { repo, id, path: path! }),
    enabled: path != null,
    staleTime: Infinity,
  });
}

export function useImportDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, async () => {
    const { open } = await import("@tauri-apps/plugin-dialog");
    const t = tr(text);
    const image = await open({ title: t("dialogTitle"), filters: [{ name: t("images"), extensions: ["png", "jpg", "jpeg", "webp", "gif"] }] });
    if (typeof image !== "string") throw new Error(NO_IMAGE);
    return call("design.import", { repo, id, image });
  });
}

export function useReopenDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, () => call("design.reopen", { repo, id }));
}

export function useAddPin(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (p: { round: number; key: string; x: number; y: number; text: string }) => call("design.pin_add", { repo, id, ...p }));
}

export function useResolvePin(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (pin: string) => call("design.pin_resolve", { repo, id, pin }));
}

export function useSendPins(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, (allowCommands: boolean) => call("design.pins_send", { repo, id, allow_commands: allowCommands }));
}

export function useMatchDesign(repo: string, id: FeatureId) {
  return useFeatureMutation(repo, id, ({ text, shot }: { text: string; shot: string }) =>
    call("message.send", { repo, id, text, agent: null, allow_commands: true, attachments: [shot] }),
  );
}

export function useImageReady(repo: string, id: FeatureId | null) {
  return useQuery({ queryKey: ["design-image-ready", repo, id], queryFn: () => call("design.image_ready", { repo, id: id! }), enabled: id != null, staleTime: 30_000 });
}

/** An image of the feature as a `data:` URL: what a round started from, or one waiting for the design step. */
export function useDesignImage(repo: string, id: FeatureId, path: string | null | undefined) {
  return useQuery({ queryKey: ["design-image", repo, id, path], queryFn: () => call("design.image", { repo, id, path: path! }), enabled: !!path, staleTime: Infinity, retry: false });
}

/** Saves pixels among the feature's attachments and returns the file's path. */
export function keepImage(repo: string, id: FeatureId, png: string) {
  return call("attach.paste", { repo, id, png_base64: png });
}

export function useFromImage(repo: string) {
  const client = useQueryClient();
  return useMutation({
    mutationFn: ({ id, image, note, agent }: { id: FeatureId; image: string; note: string; agent?: string }) => call("design.from_image", { repo, id, image, note, agent, allow_commands: true }),
    onSuccess: (view) => {
      client.setQueryData(keys.feature(repo, view.id), view);
      void client.invalidateQueries({ queryKey: keys.features(repo) });
    },
  });
}
