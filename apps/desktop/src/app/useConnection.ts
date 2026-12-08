import { daemonConnected, onDaemonStatus } from "@threadline/api-client";
import { useEffect, useState } from "react";

export function useConnection() {
  const [state, setState] = useState<"connecting" | "connected" | "lost">("connecting");
  useEffect(() => {
    let alive = true;
    const unlisten = onDaemonStatus((s) => setState(s.connected ? "connected" : s.failed ? "lost" : "connecting"));
    const poll = async () => {
      for (let i = 0; i < 100 && alive; i++) {
        if (await daemonConnected()) {
          if (alive) setState("connected");
          return;
        }
        await new Promise((r) => setTimeout(r, 150));
      }
    };
    void poll();
    return () => {
      alive = false;
      void unlisten.then((fn) => fn());
    };
  }, []);
  return state;
}
