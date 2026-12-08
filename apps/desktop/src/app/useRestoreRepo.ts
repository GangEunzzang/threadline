import { call } from "@threadline/api-client";
import { useEffect, useState } from "react";
import { useRoute } from "../shared/route";

let attempted = false;

export function useRestoreRepo(connection: "connecting" | "connected" | "lost"): boolean {
  const repo = useRoute((s) => s.repo);
  const setRepo = useRoute((s) => s.setRepo);
  const [done, setDone] = useState(attempted || repo !== null);

  useEffect(() => {
    if (done || connection !== "connected") return;
    attempted = true;
    call("repo.recent")
      .then((list) => {
        const last = list[0];
        if (last && !useRoute.getState().repo) setRepo(last);
      })
      .catch(() => undefined)
      .finally(() => setDone(true));
  }, [connection, done, setRepo]);

  return done || connection === "lost";
}
