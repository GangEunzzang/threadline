import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId, type OpenApp } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { remoteOf } from "../../shared/projects";
import { screenStyles } from "../../shared/ScreenHeader";
import { APP_LABELS, appKind, pickApp, useOpenApps, useOpenIn, useOpenInPref, type AppKind } from "../../shared/openIn";
import styles from "./OpenIn.module.css";

const text: Dict<"openIn" | "opening" | "more" | "title" | "dismiss" | "editor" | "terminal" | "finder"> = {
  en: { openIn: "Open in {app}", opening: "Opening…", more: "Open in another app", title: "Open the feature folder", dismiss: "Dismiss", editor: "Editors", terminal: "Terminals", finder: "Finder" },
  ko: { openIn: "{app}에서 열기", opening: "여는 중…", more: "다른 앱에서 열기", title: "기능 폴더 열기", dismiss: "닫기", editor: "편집기", terminal: "터미널", finder: "Finder" },
};

export function OpenInButton({ repo, id, labelClassName = screenStyles.toolLabel }: { repo: string; id: FeatureId; labelClassName?: string }) {
  const t = useT(text);
  const remote = !!remoteOf(repo);
  const local = useOpenApps();
  const onHost = useQuery({ queryKey: ["host-apps"], queryFn: () => call("remote.apps"), enabled: remote, staleTime: 300_000 });
  const apps = remote ? onHost : local;
  const preferred = useOpenInPref((s) => s.app);
  const open = useOpenIn(repo, id);
  const [menu, setMenu] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);
  const installed = apps.data ?? [];
  const app = pickApp(installed, preferred);

  useEffect(() => {
    if (!menu && !open.error) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) {
        setMenu(false);
        open.reset();
      }
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMenu(false);
        open.reset();
      }
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [menu, open]);

  const go = (target: OpenApp) => {
    setMenu(false);
    open.mutate(target);
  };

  if (remote && !apps.isLoading && installed.length === 0) return null;

  return (
    <div className={styles.wrap} ref={wrap}>
      <span className={styles.split}>
        <Button kind="ghost" className={styles.main} title={t("title")} icon={<Icon name="folder" size={14} />} disabled={open.isPending || apps.isLoading} onClick={() => go(app)}>
          <span className={labelClassName}>{open.isPending ? t("opening") : t("openIn", { app: APP_LABELS[app] })}</span>
        </Button>
        {installed.length > 1 && (
          <Button kind="ghost" className={styles.chev} aria-label={t("more")} aria-haspopup="menu" aria-expanded={menu} disabled={open.isPending} onClick={() => setMenu(!menu)}>
            <Icon name="down" size={12} />
          </Button>
        )}
      </span>
      {menu && (
        <div className={styles.menu} role="menu" aria-label={t("more")}>
          {(["editor", "terminal", "finder"] as AppKind[]).map((kind) => {
            const apps = installed.filter((a) => appKind(a) === kind);
            if (apps.length === 0) return null;
            return (
              <div key={kind} role="group" aria-label={t(kind)} className={styles.group}>
                {kind !== "finder" && <span className={styles.groupLabel}>{t(kind)}</span>}
                {apps.map((a) => (
                  <button key={a} role="menuitem" className={styles.item} onClick={() => go(a)}>
                    {APP_LABELS[a]}
                    {a === app && <Icon name="check" size={12} />}
                  </button>
                ))}
              </div>
            );
          })}
        </div>
      )}
      {open.error && (
        <div className={styles.error} role="alert">
          <Icon name="alert" size={14} />
          <span>{open.error.message}</span>
          <button className={styles.dismiss} aria-label={t("dismiss")} onClick={() => open.reset()}>
            <Icon name="x" size={12} />
          </button>
        </div>
      )}
    </div>
  );
}
