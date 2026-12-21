import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { call, type FeatureId } from "@threadline/api-client";
import { useEffect } from "react";
import { useRoute } from "../shared/route";

export type Link = { repo: string; feature: FeatureId | null; thread?: string } | { brief: true } | { fresh: true };

/** `threadline://open?repo=/path&feature=FEAT-3`, sent in pings to Discord and Slack; `&thread=` opens collected work, `threadline://new` a new feature. */
export function parseLink(url: string): Link | null {
  let u: URL;
  try {
    u = new URL(url);
  } catch {
    return null;
  }
  if (u.protocol !== "threadline:") return null;
  if (u.host === "brief" || u.pathname.replace(/^\/+/, "") === "brief") return { brief: true };
  if (u.host === "new" || u.pathname.replace(/^\/+/, "") === "new") return { fresh: true };
  const repo = u.searchParams.get("repo");
  if (!repo) return null;
  const feature = u.searchParams.get("feature");
  const thread = u.searchParams.get("thread");
  return { repo, feature: feature && /^[A-Z]+-\d+$/.test(feature) ? feature : null, ...(thread ? { thread } : {}) };
}

export async function openLink(link: Link) {
  const route = useRoute.getState();
  if ("brief" in link) {
    route.go({ name: "brief" });
    return;
  }
  if ("fresh" in link) {
    if (route.repo) route.go({ name: "new" });
    return;
  }
  const known = route.repos.find((r) => r.path === link.repo);
  const repo = known ?? (await call("repo.open", { path: link.repo }));
  if (route.repo?.path !== repo.path) route.setRepo(repo);
  useRoute.getState().go(link.feature ? { name: "feature", id: link.feature } : link.thread ? { name: "thread", id: link.thread } : { name: "features" });
}

async function drain(connected: boolean) {
  if (!connected) return;
  const urls = await invoke<string[]>("take_links").catch(() => [] as string[]);
  for (const url of urls) {
    const link = parseLink(url);
    if (link) await openLink(link).catch(() => undefined);
  }
}

/** Opens links that started the app or arrived while it ran, once the background service answers. */
export function useLinks(connected: boolean) {
  useEffect(() => {
    void drain(connected);
    const off = listen("threadline://link", () => void drain(connected));
    return () => void off.then((f) => f()).catch(() => undefined);
  }, [connected]);
}
