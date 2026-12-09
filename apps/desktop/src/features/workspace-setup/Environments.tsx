import type { DeployConfig, EnvKind, Environment } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import styles from "./Setup.module.css";

const text: Dict<
  | "body" | "build" | "buildLabel" | "name" | "kind" | "deploy" | "url" | "health" | "remove" | "add" | "hint"
  | "staging" | "production" | "preview" | "envLabel"
> = {
  en: {
    body: "Threadline runs your own commands to build and deploy, then checks each environment with the map's journeys. Production waits for your approval. Your app stays where it is hosted now.",
    build: "Build command, run once per release",
    buildLabel: "Build command",
    name: "Name",
    kind: "Kind",
    deploy: "Deploy command",
    url: "Address once deployed",
    health: "Health check (optional)",
    remove: "Remove {name}",
    add: "Add environment",
    hint: "Commands run from a clean copy of the release's commit and get THREADLINE_ENV, THREADLINE_BASE_URL, THREADLINE_REF, THREADLINE_BRANCH and THREADLINE_RELEASE. In a preview address, {branch} becomes the branch name.",
    staging: "Staging",
    production: "Production",
    preview: "Branch preview",
    envLabel: "Environment {n}",
  },
  ko: {
    body: "Threadline이 내 명령으로 빌드하고 배포한 뒤, 지도의 사용 흐름으로 환경마다 확인해요. 프로덕션은 승인을 기다려요. 앱은 지금 호스팅하는 곳에 그대로 있어요.",
    build: "빌드 명령, 릴리스마다 한 번 실행",
    buildLabel: "빌드 명령",
    name: "이름",
    kind: "종류",
    deploy: "배포 명령",
    url: "배포 후 주소",
    health: "상태 확인 명령 (선택)",
    remove: "{name} 빼기",
    add: "환경 추가",
    hint: "명령은 릴리스 커밋의 깨끗한 복사본에서 실행되고 THREADLINE_ENV, THREADLINE_BASE_URL, THREADLINE_REF, THREADLINE_BRANCH, THREADLINE_RELEASE를 받아요. 미리보기 주소의 {branch}는 브랜치 이름으로 바뀌어요.",
    staging: "스테이징",
    production: "프로덕션",
    preview: "브랜치 미리보기",
    envLabel: "환경 {n}",
  },
};

const KINDS: EnvKind[] = ["staging", "production", "preview"];

function next(list: Environment[]): Environment {
  const has = (k: EnvKind) => list.some((e) => e.kind === k);
  const kind: EnvKind = !has("staging") ? "staging" : !has("production") ? "production" : "preview";
  return { name: kind, kind, deploy: "", url: "" };
}

export function Environments({ value, onChange }: { value: DeployConfig | null | undefined; onChange: (next: DeployConfig) => void }) {
  const t = useT(text);
  const config: DeployConfig = value ?? { environments: [] };
  const list = config.environments;
  const setEnv = (i: number, patch: Partial<Environment>) => onChange({ ...config, environments: list.map((e, k) => (k === i ? { ...e, ...patch } : e)) });
  return (
    <>
      <span>{t("body")}</span>
      <input
        className={styles.input}
        value={config.build ?? ""}
        onChange={(e) => onChange({ ...config, build: e.target.value || null })}
        placeholder={t("build")}
        spellCheck={false}
        aria-label={t("buildLabel")}
      />
      {list.map((env, i) => (
        <fieldset key={i} className={styles.env} aria-label={t("envLabel", { n: i + 1 })}>
          <span className={styles.envTop}>
            <input className={styles.input} value={env.name} onChange={(e) => setEnv(i, { name: e.target.value })} placeholder="staging" spellCheck={false} aria-label={t("name")} />
            <select className={styles.select} value={env.kind} onChange={(e) => setEnv(i, { kind: e.target.value as EnvKind })} aria-label={t("kind")}>
              {KINDS.map((k) => (
                <option key={k} value={k}>
                  {t(k)}
                </option>
              ))}
            </select>
            <Button kind="ghost" aria-label={t("remove", { name: env.name || t("envLabel", { n: i + 1 }) })} onClick={() => onChange({ ...config, environments: list.filter((_, k) => k !== i) })}>
              <Icon name="x" size={14} />
            </Button>
          </span>
          <input className={styles.input} value={env.deploy} onChange={(e) => setEnv(i, { deploy: e.target.value })} placeholder={`${t("deploy")} · ./scripts/deploy.sh ${env.kind}`} spellCheck={false} aria-label={t("deploy")} />
          <span className={styles.pair}>
            <input
              className={styles.input}
              value={env.url}
              onChange={(e) => setEnv(i, { url: e.target.value })}
              placeholder={env.kind === "preview" ? "https://{branch}.preview.example.com" : "https://staging.example.com"}
              spellCheck={false}
              aria-label={t("url")}
            />
            <input
              className={styles.input}
              value={env.health ?? ""}
              onChange={(e) => setEnv(i, { health: e.target.value || null })}
              placeholder={`${t("health")} · curl -fsS "$THREADLINE_BASE_URL"`}
              spellCheck={false}
              aria-label={t("health")}
            />
          </span>
        </fieldset>
      ))}
      <span>
        <Button onClick={() => onChange({ ...config, environments: [...list, next(list)] })}>{t("add")}</Button>
      </span>
      <span className={styles.hint}>{t("hint")}</span>
    </>
  );
}
