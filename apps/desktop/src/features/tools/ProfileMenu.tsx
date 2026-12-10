import { call, type BrowserView, type FeatureId } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { Notice } from "../../shared/Notice";
import { useT, type Dict } from "../../shared/i18n";
import { useBrowser, useBrowserChange, useImportCookies } from "./api";
import styles from "./Browser.module.css";

const text: Dict<
  | "profile" | "profiles" | "guestNote" | "cookies" | "noCookies" | "importFrom" | "newProfile" | "clear" | "remove" | "rename"
  | "name" | "create" | "save" | "cancel" | "importTitle" | "importBody" | "importConsent" | "site" | "from" | "noBrowsers"
  | "copy" | "copying" | "imported" | "loading" | "close" | "browserProfile"
> = {
  en: {
    profile: "Browser profile: {name}",
    profiles: "Browser profiles",
    guestNote: "Empty, cleared each start",
    cookies: "{n} cookies",
    noCookies: "No cookies yet",
    importFrom: "Import cookies…",
    newProfile: "New profile…",
    clear: "Clear cookies",
    remove: "Remove profile",
    rename: "Rename…",
    name: "Profile name",
    create: "Create",
    save: "Save",
    cancel: "Cancel",
    importTitle: "Import cookies into {name}",
    importBody: "Copies the cookies one site keeps in another browser, so the preview and screen captures start signed in.",
    importConsent: "Only cookies for this site and its subdomains are copied. macOS asks before Threadline can open the browser’s cookie key.",
    site: "Site",
    from: "From",
    noBrowsers: "No Chrome, Arc, Brave, Edge or Safari cookies found on this Mac.",
    copy: "Copy cookies",
    copying: "Copying…",
    imported: "Copied {n} cookies into {name}.",
    loading: "Loading…",
    close: "Close",
    browserProfile: "Browser profile",
  },
  ko: {
    profile: "브라우저 프로필: {name}",
    profiles: "브라우저 프로필",
    guestNote: "비어 있음, 시작할 때마다 지움",
    cookies: "쿠키 {n}개",
    noCookies: "쿠키 없음",
    importFrom: "쿠키 가져오기…",
    newProfile: "새 프로필…",
    clear: "쿠키 지우기",
    remove: "프로필 지우기",
    rename: "이름 바꾸기…",
    name: "프로필 이름",
    create: "만들기",
    save: "저장",
    cancel: "취소",
    importTitle: "{name}에 쿠키 가져오기",
    importBody: "다른 브라우저에 있는 사이트 쿠키를 복사. 미리보기와 화면 캡처가 로그인된 상태로 시작",
    importConsent: "이 사이트와 하위 도메인 쿠키만 복사. 브라우저 쿠키 키를 열기 전에 macOS가 허락을 물음",
    site: "사이트",
    from: "가져올 곳",
    noBrowsers: "이 Mac에서 Chrome, Arc, Brave, Edge, Safari 쿠키를 찾지 못함",
    copy: "쿠키 복사",
    copying: "복사하는 중…",
    imported: "{name}에 쿠키 {n}개 복사함",
    loading: "불러오는 중…",
    close: "닫기",
    browserProfile: "브라우저 프로필",
  },
};

type Mode = "menu" | "new" | "rename" | "import" | null;

/** `onSwitch` runs before the preview moves to another profile's address, so it can keep the page. */
export function ProfileMenu({ repo, id, site, onSwitch }: { repo: string; id: FeatureId; site: string; onSwitch: () => void }) {
  const t = useT(text);
  const browser = useBrowser(repo);
  const change = useBrowserChange(repo, id);
  const importing = useImportCookies(repo);
  const [mode, setMode] = useState<Mode>(null);
  const [name, setName] = useState("");
  const [source, setSource] = useState("");
  const [fromProfile, setFromProfile] = useState("");
  const [domain, setDomain] = useState(site);
  const [done, setDone] = useState<string | null>(null);
  const wrap = useRef<HTMLDivElement>(null);
  const v = browser.data;
  const active = v?.profiles.find((p) => p.id === v.active);

  useEffect(() => {
    if (!mode) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setMode(null);
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key === "Escape") setMode(null);
    };
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [mode]);

  const run = (f: () => Promise<BrowserView>, next: Mode = null) => {
    onSwitch();
    change.mutate(f, { onSuccess: () => setMode(next) });
  };
  const openImport = () => {
    setDomain(site);
    setSource(v?.sources[0]?.id ?? "");
    setFromProfile(v?.sources[0]?.profiles[0]?.id ?? "");
    importing.reset();
    setDone(null);
    setMode("import");
  };

  return (
    <div className={styles.wrap} ref={wrap}>
      <Button kind="ghost" aria-haspopup="menu" aria-expanded={mode === "menu"} title={t("profiles")} onClick={() => setMode(mode ? null : "menu")}>
        <span className={styles.profileName}>{active ? t("profile", { name: active.name }) : t("loading")}</span>
        <Icon name="down" size={12} />
      </Button>
      {mode === "menu" && v && (
        <div className={styles.menu} role="menu" aria-label={t("profiles")}>
          {v.profiles.map((p) => (
            <button key={p.id} type="button" role="menuitemradio" aria-checked={p.id === v.active} className={styles.item} onClick={() => run(() => call("browser.select", { repo, profile: p.id }))}>
              <span className={styles.check}>{p.id === v.active && <Icon name="check" size={12} />}</span>
              <span className={styles.itemText}>
                <span>{p.name}</span>
                <span className={styles.itemMeta}>{p.guest ? t("guestNote") : p.cookies ? t("cookies", { n: p.cookies }) : t("noCookies")}</span>
              </span>
            </button>
          ))}
          <span className={styles.sep} />
          <button type="button" role="menuitem" className={styles.item} disabled={!active || active.guest} onClick={openImport}>
            <span className={styles.check} />
            {t("importFrom")}
          </button>
          <button type="button" role="menuitem" className={styles.item} onClick={() => (setName(""), setMode("new"))}>
            <span className={styles.check} />
            {t("newProfile")}
          </button>
          {active && !["default", "guest"].includes(active.id) && (
            <button type="button" role="menuitem" className={styles.item} onClick={() => (setName(active.name), setMode("rename"))}>
              <span className={styles.check} />
              {t("rename")}
            </button>
          )}
          {active && active.cookies > 0 && (
            <button type="button" role="menuitem" className={styles.item} onClick={() => run(() => call("browser.clear", { repo, profile: active.id }))}>
              <span className={styles.check} />
              {t("clear")}
            </button>
          )}
          {active && !["default", "guest"].includes(active.id) && (
            <button type="button" role="menuitem" className={`${styles.item} ${styles.danger}`} onClick={() => run(() => call("browser.remove", { repo, profile: active.id }))}>
              <span className={styles.check} />
              {t("remove")}
            </button>
          )}
          {change.error && <span className={styles.menuError}>{change.error.message}</span>}
        </div>
      )}
      {(mode === "new" || mode === "rename") && (
        <form
          className={styles.card}
          onSubmit={(e) => {
            e.preventDefault();
            if (mode === "new") run(() => call("browser.add", { repo, name }));
            else if (active) run(() => call("browser.rename", { repo, profile: active.id, name }));
          }}
        >
          <input className={styles.input} autoFocus value={name} onChange={(e) => setName(e.target.value)} placeholder="Admin · mina@shop" aria-label={t("name")} />
          {change.error && <span className={styles.menuError}>{change.error.message}</span>}
          <span className={styles.cardActions}>
            <Button type="button" kind="ghost" onClick={() => setMode(null)}>
              {t("cancel")}
            </Button>
            <Button type="submit" kind="primary" disabled={!name.trim() || change.isPending}>
              {mode === "new" ? t("create") : t("save")}
            </Button>
          </span>
        </form>
      )}
      {mode === "import" && v && active && (
        <form
          className={`${styles.card} ${styles.importCard}`}
          onSubmit={(e) => {
            e.preventDefault();
            importing.mutate({ profile: active.id, source, domain, ...(fromProfile ? { from_profile: fromProfile } : {}) }, { onSuccess: (n) => setDone(t("imported", { n, name: active.name })) });
          }}
        >
          <strong className={styles.cardTitle}>{t("importTitle", { name: active.name })}</strong>
          <span className={styles.itemMeta}>{t("importBody")}</span>
          {v.sources.length === 0 ? (
            <span className={styles.itemMeta}>{t("noBrowsers")}</span>
          ) : (
            <>
              <label className={styles.field}>
                <span>{t("from")}</span>
                <select
                  className={styles.input}
                  value={source}
                  onChange={(e) => {
                    setSource(e.target.value);
                    setFromProfile(v.sources.find((s) => s.id === e.target.value)?.profiles[0]?.id ?? "");
                  }}
                >
                  {v.sources.map((s) => (
                    <option key={s.id} value={s.id}>
                      {s.label}
                    </option>
                  ))}
                </select>
              </label>
              {(v.sources.find((s) => s.id === source)?.profiles.length ?? 0) > 1 && (
                <label className={styles.field}>
                  <span>{t("browserProfile")}</span>
                  <select className={styles.input} value={fromProfile} onChange={(e) => setFromProfile(e.target.value)}>
                    {v.sources
                      .find((s) => s.id === source)
                      ?.profiles.map((p) => (
                        <option key={p.id} value={p.id}>
                          {p.name}
                        </option>
                      ))}
                  </select>
                </label>
              )}
              <label className={styles.field}>
                <span>{t("site")}</span>
                <input className={styles.input} value={domain} onChange={(e) => setDomain(e.target.value)} spellCheck={false} placeholder="localhost" />
              </label>
              <span className={styles.consent}>
                <Icon name="lock" size={12} />
                {t("importConsent")}
              </span>
            </>
          )}
          {importing.error && <Notice onDismiss={() => importing.reset()}>{importing.error.message}</Notice>}
          {done && <Notice tone="info">{done}</Notice>}
          <span className={styles.cardActions}>
            <Button type="button" kind="ghost" onClick={() => setMode(null)}>
              {done ? t("close") : t("cancel")}
            </Button>
            {v.sources.length > 0 && !done && (
              <Button type="submit" kind="primary" disabled={!domain.trim() || !source || importing.isPending}>
                {importing.isPending ? t("copying") : t("copy")}
              </Button>
            )}
          </span>
        </form>
      )}
    </div>
  );
}
