import type { DeployConfig, EnvKind, Environment } from "@threadline/api-client";
import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { Coded } from "./Coded";
import { nextEnvironment } from "./newEnvironment";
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
    hint: "Commands run from a clean copy of the release's commit and get `THREADLINE_ENV`, `THREADLINE_BASE_URL`, `THREADLINE_REF`, `THREADLINE_BRANCH`, `THREADLINE_RELEASE` and `THREADLINE_REPO`. In a preview address, `{branch}` becomes the branch name.",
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
    hint: "명령은 릴리스 커밋의 깨끗한 복사본에서 실행돼요. 받는 환경 변수: `THREADLINE_ENV` `THREADLINE_BASE_URL` `THREADLINE_REF` `THREADLINE_BRANCH` `THREADLINE_RELEASE` `THREADLINE_REPO`. 미리보기 주소의 `{branch}`은(는) 브랜치 이름으로 바뀌어요.",
    staging: "스테이징",
    production: "프로덕션",
    preview: "브랜치 미리보기",
    envLabel: "환경 {n}",
  },
};

const KINDS: EnvKind[] = ["staging", "production", "preview"];

export function Environments({ value, onChange }: { value: DeployConfig | null | undefined; onChange: (next: DeployConfig) => void }) {
  const t = useT(text);
  const config: DeployConfig = value ?? { environments: [] };
  const list = config.environments;
  const setEnv = (i: number, patch: Partial<Environment>) => onChange({ ...config, environments: list.map((e, k) => (k === i ? { ...e, ...patch } : e)) });
  return (
    <>
      <span>{t("body")}</span>
      <label className={styles.field}>
        <span className={styles.fieldLabel}>{t("build")}</span>
        <input className={styles.input} value={config.build ?? ""} onChange={(e) => onChange({ ...config, build: e.target.value || null })} placeholder="npm run build" spellCheck={false} aria-label={t("buildLabel")} />
      </label>
      {list.map((env, i) => (
        <fieldset key={i} className={styles.env} aria-label={t("envLabel", { n: i + 1 })}>
          <span className={styles.envTop}>
            <label className={styles.field}>
              <span className={styles.fieldLabel}>{t("name")}</span>
              <input className={styles.input} value={env.name} onChange={(e) => setEnv(i, { name: e.target.value })} placeholder="staging" spellCheck={false} />
            </label>
            <label className={styles.field}>
              <span className={styles.fieldLabel}>{t("kind")}</span>
              <select className={styles.select} value={env.kind} onChange={(e) => setEnv(i, { kind: e.target.value as EnvKind })}>
                {KINDS.map((k) => (
                  <option key={k} value={k}>
                    {t(k)}
                  </option>
                ))}
              </select>
            </label>
            <Button kind="ghost" aria-label={t("remove", { name: env.name || t("envLabel", { n: i + 1 }) })} onClick={() => onChange({ ...config, environments: list.filter((_, k) => k !== i) })}>
              <Icon name="x" size={14} />
            </Button>
          </span>
          <label className={styles.field}>
            <span className={styles.fieldLabel}>{t("deploy")}</span>
            <input className={styles.input} value={env.deploy} onChange={(e) => setEnv(i, { deploy: e.target.value })} placeholder={`./scripts/deploy.sh ${env.kind}`} spellCheck={false} />
          </label>
          <span className={styles.pair}>
            <label className={styles.field}>
              <span className={styles.fieldLabel}>{t("url")}</span>
              <input className={styles.input} value={env.url} onChange={(e) => setEnv(i, { url: e.target.value })} placeholder={env.kind === "preview" ? "https://{branch}.preview.example.com" : "https://staging.example.com"} spellCheck={false} />
            </label>
            <label className={styles.field}>
              <span className={styles.fieldLabel}>{t("health")}</span>
              <input className={styles.input} value={env.health ?? ""} onChange={(e) => setEnv(i, { health: e.target.value || null })} placeholder={'curl -fsS "$THREADLINE_BASE_URL"'} spellCheck={false} />
            </label>
          </span>
        </fieldset>
      ))}
      <span>
        <Button onClick={() => onChange({ ...config, environments: [...list, nextEnvironment(list)] })}>{t("add")}</Button>
      </span>
      <span className={styles.hint}>
        <Coded>{t("hint")}</Coded>
      </span>
    </>
  );
}
