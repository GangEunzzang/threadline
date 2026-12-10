import { useEffect, useRef, useState } from "react";
import { pair } from "./api";
import { useT, type Dict } from "./i18n";
import styles from "./Pair.module.css";
import ui from "./ui.module.css";

const text: Dict<"title" | "intro" | "code" | "pair" | "pairing" | "wrong" | "expired" | "network" | "where"> = {
  en: {
    title: "Pair with your Mac",
    intro: "Enter the code from Threadline on your Mac.",
    code: "Pairing code",
    pair: "Pair",
    pairing: "Pairing…",
    wrong: "That code doesn’t match. Check it and try again.",
    expired: "That code expired. Make a new one on your Mac.",
    network: "Can’t reach your Mac. Check that both are on the same network.",
    where: "On the Mac: Settings → Phone → Pair a phone.",
  },
  ko: {
    title: "Mac과 연결",
    intro: "Mac의 Threadline에 나온 코드 입력",
    code: "연결 코드",
    pair: "연결",
    pairing: "연결 중…",
    wrong: "코드가 맞지 않아요. 확인 후 다시 입력해 주세요.",
    expired: "코드가 만료됐어요. Mac에서 새 코드를 만들어 주세요.",
    network: "Mac에 연결할 수 없어요. 같은 네트워크인지 확인해 주세요.",
    where: "Mac: 설정 → 휴대폰 → 휴대폰 연결하기",
  },
};

export function Pair({ initial, onPaired }: { initial: string | null; onPaired: () => void }) {
  const t = useT(text);
  const [code, setCode] = useState(initial ?? "");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<"wrong" | "expired" | "network" | null>(null);
  const tried = useRef(false);

  const submit = async (value: string) => {
    setBusy(true);
    setError(null);
    const result = await pair(value);
    setBusy(false);
    if (result.ok) onPaired();
    else setError(result.error === "expired_code" ? "expired" : result.error === "network" ? "network" : "wrong");
  };

  useEffect(() => {
    if (initial && !tried.current) {
      tried.current = true;
      void submit(initial);
    }
  });

  return (
    <div className={styles.page}>
      <img className={styles.logo} src="/icon-192.png" alt="" />
      <h1 className={styles.title}>{t("title")}</h1>
      <p className={styles.intro}>{t("intro")}</p>
      <form
        className={styles.form}
        onSubmit={(e) => {
          e.preventDefault();
          if (code.trim()) void submit(code);
        }}
      >
        <label className={styles.label} htmlFor="code">
          {t("code")}
        </label>
        <input
          id="code"
          className={`${ui.input} ${styles.code}`}
          value={code}
          onChange={(e) => setCode(e.target.value.toUpperCase())}
          autoCapitalize="characters"
          autoComplete="one-time-code"
          autoCorrect="off"
          spellCheck={false}
          placeholder="ABCD-EFGH"
          maxLength={12}
        />
        {error && (
          <p className={styles.error} role="alert">
            {t(error)}
          </p>
        )}
        <button className={ui.primary} type="submit" disabled={busy || !code.trim()}>
          {busy ? t("pairing") : t("pair")}
        </button>
      </form>
      <p className={styles.where}>{t("where")}</p>
    </div>
  );
}
