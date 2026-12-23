import { useQuery } from "@tanstack/react-query";
import { call, type AndroidDevice, type MobilePlatform } from "@threadline/api-client";
import { Badge } from "@threadline/ui";
import { BlockerCards } from "../../entities/blocker";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { Coded } from "./Coded";
import styles from "./DevicePlatform.module.css";

type Key =
  | "body" | "label" | "auto" | "ios" | "android" | "autoNote" | "iosNote" | "looking" | "sdk" | "devices" | "none" | "drives" | "headless"
  | "ready" | "booting" | "offline" | "emulator" | "phone" | "avds";

const text: Dict<Key> = {
  en: {
    body: "The device map runs drive. Its screen shows in the run panel, and the journey command gets it as `ANDROID_SERIAL` on Android.",
    label: "Device for map runs",
    auto: "Journey command decides",
    ios: "iOS Simulator",
    android: "Android",
    autoNote: "Each journey command picks its own device.",
    iosNote: "Runs drive the booted simulator through idb.",
    looking: "Looking for the Android SDK…",
    sdk: "SDK",
    devices: "Devices",
    avds: "Virtual devices",
    none: "None yet",
    drives: "Runs drive {serial}.",
    headless: "Emulators Threadline starts have no window; their screen shows in the run panel.",
    ready: "Ready",
    booting: "Starting",
    offline: "Not ready",
    emulator: "emulator",
    phone: "phone",
  },
  ko: {
    body: "지도 실행이 다루는 기기. 화면은 실행 패널에 보이고, Android에서는 사용 흐름 명령에 `ANDROID_SERIAL`로 전달.",
    label: "지도 실행 기기",
    auto: "사용 흐름 명령이 결정",
    ios: "iOS 시뮬레이터",
    android: "Android",
    autoNote: "사용 흐름 명령마다 기기를 직접 고름.",
    iosNote: "켜진 시뮬레이터를 idb로 다룸.",
    looking: "Android SDK 찾는 중…",
    sdk: "SDK",
    devices: "기기",
    avds: "가상 기기",
    none: "아직 없음",
    drives: "{serial}에서 실행.",
    headless: "Threadline이 켜는 에뮬레이터는 창 없이 켜지고 화면은 실행 패널에 보임.",
    ready: "준비됨",
    booting: "켜는 중",
    offline: "준비 안 됨",
    emulator: "에뮬레이터",
    phone: "휴대폰",
  },
};

const CHOICES: { value: MobilePlatform | null; key: Key }[] = [
  { value: null, key: "auto" },
  { value: "ios", key: "ios" },
  { value: "android", key: "android" },
];

function Device({ d }: { d: AndroidDevice }) {
  const t = useT(text);
  const tone = d.state === "device" ? "ok" : d.state === "booting" ? "accent" : "neutral";
  const label = d.state === "device" ? t("ready") : d.state === "booting" ? t("booting") : t("offline");
  return (
    <li className={styles.device}>
      <code className={styles.mono}>{d.serial}</code>
      <span className={styles.kind}>{d.emulator ? t("emulator") : t("phone")}</span>
      <Badge tone={tone}>{label}</Badge>
    </li>
  );
}

function AndroidReady({ repo }: { repo: string }) {
  const t = useT(text);
  const view = useQuery({
    queryKey: ["android", repo],
    queryFn: () => call("setup.android", { repo }),
    refetchInterval: (q) => (q.state.data?.device ? 10_000 : 3000),
  });
  if (view.error) return <Notice>{view.error.message}</Notice>;
  const v = view.data;
  if (!v) return <span className={styles.note}>{t("looking")}</span>;
  return (
    <div className={styles.android}>
      <dl className={styles.facts}>
        <dt>{t("sdk")}</dt>
        <dd>{v.sdk ? <code className={styles.mono} title={v.sdk}>{v.sdk}</code> : t("none")}</dd>
        <dt>{t("avds")}</dt>
        <dd>{v.avds.length ? <code className={styles.mono}>{v.avds.join(", ")}</code> : t("none")}</dd>
        <dt>{t("devices")}</dt>
        <dd>
          {v.devices.length ? (
            <ul className={styles.devices}>
              {v.devices.map((d) => (
                <Device key={d.serial} d={d} />
              ))}
            </ul>
          ) : (
            t("none")
          )}
        </dd>
      </dl>
      {v.next && <BlockerCards repo={repo} probes={[v.next]} onRetry={() => void view.refetch()} />}
      {v.device && !v.next && <span className={styles.ready}>{t("drives", { serial: v.device })}</span>}
      <span className={styles.note}>{t("headless")}</span>
    </div>
  );
}

/** Which device the repository's map runs drive, and for Android what this Mac still needs, as cards that fix it. */
export function DevicePlatform({ repo, value, onChange }: { repo: string; value: MobilePlatform | null; onChange: (v: MobilePlatform | null) => void }) {
  const t = useT(text);
  return (
    <>
      <span><Coded>{t("body")}</Coded></span>
      <span className={styles.segment} role="radiogroup" aria-label={t("label")}>
        {CHOICES.map((c) => (
          <button key={c.key} type="button" role="radio" aria-checked={value === c.value} className={value === c.value ? styles.segOn : styles.seg} onClick={() => onChange(c.value)}>
            {t(c.key)}
          </button>
        ))}
      </span>
      {value === null && <span className={styles.note}>{t("autoNote")}</span>}
      {value === "ios" && <span className={styles.note}>{t("iosNote")}</span>}
      {value === "android" && <AndroidReady repo={repo} />}
    </>
  );
}

