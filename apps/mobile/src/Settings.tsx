import type { DeviceView } from "@threadline/api-client";
import { useEffect, useState } from "react";
import { pushState, turnOffPush, turnOnPush, unpair, type PushState } from "./api";
import { ago, useT, type Dict } from "./i18n";
import ui from "./ui.module.css";

const text: Dict<
  | "title" | "phone" | "mac" | "paired" | "notify" | "notifyOn" | "notifyOff" | "turnOn" | "turnOff" | "install" | "denied" | "unsupported"
  | "failed" | "unpair" | "unpairMeta" | "confirm" | "cancel" | "checking"
> = {
  en: {
    title: "Settings",
    phone: "This phone",
    mac: "Mac",
    paired: "Paired {when}",
    notify: "Notifications",
    notifyOn: "You’ll hear when an agent finishes or needs you.",
    notifyOff: "Get a notification when an agent finishes or needs you.",
    turnOn: "Turn on",
    turnOff: "Turn off",
    install: "On iPhone, add Threadline to the Home Screen first: Share → Add to Home Screen.",
    denied: "Notifications are blocked. Allow them for this site in the phone’s settings.",
    unsupported: "This browser can’t show notifications.",
    failed: "Couldn’t turn on notifications.",
    unpair: "Unpair this phone",
    unpairMeta: "You’ll need a new code from the Mac to connect again.",
    confirm: "Unpair",
    cancel: "Cancel",
    checking: "Checking…",
  },
  ko: {
    title: "설정",
    phone: "이 휴대폰",
    mac: "Mac",
    paired: "{when} 연결",
    notify: "알림",
    notifyOn: "에이전트가 끝내거나 확인이 필요할 때 알림",
    notifyOff: "에이전트가 끝내거나 확인이 필요할 때 알림 받기",
    turnOn: "켜기",
    turnOff: "끄기",
    install: "iPhone은 먼저 홈 화면에 추가: 공유 → 홈 화면에 추가",
    denied: "알림이 차단됨. 휴대폰 설정에서 이 사이트 알림 허용",
    unsupported: "이 브라우저는 알림 미지원",
    failed: "알림을 켜지 못했어요.",
    unpair: "이 휴대폰 연결 해제",
    unpairMeta: "다시 연결하려면 Mac에서 새 코드 필요",
    confirm: "연결 해제",
    cancel: "취소",
    checking: "확인 중…",
  },
};

export function Settings({ mac, onUnpaired }: { mac: { device: DeviceView; mac: string } | undefined; onUnpaired: () => void }) {
  const t = useT(text);
  const [push, setPush] = useState<PushState | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState(false);
  const [confirming, setConfirming] = useState(false);

  useEffect(() => {
    void pushState().then(setPush);
  }, []);

  const toggle = async () => {
    setBusy(true);
    setError(false);
    try {
      setPush(push === "on" ? await turnOffPush() : await turnOnPush());
    } catch {
      setError(true);
    }
    setBusy(false);
  };

  const meta = push === "install" ? t("install") : push === "denied" ? t("denied") : push === "unsupported" ? t("unsupported") : push === "on" ? t("notifyOn") : t("notifyOff");
  return (
    <>
      <div className={ui.head}>
        <h1 className={ui.title}>{t("title")}</h1>
      </div>
      <h2 className={ui.section}>{t("phone")}</h2>
      <ul className={ui.list}>
        <li className={ui.row}>
          <span className={ui.rowText}>
            <span className={ui.rowTitle}>{mac?.device.name ?? "…"}</span>
            {mac && <span className={ui.rowMeta}>{t("paired", { when: ago(mac.device.paired_ms) })}</span>}
          </span>
        </li>
        {mac?.mac && (
          <li className={ui.row}>
            <span className={ui.rowText}>
              <span className={ui.rowMeta}>{t("mac")}</span>
              <span className={ui.rowTitle}>{mac.mac}</span>
            </span>
          </li>
        )}
        <li className={ui.row}>
          <span className={ui.rowText}>
            <span className={ui.rowTitle}>{t("notify")}</span>
            <span className={error ? `${ui.rowMetaWrap} ${ui.bad}` : ui.rowMetaWrap}>{push === null ? t("checking") : error ? t("failed") : meta}</span>
          </span>
          {(push === "on" || push === "off") && (
            <button className={`${push === "on" ? ui.secondary : ui.primary} ${ui.rowButton}`} disabled={busy} onClick={() => void toggle()}>
              {push === "on" ? t("turnOff") : t("turnOn")}
            </button>
          )}
        </li>
        <li className={ui.row}>
          <span className={ui.rowText}>
            <span className={ui.rowTitle}>{t("unpair")}</span>
            <span className={ui.rowMetaWrap}>{t("unpairMeta")}</span>
          </span>
          {!confirming && (
            <button className={`${ui.danger} ${ui.rowButton}`} onClick={() => setConfirming(true)}>
              {t("confirm")}
            </button>
          )}
        </li>
      </ul>
      {confirming && (
        <div className={ui.scrim} onClick={() => setConfirming(false)}>
          <div className={ui.sheet} onClick={(e) => e.stopPropagation()}>
            <h2 className={ui.sheetTitle}>{t("unpair")}</h2>
            <span className={ui.rowMetaWrap}>{t("unpairMeta")}</span>
            <span className={ui.actions}>
              <button className={ui.secondary} onClick={() => setConfirming(false)}>
                {t("cancel")}
              </button>
              <button
                className={ui.danger}
                onClick={() => {
                  void unpair().then(onUnpaired);
                }}
              >
                {t("confirm")}
              </button>
            </span>
          </div>
        </div>
      )}
    </>
  );
}
