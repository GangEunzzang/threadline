import { describe, expect, it } from "vitest";
import { parseDiff } from "./parseDiff";

const patch = [
  "diff --git a/app.js b/app.js",
  "index 1..2 100644",
  "--- a/app.js",
  "+++ b/app.js",
  "@@ -3,3 +3,4 @@ function render() {",
  " const a = 1;",
  "-const b = 2;",
  "+const b = 3;",
  "+const c = 4;",
  " return a;",
  "\\ No newline at end of file",
].join("\n");

describe("parseDiff", () => {
  it("numbers old and new lines across a hunk", () => {
    const { binary, lines } = parseDiff(patch);
    expect(binary).toBe(false);
    expect(lines[0]).toEqual({ kind: "hunk", text: "function render() {" });
    expect(lines.slice(1).map((l) => (l.kind === "hunk" ? l.kind : `${l.kind}:${l.oldNo ?? "-"}:${l.newNo ?? "-"}`))).toEqual([
      "same:3:3",
      "del:4:-",
      "add:-:4",
      "add:-:5",
      "same:5:6",
    ]);
  });

  it("flags binary files", () => {
    expect(parseDiff("diff --git a/x.png b/x.png\nBinary files a/x.png and b/x.png differ").binary).toBe(true);
  });
});
