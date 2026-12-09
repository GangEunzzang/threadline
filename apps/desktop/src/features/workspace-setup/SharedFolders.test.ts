import { describe, expect, it } from "vitest";
import { addShared } from "./SharedFolders";

describe("addShared", () => {
  it("adds typed folders as clones, once each", () => {
    const list = addShared([{ path: "node_modules", link: true }], " .venv/, node_modules, ,apps/web/node_modules ");
    expect(list).toEqual([
      { path: "node_modules", link: true },
      { path: ".venv", link: false },
      { path: "apps/web/node_modules", link: false },
    ]);
  });
});
