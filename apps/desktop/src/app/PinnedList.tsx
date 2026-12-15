import { useQuery } from "@tanstack/react-query";
import { call, type FeatureId } from "@threadline/api-client";
import { Icon } from "@threadline/ui";
import { useRef, useState, type KeyboardEvent, type PointerEvent } from "react";
import { movePin, needOf, usePins } from "../entities/feature";
import { useT, type Dict } from "../shared/i18n";
import { keys } from "../shared/queryKeys";
import { useRepoHealth } from "../shared/repoHealth";
import { useRoute } from "../shared/route";
import styles from "./Shell.module.css";

const text: Dict<"pinned" | "unpin" | "unpinTitle" | "reorder" | "failed" | "waiting"> = {
  en: {
    pinned: "Pinned features",
    unpin: "Unpin {name}",
    unpinTitle: "Unpin",
    reorder: "Drag to reorder, or ⌥↑ ⌥↓",
    failed: "Couldn’t save pins. Try again.",
    waiting: "Waiting on you",
  },
  ko: {
    pinned: "고정한 기능",
    unpin: "{name} 고정 해제",
    unpinTitle: "고정 해제",
    reorder: "끌어서 순서 바꾸기 · ⌥↑ ⌥↓",
    failed: "고정 목록을 저장하지 못했어요.",
    waiting: "내 차례",
  },
};

type Drag = { from: number; to: number; startY: number; mids: number[]; moved: boolean };

export function PinnedList({ repo, connected }: { repo: string; connected: boolean }) {
  const t = useT(text);
  const { readable } = useRepoHealth(repo, connected);
  const pins = usePins(readable ? repo : undefined);
  const features = useQuery({ queryKey: keys.features(repo), queryFn: () => call("features.list", { repo }), enabled: readable });
  const view = useRoute((s) => s.view);
  const go = useRoute((s) => s.go);
  const [drag, setDrag] = useState<Drag | null>(null);
  const dragged = useRef(false);
  const list = useRef<HTMLUListElement>(null);
  if (pins.ids.length === 0 && !pins.error) return null;

  const shown = drag?.moved ? movePin(pins.ids, drag.from, drag.to) : pins.ids;
  const byId = new Map((features.data ?? []).map((f) => [f.id, f]));

  const down = (e: PointerEvent<HTMLButtonElement>, from: number) => {
    if (e.button !== 0) return;
    const rows = Array.from(list.current?.children ?? []);
    const mids = rows.map((r) => r.getBoundingClientRect()).map((r) => r.top + r.height / 2);
    dragged.current = false;
    setDrag({ from, to: from, startY: e.clientY, mids, moved: false });
    e.currentTarget.setPointerCapture(e.pointerId);
  };
  const move = (e: PointerEvent<HTMLButtonElement>) => {
    if (!drag) return;
    const moved = drag.moved || Math.abs(e.clientY - drag.startY) > 4;
    const to = drag.mids.filter((m, i) => i !== drag.from && m < e.clientY).length;
    if (moved !== drag.moved || to !== drag.to) setDrag({ ...drag, moved, to });
  };
  const up = () => {
    if (drag?.moved) {
      dragged.current = true;
      if (drag.to !== drag.from) pins.move(drag.from, drag.to);
    }
    setDrag(null);
  };
  const key = (e: KeyboardEvent<HTMLButtonElement>, i: number) => {
    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
    e.preventDefault();
    const to = e.key === "ArrowUp" ? i - 1 : i + 1;
    if (to >= 0 && to < pins.ids.length) pins.move(i, to);
  };
  const open = (id: FeatureId) => {
    if (dragged.current) {
      dragged.current = false;
      return;
    }
    go({ name: "feature", id });
  };

  return (
    <li className={styles.pins}>
      <ul ref={list} className={styles.pinList} aria-label={t("pinned")}>
        {shown.map((id) => {
          const i = pins.ids.indexOf(id);
          const f = byId.get(id);
          const name = f ? f.title : id;
          const active = view.name === "feature" && view.id === id;
          const lifting = drag?.moved && drag.from === i;
          return (
            <li key={id} className={styles.pinItem}>
              <button
                className={`${active ? styles.pinRowOn : styles.pinRow} ${lifting ? styles.pinLifted : ""}`}
                aria-current={active ? "page" : undefined}
                title={`${id} · ${name}\n${t("reorder")}`}
                onPointerDown={(e) => down(e, i)}
                onPointerMove={move}
                onPointerUp={up}
                onPointerCancel={() => setDrag(null)}
                onKeyDown={(e) => key(e, i)}
                onClick={() => open(id)}
              >
                <Icon name="pin" size={12} />
                <span className={styles.pinTitle}>{name}</span>
                {f && needOf(f) && <span className={styles.pinDot} aria-label={t("waiting")} />}
              </button>
              <button className={styles.repoRemove} onClick={() => pins.toggle(id)} aria-label={t("unpin", { name })} title={t("unpinTitle")}>
                <Icon name="x" size={11} />
              </button>
            </li>
          );
        })}
      </ul>
      {pins.error && (
        <p className={styles.pinError} role="alert">
          {t("failed")}
        </p>
      )}
    </li>
  );
}
