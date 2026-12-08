import { describe, expect, it } from "vitest";
import { stepStates } from "./steps";

describe("stepStates", () => {
  it("starts at describe and follows the stages", () => {
    expect(stepStates(null)).toEqual(["current", "todo", "todo", "todo", "todo", "todo"]);
    const feature = {
      spec_approved: true,
      stages: [
        { id: "spec", status: "done", note: "" },
        { id: "design", status: "skipped", note: "" },
        { id: "build", status: "done", note: "" },
        { id: "qa", status: "needs_you", note: "" },
        { id: "ship", status: "waiting", note: "" },
      ],
    } as never;
    expect(stepStates(feature)).toEqual(["done", "done", "done", "done", "current", "todo"]);
  });
});
