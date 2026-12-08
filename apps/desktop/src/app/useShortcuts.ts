import { useEffect } from "react";
import { useRoute } from "../shared/route";

export function useShortcuts() {
  const go = useRoute((s) => s.go);
  const back = useRoute((s) => s.back);
  const hasRepo = useRoute((s) => !!s.repo);
  useEffect(() => {
    if (!hasRepo) return;
    const onKey = (e: KeyboardEvent) => {
      const mod = e.metaKey || e.ctrlKey;
      if (mod && e.key.toLowerCase() === "n") {
        e.preventDefault();
        go({ name: "new" });
      } else if (mod && e.key === "1") {
        e.preventDefault();
        go({ name: "features" });
      } else if (mod && e.key === "[") {
        e.preventDefault();
        back();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [go, back, hasRepo]);
}
