import { useQuery } from "@tanstack/react-query";
import { call, type AccountSignIn, type AccountView } from "@threadline/api-client";
import { Badge, Button, Icon } from "@threadline/ui";
import { useEffect, useRef, useState } from "react";
import { AccountMeter, accountName, accountState, accountsOf, moved, SignInSheet, useAccountActions, useAccounts } from "../../entities/account";
import { useT, type Dict, type T } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { keys } from "../../shared/queryKeys";
import { Toggle } from "./Toggle";
import styles from "./Accounts.module.css";
import base from "./Settings.module.css";
import { SectionTitle } from "./SectionTitle";

const AGENTS: [string, string][] = [
  ["claude_code", "Claude Code"],
  ["codex", "Codex"],
];

const text: Dict<
  | "title" | "intro" | "signInTo" | "add" | "addLabel" | "inUse" | "ready" | "limit" | "signInAgain" | "waiting" | "plan" | "notInstalled"
  | "more" | "useDefault" | "moveUp" | "moveDown" | "remove" | "confirmRemove" | "keep" | "openAgain" | "cancel" | "runIt" | "copy" | "copied"
  | "whenLimit" | "switchTitle" | "switchMeta" | "continueTitle" | "continueMeta" | "noteTitle" | "noteMeta" | "loadFailed" | "retry" | "own" | "dragLabel"
> = {
  en: {
    title: "Accounts",
    intro: "Sign in to more than one account per agent. Threadline uses the CLI’s own login and never sees your password.",
    signInTo: "Sign in to an account",
    add: "Add account",
    addLabel: "Add a {agent} account",
    inUse: "In use",
    ready: "Ready",
    limit: "Limit",
    signInAgain: "Sign in again",
    waiting: "Not signed in yet",
    plan: "{plan} plan",
    notInstalled: "Not installed",
    more: "More for {name}",
    useDefault: "Use by default",
    moveUp: "Move up",
    moveDown: "Move down",
    remove: "Remove",
    confirmRemove: "Sign out and remove {name}?",
    keep: "Keep",
    openAgain: "Sign in",
    cancel: "Cancel",
    runIt: "Terminal didn’t open. Run this in a terminal:",
    copy: "Copy",
    copied: "Copied",
    whenLimit: "When an account hits its limit",
    switchTitle: "Switch to the next ready account",
    switchMeta: "Goes down the list above. Drag to change the order.",
    continueTitle: "Continue paused runs after the reset",
    continueMeta: "If no other account is ready, the run waits and picks up by itself.",
    noteTitle: "Tell me when it switches",
    noteMeta: "A quiet note in the chat. No pop-up.",
    loadFailed: "Couldn’t load accounts · {why}",
    retry: "Try again",
    own: "This Mac’s sign-in",
    dragLabel: "Drag to reorder {name}",
  },
  ko: {
    title: "계정",
    intro: "에이전트마다 계정을 여러 개 둘 수 있어요. 로그인은 각 에이전트가 직접 하고, 비밀번호는 Threadline에 남지 않아요.",
    signInTo: "계정 로그인",
    add: "계정 추가",
    addLabel: "{agent} 계정 추가",
    inUse: "사용 중",
    ready: "대기",
    limit: "한도 도달",
    signInAgain: "다시 로그인",
    waiting: "로그인 전",
    plan: "{plan} 요금제",
    notInstalled: "설치 안 됨",
    more: "{name} 더보기",
    useDefault: "기본으로 사용",
    moveUp: "위로",
    moveDown: "아래로",
    remove: "삭제",
    confirmRemove: "{name} 로그아웃 후 삭제",
    keep: "유지",
    openAgain: "로그인",
    cancel: "취소",
    runIt: "터미널을 열지 못했어요. 터미널에서 직접 실행해 주세요.",
    copy: "복사",
    copied: "복사됨",
    whenLimit: "계정이 한도에 도달하면",
    switchTitle: "다음 대기 계정으로 전환",
    switchMeta: "위 목록 순서대로 넘어가요. 끌어서 순서를 바꿀 수 있어요.",
    continueTitle: "초기화 후 멈춘 작업 이어 하기",
    continueMeta: "대기 계정이 없으면 한도가 풀릴 때까지 기다렸다가 다시 시작해요.",
    noteTitle: "전환 시 알림",
    noteMeta: "대화에 짧은 메모만 남기고, 알림 창은 띄우지 않아요.",
    loadFailed: "계정을 불러오지 못했어요. {why}",
    retry: "다시 시도",
    own: "이 Mac의 로그인",
    dragLabel: "{name} 순서 변경",
  },
};

type Text = T<keyof (typeof text)["en"]>;

function Menu({ account, first, last, t, onDone }: { account: AccountView; first: boolean; last: boolean; t: Text; onDone: (action: "default" | "up" | "down" | "remove" | "signIn") => void }) {
  const state = accountState(account);
  return (
    <div className={styles.menu} role="menu">
      {!account.default && !account.pending && (
        <button role="menuitem" className={styles.item} onClick={() => onDone("default")}>
          {t("useDefault")}
        </button>
      )}
      {(state === "signed_out" || state === "pending") && (
        <button role="menuitem" className={styles.item} onClick={() => onDone("signIn")}>
          {state === "pending" ? t("openAgain") : t("signInAgain")}
        </button>
      )}
      {!first && (
        <button role="menuitem" className={styles.item} onClick={() => onDone("up")}>
          {t("moveUp")}
        </button>
      )}
      {!last && (
        <button role="menuitem" className={styles.item} onClick={() => onDone("down")}>
          {t("moveDown")}
        </button>
      )}
      {!account.system && (
        <button role="menuitem" className={`${styles.item} ${styles.itemBad}`} onClick={() => onDone("remove")}>
          {t("remove")}
        </button>
      )}
    </div>
  );
}

function StateBadge({ account, t, onSignIn }: { account: AccountView; t: Text; onSignIn: () => void }) {
  const state = accountState(account);
  if (state === "signed_out")
    return (
      <button className={styles.signIn} onClick={onSignIn}>
        <span className={styles.dotBad} aria-hidden />
        {t("signInAgain")}
      </button>
    );
  if (state === "in_use") return <Badge tone="accent">{t("inUse")}</Badge>;
  if (state === "limit") return <Badge tone="you">{t("limit")}</Badge>;
  return <Badge>{t("ready")}</Badge>;
}

function Row({
  account,
  name,
  first,
  last,
  t,
  signIn,
  onAction,
  drag,
}: {
  account: AccountView;
  name: string;
  first: boolean;
  last: boolean;
  t: Text;
  signIn: AccountSignIn | null;
  onAction: (a: AccountView, action: "default" | "up" | "down" | "remove" | "signIn") => void;
  drag: { over: boolean; start: () => void; enter: () => void; drop: () => void; end: () => void };
}) {
  const [menu, setMenu] = useState(false);
  const [confirm, setConfirm] = useState(false);
  const [copied, setCopied] = useState(false);
  const wrap = useRef<HTMLDivElement>(null);

  useEffect(() => {
    if (!menu) return;
    const away = (e: MouseEvent) => {
      if (!wrap.current?.contains(e.target as Node)) setMenu(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setMenu(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [menu]);

  const plan = account.plan ? t("plan", { plan: account.plan }) : account.system ? t("own") : "";
  const meta = [plan, account.org].filter(Boolean).join(" · ");
  const failed = signIn && signIn.account === account.id && !signIn.opened ? signIn : null;

  return (
    <div
      className={`${styles.row} ${drag.over ? styles.dropTarget : ""}`}
      draggable
      onDragStart={(e) => {
        e.dataTransfer.effectAllowed = "move";
        drag.start();
      }}
      onDragEnter={drag.enter}
      onDragOver={(e) => e.preventDefault()}
      onDrop={(e) => {
        e.preventDefault();
        drag.drop();
      }}
      onDragEnd={drag.end}
    >
      <span className={styles.grip} aria-label={t("dragLabel", { name })} role="img" />
      <span className={styles.who}>
        <span className={styles.name} title={name}>
          {name}
        </span>
        <span className={styles.meta}>{account.pending ? t("waiting") : meta}</span>
      </span>
      {account.pending ? (
        <span className={styles.pendingActions}>
          <Button onClick={() => onAction(account, "signIn")}>{t("openAgain")}</Button>
          <Button kind="ghost" onClick={() => onAction(account, "remove")}>
            {t("cancel")}
          </Button>
        </span>
      ) : confirm ? (
        <span className={styles.pendingActions}>
          <span className={styles.confirm}>{t("confirmRemove", { name })}</span>
          <Button kind="danger" onClick={() => (setConfirm(false), onAction(account, "remove"))}>
            {t("remove")}
          </Button>
          <Button kind="ghost" onClick={() => setConfirm(false)}>
            {t("keep")}
          </Button>
        </span>
      ) : (
        <>
          <AccountMeter account={account} />
          <span className={styles.state}>
            <StateBadge account={account} t={t} onSignIn={() => onAction(account, "signIn")} />
          </span>
        </>
      )}
      <div className={styles.moreWrap} ref={wrap}>
        <button className={styles.more} aria-label={t("more", { name })} aria-haspopup="menu" aria-expanded={menu} onClick={() => setMenu(!menu)}>
          ···
        </button>
        {menu && (
          <Menu
            account={account}
            first={first}
            last={last}
            t={t}
            onDone={(action) => {
              setMenu(false);
              if (action === "remove") setConfirm(true);
              else onAction(account, action);
            }}
          />
        )}
      </div>
      {failed && (
        <div className={styles.manual}>
          <span>{failed.error ? `${t("runIt")} (${failed.error})` : t("runIt")}</span>
          <code className={styles.command}>{failed.command}</code>
          <Button
            kind="ghost"
            onClick={() => {
              void navigator.clipboard.writeText(failed.command).then(() => setCopied(true));
            }}
          >
            {copied ? t("copied") : t("copy")}
          </Button>
        </div>
      )}
    </div>
  );
}

function AgentCard({ label, installed, accounts, all, t, signIn, onAction, onAdd, adding, onOrder }: {
  label: string;
  installed: boolean;
  accounts: AccountView[];
  all: AccountView[];
  t: Text;
  signIn: AccountSignIn | null;
  onAction: (a: AccountView, action: "default" | "up" | "down" | "remove" | "signIn") => void;
  onAdd: () => void;
  adding: boolean;
  onOrder: (ids: string[]) => void;
}) {
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const ids = accounts.map((a) => a.id);
  return (
    <div className={`${base.card} ${styles.agentCard}`}>
      <div className={styles.agentHead}>
        <span className={styles.agentIcon} aria-hidden>
          <Icon name="agents" size={13} />
        </span>
        <span className={styles.agentName}>{label}</span>
        {!installed && <span className={styles.meta}>{t("notInstalled")}</span>}
        {installed && (
          <Button kind="ghost" icon={<Icon name="plus" size={12} />} onClick={onAdd} disabled={adding} aria-label={t("addLabel", { agent: label })}>
            {t("add")}
          </Button>
        )}
      </div>
      {accounts.map((a, i) => (
        <Row
          key={a.id}
          account={a}
          name={accountName(a, label, all)}
          first={i === 0}
          last={i === accounts.length - 1}
          t={t}
          signIn={signIn}
          onAction={onAction}
          drag={{
            over: over === a.id && dragging !== null && dragging !== a.id,
            start: () => setDragging(a.id),
            enter: () => setOver(a.id),
            drop: () => {
              if (dragging && dragging !== a.id) onOrder(moved(ids, dragging, a.id));
              setDragging(null);
              setOver(null);
            },
            end: () => (setDragging(null), setOver(null)),
          }}
        />
      ))}
    </div>
  );
}

export function AccountsSection() {
  const t = useT(text);
  const accounts = useAccounts();
  const actions = useAccountActions();
  const detect = useQuery({ queryKey: keys.agents, queryFn: () => call("agents.detect"), staleTime: 300_000 });
  const [picking, setPicking] = useState(false);
  const [signIn, setSignIn] = useState<AccountSignIn | null>(null);
  const [sheet, setSheet] = useState<{ agent: string; id: string; added: boolean } | null>(null);
  const pickWrap = useRef<HTMLDivElement>(null);
  const view = accounts.data;
  const all = view?.accounts ?? [];
  const installed = (agent: string) => detect.data?.find((d) => d.agent === agent)?.installed ?? true;
  const labelOf = (agent: string) => detect.data?.find((d) => d.agent === agent)?.label ?? AGENTS.find(([id]) => id === agent)?.[1] ?? agent;
  const error = actions.add.error ?? actions.signIn.error ?? actions.remove.error ?? actions.order.error ?? actions.setDefault.error ?? actions.prefs.error;

  useEffect(() => {
    if (!picking) return;
    const away = (e: MouseEvent) => {
      if (!pickWrap.current?.contains(e.target as Node)) setPicking(false);
    };
    const esc = (e: KeyboardEvent) => e.key === "Escape" && setPicking(false);
    document.addEventListener("mousedown", away);
    document.addEventListener("keydown", esc);
    return () => {
      document.removeEventListener("mousedown", away);
      document.removeEventListener("keydown", esc);
    };
  }, [picking]);

  const add = (agent: string) => {
    setPicking(false);
    actions.add.mutate(agent, { onSuccess: (res) => setSheet({ agent: res.agent, id: res.account, added: true }) });
  };

  const act = (a: AccountView, action: "default" | "up" | "down" | "remove" | "signIn") => {
    const ids = accountsOf(view, a.agent).map((x) => x.id);
    const at = ids.indexOf(a.id);
    if (action === "default") actions.setDefault.mutate(a);
    else if (action === "remove") actions.remove.mutate(a);
    else if (action === "signIn") setSheet({ agent: a.agent, id: a.id, added: false });
    else {
      const swap = ids[action === "up" ? at - 1 : at + 1];
      if (swap) actions.order.mutate({ agent: a.agent, ids: moved(ids, a.id, swap) });
    }
  };

  const prefs = view?.prefs;
  const sheetAccount = sheet ? all.find((a) => a.agent === sheet.agent && a.id === sheet.id) : undefined;
  const resetErrors = () => {
    actions.add.reset();
    actions.signIn.reset();
    actions.remove.reset();
    actions.order.reset();
    actions.setDefault.reset();
    actions.prefs.reset();
  };

  return (
    <section className={base.section}>
      <div className={base.sectionHead}>
        <SectionTitle>{t("title")}</SectionTitle>
        <div className={styles.pickWrap} ref={pickWrap}>
          <Button icon={<Icon name="plus" size={12} />} aria-haspopup="menu" aria-expanded={picking} disabled={actions.add.isPending} onClick={() => setPicking(!picking)}>
            {t("signInTo")}
          </Button>
          {picking && (
            <div className={styles.menu} role="menu">
              {AGENTS.filter(([id]) => installed(id)).map(([id]) => (
                <button key={id} role="menuitem" className={styles.item} onClick={() => add(id)}>
                  {labelOf(id)}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      <p className={base.help}>{t("intro")}</p>
      {accounts.error && (
        <div className={styles.loadFailed}>
          <Notice>{t("loadFailed", { why: accounts.error.message })}</Notice>
          <Button onClick={() => void accounts.refetch()}>{t("retry")}</Button>
        </div>
      )}
      {error && <Notice onDismiss={resetErrors}>{error.message}</Notice>}
      {accounts.isPending && (
        <div className={`${base.card} ${styles.agentCard}`} aria-hidden>
          <div className={styles.skeleton} />
          <div className={styles.skeleton} />
        </div>
      )}
      {view &&
        AGENTS.map(([agent]) => (
          <AgentCard
            key={agent}
            label={labelOf(agent)}
            installed={installed(agent)}
            accounts={accountsOf(view, agent)}
            all={all}
            t={t}
            signIn={signIn}
            onAction={act}
            onAdd={() => add(agent)}
            adding={actions.add.isPending}
            onOrder={(ids) => actions.order.mutate({ agent, ids })}
          />
        ))}
      {sheet && sheetAccount && (
        <SignInSheet
          account={sheetAccount}
          agentLabel={labelOf(sheet.agent)}
          onTerminalApp={() => {
            const target = sheetAccount;
            setSheet(null);
            actions.signIn.mutate(target, { onSuccess: setSignIn });
          }}
          onClose={(cancelled) => {
            if (cancelled && sheet.added) actions.remove.mutate(sheetAccount);
            setSheet(null);
          }}
        />
      )}
      {prefs && (
        <div className={base.card}>
          <div className={styles.prefsHead}>{t("whenLimit")}</div>
          <div className={base.row}>
            <span className={base.rowText}>
              <span className={base.rowTitle}>{t("switchTitle")}</span>
              <span className={base.rowMetaWrap}>{t("switchMeta")}</span>
            </span>
            <Toggle on={prefs.auto_switch} disabled={actions.prefs.isPending} onChange={(v) => actions.prefs.mutate({ ...prefs, auto_switch: v })} label={t("switchTitle")} />
          </div>
          <div className={base.row}>
            <span className={base.rowText}>
              <span className={base.rowTitle}>{t("continueTitle")}</span>
              <span className={base.rowMetaWrap}>{t("continueMeta")}</span>
            </span>
            <Toggle on={prefs.auto_continue} disabled={actions.prefs.isPending} onChange={(v) => actions.prefs.mutate({ ...prefs, auto_continue: v })} label={t("continueTitle")} />
          </div>
          <div className={base.row}>
            <span className={base.rowText}>
              <span className={base.rowTitle}>{t("noteTitle")}</span>
              <span className={base.rowMetaWrap}>{t("noteMeta")}</span>
            </span>
            <Toggle on={prefs.note_switch} disabled={actions.prefs.isPending} onChange={(v) => actions.prefs.mutate({ ...prefs, note_switch: v })} label={t("noteTitle")} />
          </div>
        </div>
      )}
    </section>
  );
}
