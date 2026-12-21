import { describe, expect, it } from "vitest";
import { findPaths, inFolder, isLocalUrl, searchPattern } from "./links";

const paths = (text: string) => findPaths(text).map((m) => [m.path, m.line, m.column]);

describe("file paths in terminal output", () => {
  it("finds paths with the line and column compilers print", () => {
    expect(paths("  --> src/main.rs:3:5")).toEqual([["src/main.rs", 3, 5]]);
    expect(paths("src/app/Cart.test.tsx(12,7): error TS2322")).toEqual([["src/app/Cart.test.tsx", 12, 7]]);
    expect(paths("    at render (/Users/ada/shop/src/a.js:10:5)")).toEqual([["/Users/ada/shop/src/a.js", 10, 5]]);
    expect(paths('  File "app/main.py", line 42, in handler')).toEqual([["app/main.py", 42, null]]);
    expect(paths("modified:   ./docs/guide.md and README.md:7")).toEqual([
      ["./docs/guide.md", null, null],
      ["README.md", 7, null],
    ]);
  });

  it("marks exactly the path, so the underline sits under it", () => {
    const text = "error in src/cart.ts:8 today";
    const [m] = findPaths(text);
    expect(text.slice(m!.start, m!.end)).toBe("src/cart.ts:8");
  });

  it("leaves addresses, versions and plain words alone", () => {
    expect(paths("see https://example.com/docs/a.html and http://localhost:3000/x.js")).toEqual([]);
    expect(paths("node v22.4.1, e.g. ada@example.com, package.json, done.")).toEqual([]);
    expect(paths("ratio 3/4.5 and 12:30")).toEqual([]);
  });

  it("keeps a path inside the feature folder and refuses the rest", () => {
    const root = "/Users/ada/shop/.threadline/worktrees/FEAT-3";
    expect(inFolder("src/a.ts", root)).toBe("src/a.ts");
    expect(inFolder("./src/../docs/a.md", root)).toBe("docs/a.md");
    expect(inFolder(`${root}/src/a.ts`, root)).toBe("src/a.ts");
    expect(inFolder("/etc/hosts", root)).toBeNull();
    expect(inFolder(`${root}-other/a.ts`, root)).toBeNull();
    expect(inFolder("../outside.ts", root)).toBeNull();
    expect(inFolder("~/notes.md", root)).toBeNull();
    expect(inFolder("/abs/a.ts", null)).toBeNull();
  });
});

describe("where a clicked address opens", () => {
  it("keeps the app under development in the Browser pane", () => {
    for (const u of ["http://localhost:5173/", "http://127.0.0.1:8000/docs", "http://app.localhost/x", "http://[::1]:3000/"]) expect(isLocalUrl(u), u).toBe(true);
    for (const u of ["https://example.com", "http://localhost.example.com/", "not a url"]) expect(isLocalUrl(u), u).toBe(false);
  });
});

describe("search patterns", () => {
  it("passes plain text through and refuses a broken regular expression", () => {
    expect(searchPattern("a(b", false)).toBe("a(b");
    expect(searchPattern("err(or|no)", true)).toBe("err(or|no)");
    expect(searchPattern("a(b", true)).toBeNull();
  });
});
