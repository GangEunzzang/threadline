import type { UiNode } from "@threadline/api-client";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { PanelNodes } from "./PanelNodes";

afterEach(cleanup);

describe("PanelNodes", () => {
  it("draws a plugin's panel from its nodes and runs its commands from buttons", () => {
    const nodes: UiNode[] = [
      { type: "heading", text: "my-shop" },
      { type: "stat", label: "Needs you", value: "2" },
      { type: "stat", label: "Shipped", value: "5" },
      { type: "divider" },
      { type: "list", items: [{ title: "FEAT-3 · Coupons", meta: "Run checks", badge: "Needs you" }] },
      { type: "text", text: "<img src=x onerror=alert(1)>", tone: "bad" },
      { type: "button", label: "Refresh", command: "refresh" },
    ];
    const onCommand = vi.fn();
    const { container } = render(<PanelNodes nodes={nodes} onCommand={onCommand} busy={false} />);
    expect(screen.getByRole("heading", { name: "my-shop" })).toBeTruthy();
    expect(container.querySelectorAll("dl")).toHaveLength(1);
    expect(container.querySelectorAll("dt")).toHaveLength(2);
    expect(screen.getByText("FEAT-3 · Coupons")).toBeTruthy();
    expect(screen.getByText("<img src=x onerror=alert(1)>")).toBeTruthy();
    expect(container.querySelector("img")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
    expect(onCommand).toHaveBeenCalledWith("refresh");
  });
});
