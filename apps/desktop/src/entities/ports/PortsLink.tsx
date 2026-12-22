import { Button, Icon } from "@threadline/ui";
import { useT, type Dict } from "../../shared/i18n";
import { useRoute } from "../../shared/route";
import { usePorts } from "./index";

const text: Dict<"one" | "many" | "title"> = {
  en: { one: "{n} port open", many: "{n} ports open", title: "Servers your features are running, across every repository" },
  ko: { one: "열린 포트 {n}개", many: "열린 포트 {n}개", title: "모든 저장소에서 기능이 실행 중인 서버" },
};

/** "3 ports open" in a screen header; nothing while no feature listens. */
export function PortsLink() {
  const t = useT(text);
  const go = useRoute((s) => s.go);
  const n = usePorts().data?.items.length ?? 0;
  if (n === 0) return null;
  return (
    <Button kind="ghost" title={t("title")} icon={<Icon name="ports" size={14} />} onClick={() => go({ name: "ports" })}>
      {t.plural(n, "one", "many")}
    </Button>
  );
}
