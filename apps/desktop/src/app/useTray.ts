import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { useQuery, useQueryClient, type QueryClient } from "@tanstack/react-query";
import { call, type PingView } from "@threadline/api-client";
import { useEffect, useRef, useState } from "react";
import { useLiveSessions } from "../entities/outside";
import { useTermAgents } from "../entities/term-agent";
import { useAllFeatures } from "../features/work";
import { useLang } from "../shared/i18n";
import { PAUSE_MS, useNotifyPrefs } from "../shared/notifyPrefs";
import { keys } from "../shared/queryKeys";
import { trayModel, type TrayAction } from "./tray";

const PUSH_MS = 300;
const CLOCK_MS = 30_000;

export async function runTrayAction(client: QueryClient, action: TrayAction, now = Date.now()) {
  const view = await client.fetchQuery({ queryKey: keys.pings, queryFn: () => call("pings.get"), staleTime: 0 });
  const next = await call("pings.save", { prefs: { ...view.prefs, paused_until_ms: action === "pause" ? now + PAUSE_MS : null } });
  client.setQueryData<PingView>(keys.pings, next);
}

/** Keeps the menu bar item in step with what waits on you; the shell only draws the model and reports clicks. */
export function useTray(connected: boolean) {
  const client = useQueryClient();
  const show = useNotifyPrefs((s) => s.menuBar);
  const muted = useNotifyPrefs((s) => s.muted);
  useLang((s) => s.lang);
  const loads = useAllFeatures(connected && show);
  const terminals = useTermAgents(connected && show).data;
  const outside = useLiveSessions(connected && show).data;
  const pings = useQuery({ queryKey: keys.pings, queryFn: () => call("pings.get"), enabled: connected && show }).data?.prefs;
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const timer = window.setInterval(() => setNow(Date.now()), CLOCK_MS);
    return () => window.clearInterval(timer);
  }, []);
  const until = pings?.paused_until_ms ?? null;
  useEffect(() => {
    if (until === null || until <= Date.now()) return;
    const timer = window.setTimeout(() => setNow(Date.now()), until - Date.now() + 50);
    return () => window.clearTimeout(timer);
  }, [until]);

  const json = JSON.stringify(trayModel({ show, connected, loads, terminals, outside, muted, pings, now: new Date(now) }));
  const sent = useRef("");
  useEffect(() => {
    const timer = window.setTimeout(() => {
      if (sent.current === json) return;
      sent.current = json;
      void invoke("tray_set", { model: JSON.parse(json) }).catch(() => undefined);
    }, PUSH_MS);
    return () => window.clearTimeout(timer);
  }, [json]);

  useEffect(() => {
    const off = listen<TrayAction>("tray://action", (e) => void runTrayAction(client, e.payload).catch(() => undefined));
    return () => void off.then((f) => f()).catch(() => undefined);
  }, [client]);
}
