import type { RepoInfo, Token } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { ScreenHeader } from "../../shared/ScreenHeader";
import { useFixOffSystem, useSystem } from "./api";
import { Swatch } from "./Swatch";
import styles from "./System.module.css";

const text: Dict<
  | "usesOne" | "uses" | "designs" | "designSystem" | "changeStart" | "editTokens" | "forkedFrom" | "tokensFrom" | "componentsIn" | "agentsRead"
  | "noTokens" | "pickStart" | "chooseStart" | "colors" | "other" | "components" | "outsideLabel" | "outsideOne" | "outsideMany" | "checking"
  | "allInSystem" | "closest" | "more" | "askFix" | "askFixHint"
> = {
  en: {
    usesOne: "{n} use",
    uses: "{n} uses",
    designs: "Designs",
    designSystem: "Design system",
    changeStart: "Change starting point",
    editTokens: "Edit tokens",
    forkedFrom: "Forked from {name} ({org}, {license}). ",
    tokensFrom: "Tokens from ",
    componentsIn: " and components in ",
    agentsRead: ". Agents read these before they design or build.",
    noTokens: "No design tokens yet. Start from an open-source system or import a tokens file, and agents will design with it.",
    pickStart: "Pick a starting point to give every design the same colors, type and spacing.",
    chooseStart: "Choose a starting point",
    colors: "Colors · {n}",
    other: "Type, sizes and more · {n}",
    components: "Components · {n}",
    outsideLabel: "Values outside the system",
    outsideOne: "{n} value outside the system",
    outsideMany: "{n} values outside the system",
    checking: "Checking…",
    allInSystem: "Every color in your code comes from the design system.",
    closest: "Closest: {value}",
    more: "And {n} more.",
    askFix: "Ask an agent to fix these",
    askFixHint: "Starts a feature that swaps them for the closest tokens.",
  },
  ko: {
    usesOne: "{n}곳에서 사용",
    uses: "{n}곳에서 사용",
    designs: "디자인",
    designSystem: "디자인 시스템",
    changeStart: "시작점 바꾸기",
    editTokens: "토큰 고치기",
    forkedFrom: "{name}({org}, {license})에서 포크했어요. ",
    tokensFrom: "토큰 위치 ",
    componentsIn: ", 컴포넌트 위치 ",
    agentsRead: ". 에이전트가 디자인하거나 빌드하기 전에 읽어요.",
    noTokens: "아직 디자인 토큰이 없어요. 오픈 소스 시스템에서 시작하거나 토큰 파일을 가져오면 에이전트가 그걸로 디자인해요.",
    pickStart: "시작점을 고르면 모든 디자인이 같은 색, 글자, 간격을 써요.",
    chooseStart: "시작점 고르기",
    colors: "색 · {n}",
    other: "글자, 크기 등 · {n}",
    components: "컴포넌트 · {n}",
    outsideLabel: "시스템 밖 값",
    outsideOne: "시스템 밖 값 {n}개",
    outsideMany: "시스템 밖 값 {n}개",
    checking: "확인하는 중…",
    allInSystem: "코드의 모든 색이 디자인 시스템에서 와요.",
    closest: "가장 가까운 값: {value}",
    more: "{n}개 더 있어요.",
    askFix: "에이전트에게 고치라고 하기",
    askFixHint: "가장 가까운 토큰으로 바꾸는 기능을 시작해요.",
  },
};

function TokenRow({ token }: { token: Token }) {
  const t = useT(text);
  return (
    <div className={styles.tokenRow}>
      <span className={styles.tokenName}>{token.name}</span>
      <span className={styles.tokenValue}>{token.value}</span>
      <span className={styles.uses}>{t.plural(token.uses, "usesOne", "uses")}</span>
    </div>
  );
}

export function SystemScreen({ repo }: { repo: RepoInfo }) {
  const t = useT(text);
  const system = useSystem(repo.path);
  const go = useRoute((s) => s.go);
  const fix = useFixOffSystem(repo.path);
  const v = system.data;
  const colors = v?.tokens.filter((tok) => tok.kind === "color") ?? [];
  const other = v?.tokens.filter((tok) => tok.kind !== "color") ?? [];

  return (
    <>
      <ScreenHeader
        crumbs={[{ label: t("designs"), to: { name: "designs" } }, { label: t("designSystem") }]}
        right={
          <span className={styles.headerActions}>
            <Button kind="ghost" onClick={() => go({ name: "system-start" })}>
              {t("changeStart")}
            </Button>
            {v?.source.managed && (
              <Button kind="primary" onClick={() => go({ name: "system-edit" })}>
                {t("editTokens")}
              </Button>
            )}
          </span>
        }
      />
      <div className={styles.body}>
        <div className={styles.main}>
          {system.error && <Notice>{system.error.message}</Notice>}
          {v && (
            <>
              <div className={styles.intro}>
                <h1 className={styles.title}>{v.source.name}</h1>
                <p className={styles.lead}>
                  {v.source.base ? t("forkedFrom", { name: v.source.base.name, org: v.source.base.org, license: v.source.base.license }) : ""}
                  {v.files.length > 0 ? (
                    <>
                      {t("tokensFrom")}
                      {v.files.map((f, i) => (
                        <span key={f}>
                          {i > 0 && ", "}
                          <code>{f}</code>
                        </span>
                      ))}
                      {v.components_dir && (
                        <>
                          {t("componentsIn")}
                          <code>{v.components_dir}</code>
                        </>
                      )}
                      {t("agentsRead")}
                    </>
                  ) : (
                    t("noTokens")
                  )}
                </p>
              </div>
              {v.tokens.length === 0 && (
                <div className={styles.emptyCard}>
                  <Icon name="image" size={20} color="var(--tl-muted)" />
                  <p>{t("pickStart")}</p>
                  <Button kind="primary" onClick={() => go({ name: "system-start" })}>
                    {t("chooseStart")}
                  </Button>
                </div>
              )}
              {colors.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>{t("colors", { n: colors.length })}</h2>
                  <div className={styles.swatches}>
                    {colors.map((tok) => (
                      <div key={tok.name} className={styles.swatchCard}>
                        <Swatch color={tok.value} large />
                        <span className={styles.tokenName}>{tok.name}</span>
                        <span className={styles.uses}>
                          {tok.value} · {t.plural(tok.uses, "usesOne", "uses")}
                        </span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
              {other.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>{t("other", { n: other.length })}</h2>
                  <div>
                    {other.map((tok) => (
                      <TokenRow key={tok.name} token={tok} />
                    ))}
                  </div>
                </section>
              )}
              {v.components.length > 0 && (
                <section className={styles.section}>
                  <h2 className={styles.sectionTitle}>{t("components", { n: v.components.length })}</h2>
                  <div className={styles.components}>
                    {v.components.map((c) => (
                      <div key={c.file} className={styles.component} title={c.file}>
                        <span className={styles.componentName}>{c.name}</span>
                        <span className={styles.uses}>{t.plural(c.uses, "usesOne", "uses")}</span>
                      </div>
                    ))}
                  </div>
                </section>
              )}
            </>
          )}
        </div>
        <aside className={styles.side} aria-label={t("outsideLabel")}>
          <h2 className={styles.sideTitle}>{v ? t.plural(v.off_system.length, "outsideOne", "outsideMany", { n: `${v.off_system.length}${v.off_system.length === 50 ? "+" : ""}` }) : t("checking")}</h2>
          {v && v.off_system.length === 0 && <p className={styles.sideText}>{t("allInSystem")}</p>}
          <ul className={styles.offList}>
            {v?.off_system.slice(0, 12).map((o) => (
              <li key={`${o.file}:${o.line}:${o.value}`} className={styles.off}>
                <span className={styles.offValue}>
                  <Swatch color={o.value} />
                  {o.value}
                </span>
                <span className={styles.offWhere}>
                  {o.file}:{o.line}
                </span>
                {o.nearest && <span className={styles.offNear}>{t("closest", { value: o.nearest })}</span>}
              </li>
            ))}
          </ul>
          {v && v.off_system.length > 12 && <span className={styles.sideText}>{t("more", { n: v.off_system.length - 12 })}</span>}
          <span className={styles.spacer} />
          {fix.error && <Notice onDismiss={() => fix.reset()}>{fix.error.message}</Notice>}
          {v && v.off_system.length > 0 && (
            <>
              <Button kind="primary" icon={<Icon name="agents" size={13} />} disabled={fix.isPending} onClick={() => fix.mutate(undefined, { onSuccess: (f) => go({ name: "feature", id: f.id }) })}>
                {t("askFix")}
              </Button>
              <span className={styles.sideText}>{t("askFixHint")}</span>
            </>
          )}
        </aside>
      </div>
    </>
  );
}
