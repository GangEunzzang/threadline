import { Button } from "@threadline/ui";
import { useEffect } from "react";
import { useT, type Dict } from "../shared/i18n";
import { startUpdates, useUpdate } from "../shared/update";
import styles from "./Shell.module.css";

export const updateText: Dict<
  "ready" | "readySource" | "update" | "later" | "waiting" | "dontWait" | "installing" | "building" | "restarting" | "dirty" | "branch" | "build" | "failed" | "close"
> = {
  en: {
    ready: "A new version is ready · {version}",
    readySource: "{n} new commits on main · {version}",
    update: "Update",
    later: "Later",
    waiting: "Updating when {n} running job(s) finish. Your work won't be cut off.",
    dontWait: "Not now",
    installing: "Downloading the update. Threadline reopens where you are.",
    building: "Building the new version from source. This takes a few minutes.",
    restarting: "Restarting with the new version…",
    dirty: "The source folder has unsaved changes, so it wasn't updated.",
    branch: "The source folder is on a branch other than main, so it wasn't updated.",
    build: "The new version didn't build. The current one keeps running.",
    failed: "Couldn't update: {message}",
    close: "Close",
  },
  ko: {
    ready: "새 버전이 있어요 · {version}",
    readySource: "main 에 새 커밋 {n}개가 있어요 · {version}",
    update: "업데이트",
    later: "나중에",
    waiting: "실행 중인 작업 {n}개가 끝나면 업데이트할게요. 하던 일은 끊기지 않아요.",
    dontWait: "지금은 안 함",
    installing: "업데이트를 받는 중이에요. 끝나면 보던 화면으로 다시 열려요.",
    building: "소스에서 새 버전을 만드는 중이에요. 몇 분 걸려요.",
    restarting: "새 버전으로 다시 여는 중이에요…",
    dirty: "소스 폴더에 저장하지 않은 변경이 있어서 업데이트하지 않았어요.",
    branch: "소스 폴더가 main 이 아닌 브랜치라서 업데이트하지 않았어요.",
    build: "새 버전을 만들지 못했어요. 지금 버전은 그대로 써요.",
    failed: "업데이트하지 못했어요: {message}",
    close: "닫기",
  },
};

export function UpdateBanner() {
  const t = useT(updateText);
  const { phase, info, blocker, step, dismissed, install, cancelWait, dismiss } = useUpdate();
  useEffect(() => startUpdates(), []);

  if (phase === "waiting" && blocker?.kind === "busy") {
    return (
      <div className={styles.update} role="status">
        <span className={styles.updateText}>{t("waiting", { n: blocker.running })}</span>
        <Button kind="ghost" onClick={cancelWait}>{t("dontWait")}</Button>
      </div>
    );
  }
  if (phase === "installing") {
    const text = step === "restart" ? t("restarting") : info?.from_source ? t("building") : t("installing");
    return (
      <div className={styles.update} role="status">
        <span className={styles.updateText}>{text}</span>
      </div>
    );
  }
  if (phase === "error" && blocker) {
    const text = blocker.kind === "dirty" ? t("dirty") : blocker.kind === "branch" ? t("branch") : blocker.kind === "build" ? t("build") : blocker.kind === "other" ? t("failed", { message: blocker.message }) : "";
    return (
      <div className={styles.updateError} role="alert">
        <span className={styles.updateText}>{text}</span>
        <Button kind="ghost" onClick={dismiss}>{t("close")}</Button>
      </div>
    );
  }
  if (phase === "available" && info && !dismissed) {
    return (
      <div className={styles.update} role="status">
        <span className={styles.updateText}>{info.from_source ? t("readySource", { n: info.behind, version: info.version }) : t("ready", { version: info.version })}</span>
        <Button kind="ghost" onClick={dismiss}>{t("later")}</Button>
        <Button kind="primary" onClick={() => void install()}>{t("update")}</Button>
      </div>
    );
  }
  return null;
}
