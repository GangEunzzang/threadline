import type { ScreenStatus } from "@threadline/api-client";

export const STATUS: Record<ScreenStatus, { label: string; tone: "accent" | "you" | "sub" | "ok" }> = {
  in_design: { label: "In design", tone: "accent" },
  ready_to_build: { label: "Design approved · not built yet", tone: "you" },
  building: { label: "Built · not shipped yet", tone: "sub" },
  live: { label: "Shipped", tone: "ok" },
};

export const ORDER: ScreenStatus[] = ["in_design", "ready_to_build", "building", "live"];
