import type { Event, EventKind } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { useLang } from "../../shared/i18n";
import { buildTimeline } from "./timeline";

useLang.getState().setPref("en");

let seq = 0;
const ev = (kind: EventKind): Event => ({ seq: ++seq, feature_id: "FEAT-1", at_ms: seq * 1000, v: 1, kind });
const used = (name: string, app = "TextEdit", run = "cu-FEAT-1-run-2"): EventKind => ({ type: "computer_used", run, app, action: "click", name, ok: true, detail: "", shot: `${name}.png`, ms: 500 });

describe("computer use in the chat", () => {
  it("groups an app's actions into one card inside the run that made them", () => {
    const run_id = "FEAT-1-run-2";
    const items = buildTimeline([
      ev({ type: "message_sent", text: "check the admin app" }),
      ev({ type: "run_started", run_id, agent: "claude_code", branch: "b", worktree: "w", base: "c", purpose: "build" }),
      ev({ type: "computer_asked", app: "TextEdit" }),
      ev({ type: "computer_answered", app: "TextEdit", answer: "once" }),
      ev(used("Opened TextEdit")),
      ev(used("Typed hello")),
      ev({ type: "agent_text", run_id, text: "It shows the message." }),
      ev({ type: "run_finished", run_id, ok: true, summary: null, duration_ms: 10, cost_usd: null }),
    ]);
    expect(items.map((i) => i.kind)).toEqual(["user", "agent", "computer_ask"]);
    const ask = items[2];
    expect(ask?.kind === "computer_ask" && ask.answer).toBe("once");
    const agent = items[1];
    if (agent?.kind !== "agent") throw new Error("expected agent");
    const card = agent.blocks[0];
    if (card?.type !== "computer") throw new Error("expected a computer card");
    expect(card.steps.map((s) => s.name)).toEqual(["Opened TextEdit", "Typed hello"]);
    expect(agent.blocks[1]).toEqual({ type: "text", text: "It shows the message." });
  });

  it("shows actions outside a run as their own card, and an unanswered ask stays open", () => {
    const items = buildTimeline([ev(used("Took a screenshot", "Notes", "cu-x")), ev(used("Quit Notes", "Notes", "cu-x")), ev({ type: "computer_asked", app: "Mail" })]);
    expect(items.map((i) => i.kind)).toEqual(["computer", "computer_ask"]);
    const card = items[0];
    expect(card?.kind === "computer" && card.steps.length).toBe(2);
    const ask = items[1];
    expect(ask?.kind === "computer_ask" && ask.answer).toBeNull();
  });

  it("tells the cloud machine's story in plain lines", () => {
    const items = buildTimeline([
      ev({ type: "cloud_requested", provider: "docker", label: "Docker", machine: "Linux", idle_min: 20, cost_per_hour: null }),
      ev({ type: "cloud_step", text: "Starting the container" }),
      ev({ type: "cloud_ready", name: "tl-shop-feat-1", dir: "/root/threadline/FEAT-1", region: null, shell: "sh" }),
      ev({ type: "cloud_pulled", files: 0 }),
      ev({ type: "cloud_pulled", files: 2 }),
      ev({ type: "cloud_stopped", by: "idle" }),
      ev({ type: "cloud_removed", files: 1 }),
    ]);
    expect(items.map((i) => (i.kind === "system" ? i.text : i.kind))).toEqual([
      "Moving to Docker…",
      "Running on Docker · tl-shop-feat-1",
      "2 files came back from the cloud machine.",
      "Cloud machine stopped after 20 min idle.",
      "Back on this Mac · 1 file brought back.",
    ]);
  });
});
