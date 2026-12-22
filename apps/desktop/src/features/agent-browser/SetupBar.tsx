import type { BrowserCmd, BrowserDialog, BrowserDownload, BrowserSetup } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useState, type FormEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./AgentBrowser.module.css";

const text: Dict<
  | "setup" | "profile" | "defaultProfile" | "openIn" | "newProfile" | "profileName" | "create" | "cancel" | "previewCookies" | "previewCookiesHint"
  | "device" | "network" | "offline" | "scheme" | "system" | "light" | "dark" | "motion" | "reduce" | "keychain" | "keychainHint" | "httpAuth"
  | "dialogAsks" | "accept" | "dismiss" | "answer" | "downloads" | "inProgress" | "done" | "canceled" | "closedHint"
> = {
  en: {
    setup: "Browser setup",
    profile: "Profile",
    defaultProfile: "Default (this feature’s own)",
    openIn: "{name} · open in {feature}",
    newProfile: "New profile…",
    profileName: "Profile name",
    create: "Create",
    cancel: "Cancel",
    previewCookies: "Start with the preview’s cookies",
    previewCookiesHint: "New browsers in this repository start signed in like the preview. Only you can turn this on.",
    device: "Device",
    network: "Network",
    offline: "Offline",
    scheme: "Colour scheme",
    system: "System",
    light: "Light",
    dark: "Dark",
    motion: "Reduce motion",
    reduce: "Reduce motion",
    keychain: "In the keychain: {what}",
    keychainHint: "Headers and sign-in for this profile. Values stay in the keychain and never show in logs.",
    httpAuth: "HTTP sign-in",
    dialogAsks: "The page asks",
    accept: "OK",
    dismiss: "Dismiss",
    answer: "Answer",
    downloads: "Downloads",
    inProgress: "Downloading",
    done: "Saved",
    canceled: "Canceled",
    closedHint: "Open a page to change the device and network",
  },
  ko: {
    setup: "브라우저 설정",
    profile: "프로필",
    defaultProfile: "기본 (이 기능 전용)",
    openIn: "{name} · {feature}에서 사용 중",
    newProfile: "새 프로필…",
    profileName: "프로필 이름",
    create: "만들기",
    cancel: "취소",
    previewCookies: "미리보기 쿠키로 시작",
    previewCookiesHint: "이 저장소의 새 브라우저가 미리보기처럼 로그인된 상태로 시작. 나만 켤 수 있음",
    device: "기기",
    network: "네트워크",
    offline: "오프라인",
    scheme: "색 모드",
    system: "시스템",
    light: "라이트",
    dark: "다크",
    motion: "움직임 줄이기",
    reduce: "움직임 줄이기",
    keychain: "키체인 보관: {what}",
    keychainHint: "이 프로필의 헤더와 로그인. 값은 키체인에만 있고 기록에 남지 않음",
    httpAuth: "HTTP 로그인",
    dialogAsks: "페이지 질문",
    accept: "확인",
    dismiss: "닫기",
    answer: "답",
    downloads: "다운로드",
    inProgress: "받는 중",
    done: "저장됨",
    canceled: "취소됨",
    closedHint: "기기와 네트워크는 페이지를 연 뒤 바꿀 수 있음",
  },
};

type Run = (cmd: BrowserCmd, then?: () => void) => void;

const NEW = "\u0000new";

export function SetupBar({ setup, open, busy, run, onPreviewCookies }: { setup: BrowserSetup; open: boolean; busy: boolean; run: Run; onPreviewCookies: (on: boolean) => void }) {
  const t = useT(text);
  const [naming, setNaming] = useState(false);
  const [name, setName] = useState("");
  const create = (e: FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    const wanted = name.trim();
    run({ cmd: "profile", action: "create", name: wanted, from: null }, () => run({ cmd: "profile", action: "use", name: wanted, from: null }));
    setName("");
    setNaming(false);
  };
  const secrets = [...setup.header_names, ...(setup.http_auth ? [t("httpAuth")] : [])];
  const scheme = setup.color_scheme ?? "";
  return (
    <section className={styles.setup} aria-label={t("setup")}>
      <div className={styles.setupRow}>
        <label className={styles.field}>
          <span className={styles.fieldLabel}>{t("profile")}</span>
          {naming ? (
            <form className={styles.inlineForm} onSubmit={create}>
              <input className={styles.smallInput} value={name} autoFocus aria-label={t("profileName")} placeholder="admin" onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === "Escape" && setNaming(false)} />
              <Button type="submit" disabled={busy || !name.trim()}>
                {t("create")}
              </Button>
              <Button kind="ghost" onClick={() => setNaming(false)}>
                {t("cancel")}
              </Button>
            </form>
          ) : (
            <select
              className={styles.select}
              aria-label={t("profile")}
              value={setup.profile}
              disabled={busy}
              onChange={(e) => (e.target.value === NEW ? setNaming(true) : run({ cmd: "profile", action: "use", name: e.target.value, from: null }))}
            >
              {setup.profiles.map((p) => (
                <option key={p.name} value={p.name} disabled={!!p.open_in && p.name !== setup.profile}>
                  {p.open_in ? t("openIn", { name: p.name, feature: p.open_in }) : p.name === "default" ? t("defaultProfile") : p.name}
                </option>
              ))}
              <option value={NEW}>{t("newProfile")}</option>
            </select>
          )}
        </label>
        <label className={styles.field} title={open ? undefined : t("closedHint")}>
          <span className={styles.fieldLabel}>{t("device")}</span>
          <select className={styles.select} aria-label={t("device")} value={setup.device} disabled={!open || busy} onChange={(e) => run({ cmd: "device", name: e.target.value, width: null, height: null, dpr: null, touch: null, user_agent: null })}>
            {!setup.devices.some((d) => d.id === setup.device) && <option value={setup.device}>{setup.device}</option>}
            {setup.devices.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name} · {d.width}×{d.height}
              </option>
            ))}
          </select>
        </label>
        <label className={styles.field} title={open ? undefined : t("closedHint")}>
          <span className={styles.fieldLabel}>{t("scheme")}</span>
          <select className={styles.select} aria-label={t("scheme")} value={scheme} disabled={!open || busy} onChange={(e) => run({ cmd: "media", color_scheme: e.target.value || "none", reduced_motion: null })}>
            <option value="">{t("system")}</option>
            <option value="light">{t("light")}</option>
            <option value="dark">{t("dark")}</option>
          </select>
        </label>
      </div>
      <div className={styles.setupRow}>
        <label className={styles.check} title={t("previewCookiesHint")}>
          <input type="checkbox" checked={setup.preview_cookies} onChange={(e) => onPreviewCookies(e.target.checked)} />
          {t("previewCookies")}
        </label>
        {secrets.length > 0 && (
          <span className={styles.keychain} title={t("keychainHint")}>
            <Icon name="lock" size={12} />
            {t("keychain", { what: secrets.join(", ") })}
          </span>
        )}
        <span className={styles.toggles}>
          <button type="button" className={styles.toggle} aria-pressed={setup.offline} disabled={!open || busy} title={open ? t("offline") : t("closedHint")} onClick={() => run({ cmd: "offline", on: !setup.offline })}>
            <Icon name="cloud" size={14} />
            {t("offline")}
          </button>
          <button
            type="button"
            className={styles.toggle}
            aria-pressed={setup.reduced_motion === "reduce"}
            disabled={!open || busy}
            title={open ? t("motion") : t("closedHint")}
            onClick={() => run({ cmd: "media", color_scheme: null, reduced_motion: setup.reduced_motion === "reduce" ? "none" : "reduce" })}
          >
            {t("reduce")}
          </button>
        </span>
      </div>
    </section>
  );
}

export function DialogCard({ dialog, busy, run }: { dialog: BrowserDialog; busy: boolean; run: Run }) {
  const t = useT(text);
  const [answer, setAnswer] = useState(dialog.default_prompt ?? "");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    run({ cmd: "dialog", accept: true, text: dialog.kind === "prompt" ? answer : null });
  };
  return (
    <form className={styles.dialog} role="alertdialog" aria-label={t("dialogAsks")} onSubmit={submit}>
      <Icon name="info" size={14} />
      <div className={styles.dialogBody}>
        <span className={styles.dialogKind}>
          {t("dialogAsks")} · {dialog.kind}
        </span>
        <span className={styles.dialogText}>{dialog.message}</span>
        {dialog.kind === "prompt" && <input className={styles.smallInput} value={answer} aria-label={t("answer")} onChange={(e) => setAnswer(e.target.value)} />}
      </div>
      <Button kind="ghost" disabled={busy} onClick={() => run({ cmd: "dialog", accept: false, text: null })}>
        {t("dismiss")}
      </Button>
      <Button kind="primary" type="submit" disabled={busy}>
        {t("accept")}
      </Button>
    </form>
  );
}

export function Downloads({ items }: { items: BrowserDownload[] }) {
  const t = useT(text);
  return (
    <section className={styles.activity} aria-label={t("downloads")}>
      <h3 className={styles.sectionTitle}>{t("downloads")}</h3>
      <ol className={styles.rows}>
        {[...items].reverse().map((d, i) => (
          <li key={`${d.path}-${i}`} className={styles.row}>
            <Icon name={d.state === "completed" ? "check" : d.state === "canceled" ? "x" : "down"} size={12} />
            <span className={styles.dlName} title={d.name}>
              {d.name}
            </span>
            <span className={styles.dlPath} title={d.path}>
              {d.path}
            </span>
            <span className={styles.byYou}>{d.state === "completed" ? t("done") : d.state === "canceled" ? t("canceled") : t("inProgress")}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
