import type { BotConfig } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { outcomeTone, parseList, repoName, toggled, turnedOn } from "./model";

const bot: BotConfig = { kind: "github", enabled: false, repos: [], anyone: false, people: [], access: "read_only", places: [], language: "en" };

describe("bots model", () => {
  it("reads lists typed with commas, spaces or lines, once each", () => {
    expect(parseList("mina, joe\n#shop-dev  Mina")).toEqual(["mina", "joe", "#shop-dev"]);
    expect(parseList("  ")).toEqual([]);
  });

  it("turning a bot on lets the signed-in person ask, in this repository", () => {
    expect(turnedOn(bot, "GangEunzzang", "/w/shop")).toMatchObject({ enabled: true, people: ["GangEunzzang"], repos: ["/w/shop"] });
    expect(turnedOn({ ...bot, anyone: true }, "me", null).people).toEqual([]);
    expect(turnedOn({ ...bot, people: ["mina"] }, "me", null).people).toEqual(["mina"]);
  });

  it("small helpers", () => {
    expect(toggled(["/a"], "/b")).toEqual(["/a", "/b"]);
    expect(toggled(["/a", "/b"], "/a")).toEqual(["/b"]);
    expect(repoName("/Users/me/my-shop-api")).toBe("my-shop-api");
    expect(outcomeTone("refused")).toBe("bad");
    expect(outcomeTone("waiting")).toBe("you");
  });
});
