import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type TestAccountPick } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState, type FormEvent } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./TestAccount.module.css";

const text: Dict<"id" | "password" | "save" | "saveAndGo" | "found" | "use" | "useAndGo" | "inUse" | "inUseFile" | "forget" | "kept"> = {
  en: {
    id: "Test account ID",
    password: "Password",
    save: "Save",
    saveAndGo: "Save and sign in",
    found: "Found a test account in",
    use: "Use it",
    useAndGo: "Sign in with it",
    inUse: "In use:",
    inUseFile: "from {file}",
    forget: "Forget it",
    kept: "Kept in this Mac’s keychain. Threadline fills it in only on this app’s own sign-in page.",
  },
  ko: {
    id: "테스트 계정 아이디",
    password: "비밀번호",
    save: "저장",
    saveAndGo: "저장하고 로그인",
    found: "테스트 계정을 찾았어요:",
    use: "이 계정 쓰기",
    useAndGo: "이 계정으로 로그인",
    inUse: "쓰고 있는 계정:",
    inUseFile: "{file}에서 읽음",
    forget: "지우기",
    kept: "이 맥의 키체인에 저장하고, 이 앱의 로그인 화면에만 넣어요.",
  },
};

export function useTestAccount(repo: string) {
  return useQuery({ queryKey: keys.testAccount(repo), queryFn: () => call("map.test_account", { repo }) });
}

/** The account Threadline signs in to the repository's web app with. `onSaved` makes the buttons sign in right away. */
export function TestAccountForm({ repo, onSaved }: { repo: string; onSaved?: () => void }) {
  const t = useT(text);
  const client = useQueryClient();
  const view = useTestAccount(repo);
  const [id, setId] = useState("");
  const [password, setPassword] = useState("");
  const set = useMutation({
    mutationFn: (account: TestAccountPick | null) => call("map.set_test_account", { repo, account }),
    onSuccess: (v, account) => {
      client.setQueryData(keys.testAccount(repo), v);
      setPassword("");
      if (account) onSaved?.();
    },
  });
  const v = view.data;
  if (!v) return view.error ? <Notice>{view.error.message}</Notice> : null;
  const submit = (e: FormEvent) => {
    e.preventDefault();
    set.mutate({ kind: "typed", id, password });
  };
  const offered = v.found && v.file === null ? v.found : null;
  return (
    <div className={styles.box}>
      {v.id !== null && (
        <div className={styles.line}>
          <span>
            {t("inUse")} <code>{v.id}</code>
            {v.file && <> · {t("inUseFile", { file: v.file })}</>}
          </span>
          <Button kind="ghost" disabled={set.isPending} onClick={() => set.mutate(null)}>
            {t("forget")}
          </Button>
        </div>
      )}
      {offered && (
        <div className={styles.line}>
          <span>
            {t("found")} <code>{offered.id}</code> (<code>{offered.file}</code>)
          </span>
          <Button kind={onSaved ? "primary" : "secondary"} disabled={set.isPending} onClick={() => set.mutate({ kind: "found" })}>
            {t(onSaved ? "useAndGo" : "use")}
          </Button>
        </div>
      )}
      <form className={styles.form} onSubmit={submit}>
        <label className={styles.field}>
          {t("id")}
          <input className={styles.input} value={id} onChange={(e) => setId(e.target.value)} autoComplete="off" autoCapitalize="off" spellCheck={false} />
        </label>
        <label className={styles.field}>
          {t("password")}
          <input className={styles.input} type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="off" />
        </label>
        <Button type="submit" kind="secondary" disabled={!id.trim() || !password || set.isPending}>
          {t(onSaved ? "saveAndGo" : "save")}
        </Button>
      </form>
      <span className={styles.line}>{t("kept")}</span>
      {set.error && <Notice onDismiss={() => set.reset()}>{set.error.message}</Notice>}
    </div>
  );
}
