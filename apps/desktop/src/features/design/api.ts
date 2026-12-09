import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type FeatureId, type FeatureView } from "@threadline/api-client";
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
  return useFeatureMutation(repo, id, ({ brief, references }: { brief: string; references: string[] }) =>
    call("design.start", { repo, id, brief, allow_commands: true, references }),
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

export function useDesignHtml(repo: string, id: FeatureId, path: string, version: number) {
  return useQuery({
    queryKey: keys.designFile(repo, id, path, version),
    queryFn: () => call("design.file", { repo, id, path }),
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
