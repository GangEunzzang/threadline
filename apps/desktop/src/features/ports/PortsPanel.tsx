import type { FeatureView, PortItem } from "@threadline/api-client";
import { Button, StateCard } from "@threadline/ui";
import { PORTS_LIVE_MS, usePorts } from "../../entities/ports";
import { useT, type Dict } from "../../shared/i18n";
import { Notice } from "../../shared/Notice";
import { useRoute } from "../../shared/route";
import { useOpenInPane } from "./api";
import { Conflicts, PortRows, PortsHead, PortsSkeleton } from "./PortsTable";
import styles from "./Ports.module.css";

export const portsText: Dict<"title" | "help" | "all" | "emptyTitle" | "emptyBody" | "emptyAllBody" | "missingTitle" | "missingBody" | "again" | "loadFailed" | "retry"> = {
  en: {
    title: "Ports",
    help: "Servers listening on this Mac that this feature started",
    all: "Every repository",
    emptyTitle: "Nothing is listening",
    emptyBody: "A server started from this feature’s terminal, preview, commands or agent shows here with its port.",
    emptyAllBody: "A server started from a feature’s terminal, preview, commands or agent shows here with its port.",
    missingTitle: "Ports can’t be listed on this Mac",
    missingBody: "Threadline reads listening ports with lsof, which wasn’t found. macOS ships it at /usr/sbin/lsof; put it back, then check again.",
    again: "Check again",
    loadFailed: "Couldn’t read the ports: {error}",
    retry: "Try again",
  },
  ko: {
    title: "포트",
    help: "이 기능이 이 Mac에서 시작한 수신 중인 서버",
    all: "모든 저장소",
    emptyTitle: "수신 중인 서버가 없어요",
    emptyBody: "이 기능의 터미널, 미리보기, 명령, 에이전트가 서버를 시작하면 포트와 함께 여기에 보여요.",
    emptyAllBody: "기능의 터미널, 미리보기, 명령, 에이전트가 서버를 시작하면 포트와 함께 여기에 보여요.",
    missingTitle: "이 Mac에서 포트 목록을 읽을 수 없어요",
    missingBody: "Threadline은 lsof로 수신 중인 포트를 읽는데, lsof를 찾지 못했어요. macOS에는 /usr/sbin/lsof에 있어요. 복구한 뒤 다시 확인해 주세요.",
    again: "다시 확인",
    loadFailed: "포트를 읽지 못했어요: {error}",
    retry: "다시 시도",
  },
};

/** A feature's listening ports, in its tool area. */
export function PortsPanel({ repo, feature, onBrowser }: { repo: string; feature: FeatureView; onBrowser: () => void }) {
  const t = useT(portsText);
  const go = useRoute((s) => s.go);
  const ports = usePorts({ repo, id: feature.id }, PORTS_LIVE_MS);
  const pane = useOpenInPane(repo, feature.id, onBrowser);
  const v = ports.data;
  return (
    <div className={styles.panel}>
      <div className={styles.panelHead}>
        <h2 className={styles.title}>
          {t("title")}
          {v && v.items.length > 0 && <span className={styles.count}>{v.items.length}</span>}
        </h2>
        <span className={styles.help}>{t("help")}</span>
        <Button kind="ghost" onClick={() => go({ name: "ports" })}>
          {t("all")}
        </Button>
      </div>
      {ports.error && !v && <Notice action={<Button onClick={() => void ports.refetch()}>{t("retry")}</Button>}>{t("loadFailed", { error: ports.error.message })}</Notice>}
      {pane.error && <Notice onDismiss={() => pane.reset()}>{pane.error.message}</Notice>}
      {v && <Conflicts conflicts={v.conflicts} />}
      {v && !v.available ? (
        <StateCard icon="ports" tone="you" size="inline" title={t("missingTitle")} actions={<Button onClick={() => void ports.refetch()}>{t("again")}</Button>}>
          {t("missingBody")}
        </StateCard>
      ) : v && v.items.length === 0 ? (
        <StateCard icon="ports" size="inline" title={t("emptyTitle")}>
          {t("emptyBody")}
        </StateCard>
      ) : !ports.error || v ? (
        <div className={styles.card}>
          <PortsHead />
          {v ? <PortRows items={v.items} onOpenPane={(i: PortItem) => pane.mutate(i.url)} /> : <PortsSkeleton />}
        </div>
      ) : null}
    </div>
  );
}
