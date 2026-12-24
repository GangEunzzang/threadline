import { describe, expect, it } from "vitest";
import { candidates, narrow } from "./candidates";

const repo = (path: string) => ({ path, name: path.split("/").pop() ?? path, branch: "main" });
const base = { from: "/c/api", project: null, projects: [], opened: [repo("/c/old"), repo("/c/api")], found: [repo("/c/web"), repo("/c/api"), repo("/c/app")], gone: new Set<string>() };

describe("repositories to group", () => {
  it("starts with the current one, then the sidebar's, then the ones on disk, each once", () => {
    expect(candidates(base).map((c) => [c.name, c.opened])).toEqual([
      ["api", true],
      ["old", true],
      ["web", false],
      ["app", false],
    ]);
  });

  it("leaves out missing folders and other machines, but keeps what the project holds", () => {
    const shop = { id: "shop", name: "Shop", repos: ["/c/api", "/c/old"] };
    const from = { ...base, gone: new Set(["/c/old"]), opened: [...base.opened, repo("ssh://box/c/infra")] };
    expect(candidates(from).map((c) => c.name)).toEqual(["api", "web", "app"]);
    expect(candidates({ ...from, project: shop, projects: [shop] }).map((c) => c.name)).toEqual(["api", "old", "web", "app"]);
  });

  it("says which project a repository would move out of", () => {
    const shop = { id: "shop", name: "Shop", repos: ["/c/web"] };
    expect(candidates({ ...base, projects: [shop] }).find((c) => c.name === "web")?.elsewhere).toBe("Shop");
  });

  it("filters by name or folder without hiding what is picked", () => {
    expect(narrow(candidates(base), "WEB", ["/c/api"]).map((c) => c.name)).toEqual(["api", "web"]);
  });
});
