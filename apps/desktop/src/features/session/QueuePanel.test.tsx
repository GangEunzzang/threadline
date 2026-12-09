import type { QueuedMessage } from "@threadline/api-client";
import { cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useLang } from "../../shared/i18n";
import { QueuePanel, type QueueActions } from "./QueuePanel";

afterEach(cleanup);

const q = (seq: number, text: string, extra: Partial<QueuedMessage> = {}): QueuedMessage => ({ seq, text, attachments: [], allow_commands: true, target: null, model: null, ...extra });

function setup(queued: QueuedMessage[], opts: { running?: boolean; live?: boolean } = {}) {
  useLang.setState({ lang: "en" });
  const actions: QueueActions = { edit: vi.fn(() => Promise.resolve()), remove: vi.fn(), reorder: vi.fn(), sendNow: vi.fn(), busy: false };
  render(<QueuePanel queued={queued} running={opts.running ?? true} live={opts.live ?? true} agent="Claude Code" actions={actions} />);
  return actions;
}

describe("QueuePanel", () => {
  it("shows nothing when the queue is empty", () => {
    setup([]);
    expect(screen.queryByRole("region")).toBeNull();
  });

  it("edits a message, and Enter while composing Korean never saves", () => {
    const actions = setup([q(1, "Add a test"), q(2, "And docs")]);
    fireEvent.click(screen.getAllByRole("button", { name: "Edit" })[0] as HTMLElement);
    const box = screen.getByRole("textbox", { name: "Edit queued message" });
    fireEvent.change(box, { target: { value: "테스트 두 개" } });
    fireEvent.keyDown(box, { key: "Enter", isComposing: true });
    fireEvent.keyDown(box, { key: "Enter", keyCode: 229 });
    expect(actions.edit).not.toHaveBeenCalled();
    fireEvent.keyDown(box, { key: "Enter" });
    expect(actions.edit).toHaveBeenCalledWith(1, "테스트 두 개");
  });

  it("reorders with the arrows or ⌥↓, and removes", () => {
    const actions = setup([q(1, "one"), q(2, "two"), q(3, "three")]);
    fireEvent.click(screen.getAllByRole("button", { name: "Move down" })[0] as HTMLElement);
    expect(actions.reorder).toHaveBeenLastCalledWith([2, 1, 3]);
    const rows = within(screen.getByRole("list")).getAllByRole("listitem");
    fireEvent.keyDown(rows[2] as HTMLElement, { key: "ArrowUp", altKey: true });
    expect(actions.reorder).toHaveBeenLastCalledWith([1, 3, 2]);
    expect((screen.getAllByRole("button", { name: "Move up" })[0] as HTMLButtonElement).disabled).toBe(true);
    fireEvent.click(screen.getAllByRole("button", { name: "Remove" })[1] as HTMLElement);
    expect(actions.remove).toHaveBeenCalledWith(2);
  });

  it("says what Send now will do", () => {
    setup([q(1, "plain")], { running: true, live: true });
    expect(screen.getByRole("button", { name: "Send now" }).title).toBe("Sends to Claude Code now, while it works");
    cleanup();
    setup([q(1, "with a file", { attachments: ["/a.png"] })], { running: true, live: true });
    expect(screen.getByRole("button", { name: "Send now" }).title).toBe("Stops Claude Code and sends these as the next turn");
    expect(screen.getByText("1 file")).toBeTruthy();
    cleanup();
    const actions = setup([q(1, "after stop")], { running: false });
    expect(screen.getByText("Not sent yet")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Send now" }));
    expect(actions.sendNow).toHaveBeenCalled();
  });
});
