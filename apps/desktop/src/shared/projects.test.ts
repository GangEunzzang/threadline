import { describe, expect, it } from "vitest";
import { groupRepos, hostTone, remoteKey, remoteOf, repoLabel } from "./projects";

const repo = (path: string) => ({ path, name: repoLabel(path), branch: "main" });

describe("projects and hosts", () => {
  it("reads ssh repository keys", () => {
    expect(remoteOf("ssh://build-box/home/k/api")).toEqual({ host: "build-box", path: "/home/k/api" });
    expect(remoteOf("/Users/me/api")).toBeNull();
    expect(remoteOf("ssh:///x")).toBeNull();
    expect(remoteKey("build-box", " home/k/api ")).toBe("ssh://build-box/home/k/api");
    expect(repoLabel("ssh://box/home/k/shop-web/")).toBe("shop-web");
  });

  it("groups a project's repositories under it, keeping the rest in order", () => {
    const shop = { id: "shop", name: "Shop", repos: ["/c/api", "ssh://box/c/infra", "/c/web"] };
    const groups = groupRepos([repo("/c/api"), repo("/c/blog"), repo("/c/web"), repo("ssh://box/c/infra")], [shop]);
    expect(groups.map((g) => [g.project?.id ?? null, g.repos.map((r) => r.name)])).toEqual([
      ["shop", ["api", "web", "infra"]],
      [null, ["blog"]],
    ]);
  });

  it("colours host states", () => {
    expect(hostTone("connected")).toBe("ok");
    expect(hostTone("reconnecting")).toBe("busy");
    expect(hostTone("failed")).toBe("bad");
    expect(hostTone("offline")).toBe("off");
  });
});
