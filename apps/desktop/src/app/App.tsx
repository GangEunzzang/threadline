import { FeatureListScreen } from "../features/feature-list";
import { NewFeatureScreen } from "../features/new-feature";
import { FirstRunScreen } from "../features/workspace-setup";
import { FeatureScreen } from "./FeatureScreen";
import { Providers } from "./providers";
import { useRoute } from "../shared/route";
import styles from "./Shell.module.css";
import { Sidebar } from "./Sidebar";
import { useConnection } from "./useConnection";
import { useRestoreRepo } from "./useRestoreRepo";
import { useShortcuts } from "./useShortcuts";

function Screens() {
  const repo = useRoute((s) => s.repo);
  const view = useRoute((s) => s.view);
  const connection = useConnection();
  const restored = useRestoreRepo(connection);
  useShortcuts();

  if (!repo && !restored) return null;
  if (!repo) return <FirstRunScreen connected={connection === "connected"} />;

  return (
    <div className={styles.shell}>
      <Sidebar connection={connection} />
      <main className={styles.panel}>
        {connection === "lost" && (
          <div className={styles.banner} role="alert">
            The background service isn’t responding. Threadline keeps retrying; your work is saved.
          </div>
        )}
        {view.name === "features" && <FeatureListScreen repo={repo} />}
        {view.name === "new" && <NewFeatureScreen repo={repo} />}
        {view.name === "feature" && <FeatureScreen key={view.id} repo={repo} id={view.id} />}
      </main>
    </div>
  );
}

export function App() {
  return (
    <Providers>
      <Screens />
    </Providers>
  );
}
