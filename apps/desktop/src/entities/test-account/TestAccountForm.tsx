import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { call, type TestAccountPick } from "@threadline/api-client";
import { Button } from "@threadline/ui";
import { useState, type FormEvent, type ReactNode } from "react";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import styles from "./TestAccount.module.css";

const text: Dict<"id" | "password" | "save" | "saveAndGo" | "found" | "use" | "useAndGo" | "account" | "again" | "other" | "forget" | "kept"> = {
  en: {
    id: "Test account ID",
    password: "Password",
    save: "Save",
    saveAndGo: "Save and sign in",
    found: "Test account found",
    use: "Use it",
    useAndGo: "Sign in with this account",
    account: "Test account",
    again: "Try again",
    other: "Use another account",
    forget: "Forget it",
    kept: "Kept in this Mac’s keychain and filled in only on this app’s own sign-in page.",
  },
  ko: {
    id: "테스트 계정 아이디",
    password: "비밀번호",
    save: "저장",
    saveAndGo: "저장하고 로그인",
    found: "찾은 테스트 계정",
    use: "이 계정 쓰기",
    useAndGo: "이 계정으로 로그인",
    account: "테스트 계정",
    again: "다시 시도",
    other: "다른 계정 쓰기",
    forget: "지우기",
    kept: "이 맥의 키체인에 저장하고, 이 앱의 로그인 화면에만 넣어요.",
  },
};

function useTestAccount(repo: string, onSaved?: () => void) {
  const client = useQueryClient();
  const view = useQuery({ queryKey: keys.testAccount(repo), queryFn: () => call("map.test_account", { repo }) });
  const set = useMutation({
    mutationFn: (account: TestAccountPick | null) => call("map.set_test_account", { repo, account }),
    onSuccess: (v, account) => {
      client.setQueryData(keys.testAccount(repo), v);
      if (account) onSaved?.();
    },
  });
  return { view, set, error: view.error ? <Notice>{view.error.message}</Notice> : set.error ? <Notice onDismiss={() => set.reset()}>{set.error.message}</Notice> : null };
}

function Account({ label, id, file }: { label: string; id: string; file: string | null }) {
  return (
    <span className={styles.line}>
      {label} <code>{id}</code>
      {file && <code>{file}</code>}
    </span>
  );
}

function Fields({ action, busy, onSubmit }: { action: string; busy: boolean; onSubmit: (id: string, password: string) => void }) {
  const t = useT(text);
  const [id, setId] = useState("");
  const [password, setPassword] = useState("");
  const submit = (e: FormEvent) => {
    e.preventDefault();
    onSubmit(id, password);
    setPassword("");
  };
  return (
    <>
      <form className={styles.form} onSubmit={submit}>
        <label className={styles.field}>
          {t("id")}
          <input className={styles.input} value={id} onChange={(e) => setId(e.target.value)} autoComplete="off" autoCapitalize="off" spellCheck={false} />
        </label>
        <label className={styles.field}>
          {t("password")}
          <input className={styles.input} type="password" value={password} onChange={(e) => setPassword(e.target.value)} autoComplete="off" />
        </label>
        <Button type="submit" disabled={!id.trim() || !password || busy}>
          {action}
        </Button>
      </form>
      <span className={styles.note}>{t("kept")}</span>
    </>
  );
}

/** Repository setup's row: the account in use, or a way to give one. */
export function TestAccountForm({ repo }: { repo: string }) {
  const t = useT(text);
  const { view, set, error } = useTestAccount(repo);
  const v = view.data;
  if (!v) return error;
  return (
    <div className={styles.box}>
      {v.id !== null ? (
        <div className={styles.actions}>
          <Account label={t("account")} id={v.id} file={v.file} />
          <Button kind="ghost" disabled={set.isPending} onClick={() => set.mutate(null)}>
            {t("forget")}
          </Button>
        </div>
      ) : (
        <>
          {v.found && (
            <div className={styles.actions}>
              <Account label={t("found")} id={v.found.id} file={v.found.file} />
              <Button disabled={set.isPending} onClick={() => set.mutate({ kind: "found" })}>
                {t("use")}
              </Button>
            </div>
          )}
          <Fields action={t("save")} busy={set.isPending} onSubmit={(id, password) => set.mutate({ kind: "typed", id, password })} />
        </>
      )}
      {error}
    </div>
  );
}

/** Asks for the account where a sign-in is in the way: one button when an account is known, the fields when none is or another is wanted. `children` are the other ways on. */
export function TestAccountPrompt({ repo, onReady, children }: { repo: string; onReady: () => void; children: ReactNode }) {
  const t = useT(text);
  const { view, set, error } = useTestAccount(repo, onReady);
  const [other, setOther] = useState(false);
  const v = view.data;
  if (!v) return error;
  const known = v.id !== null ? { id: v.id, file: v.file } : v.found;
  const typing = other || !known;
  return (
    <div className={styles.prompt}>
      {typing ? (
        <Fields action={t("saveAndGo")} busy={set.isPending} onSubmit={(id, password) => set.mutate({ kind: "typed", id, password })} />
      ) : (
        <Account label={t(v.id !== null ? "account" : "found")} id={known.id} file={known.file} />
      )}
      <div className={styles.actions}>
        {!typing && (
          <>
            <Button kind="primary" disabled={set.isPending} onClick={() => (v.id !== null ? onReady() : set.mutate({ kind: "found" }))}>
              {t(v.id !== null ? "again" : "useAndGo")}
            </Button>
            <Button onClick={() => setOther(true)}>{t("other")}</Button>
          </>
        )}
        {children}
      </div>
      {error}
    </div>
  );
}
