import type { ScreenStatus } from "@threadline/api-client";
import type { Dict } from "../../shared/i18n";

export const statusText: Dict<ScreenStatus> = {
  en: {
    in_design: "In design",
    ready_to_build: "Design approved · not built yet",
    building: "Built · not shipped yet",
    live: "Shipped",
  },
  ko: {
    in_design: "디자인 중",
    ready_to_build: "디자인 승인됨 · 아직 빌드 전",
    building: "빌드됨 · 아직 출시 전",
    live: "출시됨",
  },
};

export const TONE: Record<ScreenStatus, "accent" | "you" | "sub" | "ok"> = {
  in_design: "accent",
  ready_to_build: "you",
  building: "sub",
  live: "ok",
};

export const ORDER: ScreenStatus[] = ["in_design", "ready_to_build", "building", "live"];
