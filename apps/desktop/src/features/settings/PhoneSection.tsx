import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type CompanionView, type DeviceView, type PairCode } from "@threadline/api-client";
import { Badge, Button } from "@threadline/ui";
import { useEffect, useState } from "react";
import { companionPrefs } from "../../shared/companionSync";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { ago } from "../../shared/time";
import { Toggle } from "./Toggle";
import styles from "./Phone.module.css";
import base from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const text: Dict<
  | "title" | "companion" | "companionMeta" | "starting" | "address" | "addressMeta" | "pair" | "newCode" | "hide" | "trustTitle" | "trustMeta"
  | "pairTitle" | "pairMeta" | "code" | "expires" | "expired" | "fingerprint" | "devices" | "noDevices" | "paired" | "seen" | "push" | "testPush"
  | "pushSent" | "unpair" | "tunnel" | "tunnelMeta" | "tailnet" | "tailnetMeta" | "noTailnet" | "copy" | "copied" | "loadFailed" | "retry"
  | "trustAlt" | "pairAlt" | "noAddress"
> = {
  en: {
    title: "Phone",
    companion: "Phone companion",
    companionMeta: "Read and answer features from your phone on the same Wi-Fi.",
    starting: "Starting…",
    address: "Reach this Mac at",
    addressMeta: "Pick the address your phone can reach.",
    pair: "Pair a phone",
    newCode: "New code",
    hide: "Done",
    trustTitle: "1 · Trust this Mac",
    trustMeta: "Once per phone. Scan, install the certificate, then turn it on in Certificate Trust Settings.",
    pairTitle: "2 · Open and pair",
    pairMeta: "Scan with the phone’s camera, or type the code in the app.",
    code: "Code",
    expires: "Works once, for {time}",
    expired: "This code expired.",
    fingerprint: "Certificate SHA-256",
    devices: "Paired phones",
    noDevices: "No phone paired yet.",
    paired: "Paired {when}",
    seen: "Seen {when}",
    push: "Notifications on",
    testPush: "Test notification",
    pushSent: "Sent to {name}.",
    unpair: "Unpair",
    tunnel: "Through Tailscale",
    tunnelMeta: "Phones on your tailnet can connect from anywhere. Off keeps it to this network.",
    tailnet: "On your tailnet as {name}",
    tailnetMeta: "For a certificate the phone already trusts, run this once:",
    noTailnet: "Tailscale isn’t running on this Mac.",
    copy: "Copy",
    copied: "Copied",
    loadFailed: "Couldn’t load the phone settings.",
    retry: "Try again",
    trustAlt: "QR code for the certificate page",
    pairAlt: "QR code to pair",
    noAddress: "No local network found. Connect to Wi-Fi first.",
  },
  ko: {
    title: "휴대폰",
    companion: "휴대폰 연결",
    companionMeta: "같은 Wi-Fi의 휴대폰에서 기능 확인과 답변",
    starting: "시작 중…",
    address: "이 Mac 주소",
    addressMeta: "휴대폰이 닿는 주소 선택",
    pair: "휴대폰 연결하기",
    newCode: "새 코드",
    hide: "닫기",
    trustTitle: "1 · 이 Mac 신뢰",
    trustMeta: "휴대폰마다 한 번. 스캔 후 인증서 설치, 인증서 신뢰 설정에서 켜기",
    pairTitle: "2 · 열고 연결",
    pairMeta: "카메라로 스캔하거나 앱에 코드 입력",
    code: "코드",
    expires: "한 번만, {time} 동안 유효",
    expired: "코드 만료",
    fingerprint: "인증서 SHA-256",
    devices: "연결된 휴대폰",
    noDevices: "연결된 휴대폰이 없어요.",
    paired: "{when} 연결",
    seen: "{when} 접속",
    push: "알림 켜짐",
    testPush: "테스트 알림",
    pushSent: "{name}에 보냄",
    unpair: "연결 해제",
    tunnel: "Tailscale로 연결",
    tunnelMeta: "tailnet의 휴대폰은 어디서든 연결. 끄면 이 네트워크만",
    tailnet: "tailnet 이름 {name}",
    tailnetMeta: "휴대폰이 이미 신뢰하는 인증서를 쓰려면 한 번 실행:",
    noTailnet: "이 Mac에서 Tailscale 꺼짐",
    copy: "복사",
    copied: "복사함",
    loadFailed: "휴대폰 설정을 불러오지 못했어요.",
    retry: "다시 시도",
    trustAlt: "인증서 페이지 QR 코드",
    pairAlt: "연결 QR 코드",
    noAddress: "로컬 네트워크 없음. 먼저 Wi-Fi에 연결해 주세요.",
  },
};

const KEY = ["companion"] as const;

function svgSrc(svg: string): string {
  return `data:image/svg+xml;utf8,${encodeURIComponent(svg)}`;
}

function left(ms: number): string {
  const s = Math.max(0, Math.round(ms / 1000));
  return `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}`;
}

export function PhoneSection() {
  const t = useT(text);
  const client = useQueryClient();
  const [code, setCode] = useState<PairCode | null>(null);
  const view = useQuery({ queryKey: KEY, queryFn: () => call("companion.get"), refetchInterval: code ? 2_000 : 10_000 });
  const put = (v: CompanionView) => client.setQueryData(KEY, v);
  const set = useMutation({ mutationFn: (p: { enabled?: boolean; tunnel?: boolean }) => call("companion.set", { ...companionPrefs(), ...p }), onSuccess: put });
  const revoke = useMutation({ mutationFn: (device: string) => call("companion.revoke", { device }), onSuccess: put });
  const [sentTo, setSentTo] = useState<string | null>(null);
  const test = useMutation({ mutationFn: (d: DeviceView) => call("companion.test_push", { device: d.id }).then(() => d.name), onSuccess: setSentTo });
  const [host, setHost] = useState<string | null>(null);
  const pair = useMutation({ mutationFn: (h: string) => call("companion.pair", { host: h }), onSuccess: setCode });
  const [now, setNow] = useState(() => Date.now());
  const [copied, setCopied] = useState(false);

  useEffect(() => {
    if (!code) return;
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [code]);

  const paired = view.data?.devices.length ?? 0;
  const [pairedAtCode, setPairedAtCode] = useState(0);
  if (code && paired > pairedAtCode) {
    setCode(null);
  }
  if (!code && pairedAtCode !== paired) {
    setPairedAtCode(paired);
  }

  if (view.isError) {
    return (
      <section className={base.section}>
        <SectionTitle>{t("title")}</SectionTitle>
        <div className={base.card}>
          <div className={base.row}>
            <span className={`${base.rowTitle} ${base.rowBad}`}>{t("loadFailed")}</span>
            <Button onClick={() => void view.refetch()}>{t("retry")}</Button>
          </div>
        </div>
      </section>
    );
  }

  const v = view.data;
  const on = v?.prefs.enabled ?? false;
  const addresses = v?.addresses ?? [];
  const chosen = host && addresses.some((a) => a.host === host) ? host : (addresses[0]?.host ?? null);
  const expired = code ? now > code.expires_ms : false;
  const error = v?.error ?? (set.error ?? pair.error ?? revoke.error ?? test.error)?.message ?? null;

  return (
    <section className={base.section}>
      <SectionTitle>{t("title")}</SectionTitle>
      {error && (
        <Notice
          onDismiss={() => {
            set.reset();
            pair.reset();
            revoke.reset();
            test.reset();
          }}
        >
          {error}
        </Notice>
      )}
      {sentTo && (
        <Notice tone="info" onDismiss={() => setSentTo(null)}>
          {t("pushSent", { name: sentTo })}
        </Notice>
      )}
      <div className={base.card}>
        <div className={base.row}>
          <span className={base.rowText}>
            <span className={base.rowTitle}>{t("companion")}</span>
            <span className={base.rowMetaWrap}>{on && !v?.running && !v?.error ? t("starting") : t("companionMeta")}</span>
          </span>
          <Toggle on={on} disabled={!v || set.isPending} onChange={(enabled) => set.mutate({ enabled })} label={t("companion")} />
        </div>
        {on && v?.running && (
          <>
            <div className={base.row}>
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("address")}</span>
                <span className={base.rowMetaWrap}>{addresses.length === 0 ? t("noAddress") : t("addressMeta")}</span>
              </span>
              {addresses.length > 0 && (
                <select className={base.select} aria-label={t("address")} value={chosen ?? ""} onChange={(e) => setHost(e.target.value)}>
                  {addresses.map((a) => (
                    <option key={a.host} value={a.host}>
                      {a.kind === "tailscale" ? `${a.host} · Tailscale` : a.host}
                    </option>
                  ))}
                </select>
              )}
              <Button kind="primary" disabled={!chosen || pair.isPending} onClick={() => chosen && pair.mutate(chosen)}>
                {code ? t("newCode") : t("pair")}
              </Button>
            </div>
            {code && (
              <div className={styles.pairing}>
                {code.setup_url && (
                  <div className={styles.step}>
                    <img className={styles.qr} src={svgSrc(code.setup_qr_svg)} alt={t("trustAlt")} />
                    <span className={styles.stepTitle}>{t("trustTitle")}</span>
                    <span className={styles.stepMeta}>{t("trustMeta")}</span>
                    <code className={styles.url}>{code.setup_url}</code>
                  </div>
                )}
                <div className={styles.step}>
                  <img className={expired ? styles.qrExpired : styles.qr} src={svgSrc(code.qr_svg)} alt={t("pairAlt")} />
                  <span className={styles.stepTitle}>{t("pairTitle")}</span>
                  <span className={styles.stepMeta}>{t("pairMeta")}</span>
                  <span className={styles.code} aria-label={t("code")}>
                    {code.code}
                  </span>
                  <span className={expired ? styles.expired : styles.stepMeta}>{expired ? t("expired") : t("expires", { time: left(code.expires_ms - now) })}</span>
                </div>
                <div className={styles.pairFoot}>
                  <span className={styles.fingerprint}>
                    {t("fingerprint")} · <code>{v.fingerprint}</code>
                  </span>
                  <Button kind="ghost" onClick={() => setCode(null)}>
                    {t("hide")}
                  </Button>
                </div>
              </div>
            )}
          </>
        )}
        {on && (
          <div className={base.row}>
            <span className={base.rowText}>
              <span className={base.rowTitle}>{t("tunnel")}</span>
              <span className={base.rowMetaWrap}>{t("tunnelMeta")}</span>
            </span>
            <Toggle on={v?.prefs.tunnel ?? false} disabled={set.isPending} onChange={(tunnel) => set.mutate({ tunnel })} label={t("tunnel")} />
          </div>
        )}
        {on && v?.prefs.tunnel && (
          <div className={base.row}>
            {v.tailnet ? (
              <span className={base.rowText}>
                <span className={base.rowTitle}>{t("tailnet", { name: v.tailnet.name })}</span>
                <span className={base.rowMetaWrap}>{t("tailnetMeta")}</span>
                <span className={styles.command}>
                  <code>{v.tailnet.serve}</code>
                  <button
                    className={base.textLink}
                    onClick={() => {
                      void navigator.clipboard.writeText(v.tailnet?.serve ?? "").then(() => setCopied(true));
                    }}
                  >
                    {copied ? t("copied") : t("copy")}
                  </button>
                </span>
              </span>
            ) : (
              <span className={base.rowMetaWrap}>{t("noTailnet")}</span>
            )}
          </div>
        )}
      </div>
      {on && (
        <>
          <h3 className={base.subTitle}>{t("devices")}</h3>
          <div className={base.card}>
            {v?.devices.length === 0 && <p className={base.none}>{t("noDevices")}</p>}
            {v?.devices.map((d) => (
              <div key={d.id} className={base.row}>
                <span className={base.rowText}>
                  <span className={base.rowTitle}>{d.name}</span>
                  <span className={base.rowMeta}>
                    {t("paired", { when: ago(d.paired_ms, now) })} · {t("seen", { when: ago(d.seen_ms, now) })}
                  </span>
                </span>
                {d.push && <Badge tone="ok">{t("push")}</Badge>}
                {d.push && (
                  <Button kind="ghost" disabled={test.isPending} onClick={() => test.mutate(d)}>
                    {t("testPush")}
                  </Button>
                )}
                <Button kind="danger" disabled={revoke.isPending} onClick={() => revoke.mutate(d.id)}>
                  {t("unpair")}
                </Button>
              </div>
            ))}
          </div>
        </>
      )}
    </section>
  );
}
