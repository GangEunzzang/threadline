import { describe, expect, it } from "vitest";
import { diffLines } from "./diffLines";

describe("linked repo diffs", () => {
  it("drops the file header and tags each line", () => {
    const diff = "diff --git a/cart.ts b/cart.ts\nnew file mode 100644\n--- /dev/null\n+++ b/cart.ts\n@@ -0,0 +1,2 @@\n+export const x = 1;\n-old\n context\n\\ No newline at end of file\n";
    expect(diffLines(diff).map((l) => l.kind)).toEqual(["hunk", "add", "del", "same", "meta"]);
    expect(diffLines("")).toEqual([]);
  });
});
