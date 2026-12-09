import { Component, type ErrorInfo, type ReactNode } from "react";
import { describe, record } from "./crashCapture";
import { tr, type Dict } from "../shared/i18n";
import styles from "./ErrorBoundary.module.css";

const text: Dict<"title" | "lead" | "reload"> = {
  en: {
    title: "Something went wrong on this screen",
    lead: "Your work is saved. Reload to continue. If it keeps happening, please report it with the message below.",
    reload: "Reload",
  },
  ko: {
    title: "이 화면에서 문제가 생겼어요",
    lead: "작업은 저장돼 있어요. 새로고침하면 이어서 할 수 있어요. 계속 생기면 아래 메시지와 함께 알려 주세요.",
    reload: "새로고침",
  },
};

type State = { error: Error | null };

export class ErrorBoundary extends Component<{ children: ReactNode }, State> {
  state: State = { error: null };

  static getDerivedStateFromError(error: Error): State {
    return { error };
  }

  componentDidCatch(error: Error, info: ErrorInfo) {
    const [message, stack] = describe(error);
    record("error", message, `${stack}\n${info.componentStack ?? ""}`.trim());
  }

  render() {
    if (!this.state.error) return this.props.children;
    const t = tr(text);
    return (
      <div className={styles.screen} role="alert">
        <h1 className={styles.title}>{t("title")}</h1>
        <p className={styles.lead}>{t("lead")}</p>
        <pre className={styles.message}>{this.state.error.message}</pre>
        <button className={styles.button} onClick={() => window.location.reload()}>
          {t("reload")}
        </button>
      </div>
    );
  }
}
