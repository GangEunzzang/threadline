import { describe, expect, it } from "vitest";
import { sameMachine } from "../../shared/projects";
import { repoPicks } from "./repoChoice";

describe("repositories of a new feature", () => {
  it("takes every repository left on, with its branch when one was picked", () => {
    expect(repoPicks(["/c/web", "/c/app"], [], {})).toEqual([{ repo: "/c/web" }, { repo: "/c/app" }]);
    expect(repoPicks(["/c/web", "/c/app"], ["/c/app"], { "/c/web": "origin/next", "/c/app": "origin/old" })).toEqual([{ repo: "/c/web", from: "origin/next" }]);
  });

  it("offers only repositories on the same machine", () => {
    expect(sameMachine("/c/api", ["/c/api", "/c/web", "ssh://box/c/infra"])).toEqual(["/c/web"]);
    expect(sameMachine("ssh://box/c/api", ["/c/web", "ssh://box/c/infra", "ssh://other/c/x"])).toEqual(["ssh://box/c/infra"]);
  });
});
