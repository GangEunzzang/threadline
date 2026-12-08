import { Component, type ReactNode } from "react";
import styles from "./ErrorBoundary.module.css";

type State = { error: Error | null };

export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  render() {
    if (!this.state.error) return this.props.children;
    return (
      <div className={styles.screen} role="alert">
        <h1 className={styles.title}>Something went wrong on this screen</h1>
        <p className={styles.lead}>Your work is saved. Reload to continue. If it keeps happening, please report it with the message below.</p>
        <pre className={styles.message}>{this.state.error.message}</pre>
        <button className={styles.button} onClick={() => window.location.reload()}>
          Reload
        </button>
      </div>
    );
  }
}
