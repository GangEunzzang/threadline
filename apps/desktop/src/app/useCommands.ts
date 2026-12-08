import type { FeatureView } from "@threadline/api-client";
import { useGuide } from "../shared/guide";
import { useRoute } from "../shared/route";
import { useTheme } from "../shared/theme";
import { useTrySample } from "../shared/useTrySample";
import type { Command } from "./palette";

type Options = { onSetup: () => void; onShortcuts: () => void; features: FeatureView[] };

export function useCommands({ onSetup, onShortcuts, features }: Options): Command[] {
  const go = useRoute((s) => s.go);
  const setRepo = useRoute((s) => s.setRepo);
  const repos = useRoute((s) => s.repos);
  const current = useRoute((s) => s.repo);
  const setTheme = useTheme((s) => s.setTheme);
  const guide = useGuide();
  const sample = useTrySample();
  return [
    ...features.map((f) => ({ id: `f-${f.id}`, label: `${f.id} · ${f.title}`, hint: f.status_line, group: "Features" as const, run: () => go({ name: "feature", id: f.id }) })),
    { id: "go-features", label: "Features", hint: "⌘1", group: "Go to", run: () => go({ name: "features" }) },
    { id: "go-new", label: "New feature", hint: "⌘N", group: "Go to", run: () => go({ name: "new" }) },
    { id: "go-designs", label: "Designs", group: "Go to", run: () => go({ name: "designs" }) },
    { id: "go-system", label: "Design system", group: "Go to", run: () => go({ name: "system" }) },
    { id: "go-map", label: "Map", hint: "Screens, journeys and health", group: "Go to", run: () => go({ name: "map" }) },
    { id: "go-agents", label: "Agents", hint: "Running, spend, history", group: "Go to", run: () => go({ name: "agents" }) },
    { id: "go-settings", label: "Settings", hint: "Theme, notifications, folders", group: "Go to", run: () => go({ name: "settings" }) },
    { id: "a-setup", label: "Repository setup", group: "Actions", run: onSetup },
    ...repos.filter((r) => r.path !== current?.path).map((r) => ({ id: `repo-${r.path}`, label: `Switch to ${r.name}`, hint: r.branch, group: "Go to" as const, run: () => setRepo(r) })),
    { id: "a-switch", label: "Add a repository", group: "Actions", run: () => setRepo(null) },
    { id: "a-guide", label: guide.open ? "Hide getting started" : "Show getting started", group: "Actions", run: () => guide.setOpen(!guide.open) },
    { id: "a-shortcuts", label: "Keyboard shortcuts", hint: "⌘/", group: "Actions", run: onShortcuts },
    { id: "a-sample", label: "Try a sample project", group: "Actions", run: () => sample.mutate() },
    { id: "t-system", label: "Theme: match the system", group: "Actions", run: () => setTheme("system") },
    { id: "t-light", label: "Theme: light", group: "Actions", run: () => setTheme("light") },
    { id: "t-dark", label: "Theme: dark", group: "Actions", run: () => setTheme("dark") },
  ];
}
