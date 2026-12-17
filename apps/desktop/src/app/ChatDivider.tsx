import { Icon } from "@threadline/ui";
import { useLayoutEffect, useRef, useState } from "react";
import { showKeys, useBinding } from "../shared/keymap";
import { useT, type Dict } from "../shared/i18n";
import { CHAT_MIN, chatWidth, clampChat, SPLIT_STEP, STAGE_MIN, useChatSplit, type StageView } from "./chatSplit";
import styles from "./FeatureScreen.module.css";

const text: Dict<"resize" | "focus" | "unfocus"> = {
  en: {
    resize: "Resize the chat. Double-click to reset",
    focus: "Focus the chat",
    unfocus: "Show the stage",
  },
  ko: {
    resize: "채팅 너비 조절 · 더블클릭하면 기본값",
    focus: "채팅에 집중",
    unfocus: "단계 화면 보이기",
  },
};

/** The line between the chat and the stage: drag it, step it with arrow keys, double-click it for the step's default. */
export function ChatDivider({ view, chatId, onFocus }: { view: StageView; chatId: string; onFocus: (on: boolean) => void }) {
  const t = useT(text);
  const stored = useChatSplit((s) => s.width);
  const setStored = useChatSplit((s) => s.setWidth);
  const focus = useChatSplit((s) => s.focus);
  const keys = showKeys(useBinding("chatFocus"));
  const [bodyW, setBodyW] = useState(0);
  const split = useRef<HTMLDivElement>(null);
  const handle = useRef<HTMLDivElement>(null);
  const body = () => split.current?.parentElement;
  const drag = useRef<{ x: number; from: number; now: number } | null>(null);
  const width = chatWidth(bodyW, stored, view);

  useLayoutEffect(() => {
    const el = split.current?.parentElement;
    if (!el) return;
    const measure = () => setBodyW(el.clientWidth);
    measure();
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);

  const apply = (w: number) => {
    body()?.style.setProperty("--chat-w", `${w}px`);
    handle.current?.setAttribute("aria-valuenow", String(w));
  };
  useLayoutEffect(() => {
    if (!drag.current && bodyW > 0) apply(width);
  });

  const end = () => {
    const d = drag.current;
    if (!d) return;
    drag.current = null;
    body()?.removeAttribute("data-dragging");
    if (d.now !== d.from) setStored(d.now);
  };
  const tip = `${focus ? t("unfocus") : t("focus")}${keys ? ` (${keys})` : ""}`;

  return (
    <div ref={split} className={styles.split}>
      {!focus && (
        <div
          ref={handle}
          role="separator"
          aria-orientation="vertical"
          aria-label={t("resize")}
          aria-controls={chatId}
          aria-valuenow={width}
          aria-valuemin={CHAT_MIN}
          aria-valuemax={Math.max(CHAT_MIN, bodyW - STAGE_MIN)}
          tabIndex={0}
          title={t("resize")}
          className={styles.handle}
          onPointerDown={(e) => {
            if (e.button !== 0) return;
            e.preventDefault();
            drag.current = { x: e.clientX, from: width, now: width };
            e.currentTarget.setPointerCapture(e.pointerId);
            body()?.setAttribute("data-dragging", "");
          }}
          onPointerMove={(e) => {
            const d = drag.current;
            if (!d) return;
            d.now = clampChat(d.from + e.clientX - d.x, bodyW);
            apply(d.now);
          }}
          onPointerUp={end}
          onPointerCancel={end}
          onLostPointerCapture={end}
          onDoubleClick={() => setStored(null)}
          onKeyDown={(e) => {
            const step = e.shiftKey ? SPLIT_STEP * 4 : SPLIT_STEP;
            const next = e.key === "ArrowLeft" ? width - step : e.key === "ArrowRight" ? width + step : e.key === "Home" ? CHAT_MIN : e.key === "End" ? bodyW : null;
            if (next === null) return;
            e.preventDefault();
            setStored(clampChat(next, bodyW));
          }}
        />
      )}
      <button className={styles.focusButton} aria-pressed={focus} aria-label={focus ? t("unfocus") : t("focus")} title={tip} onClick={() => onFocus(!focus)}>
        <Icon name={focus ? "collapse" : "expand"} size={12} />
      </button>
    </div>
  );
}
