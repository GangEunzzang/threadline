import { describe, expect, it } from "vitest";
import type { FeatureMap, MapScreen } from "@threadline/api-client";
import { mergeAreas, moveScreen, renameArea, renameScreen, treeRows } from "./mapTree";

const s = (id: string, parent?: string): MapScreen => ({ id, name: id, route: `/${id}`, files: [], journeys: [], parent: parent ?? null });
const map = (): FeatureMap => ({
  areas: [
    { name: "Feed", screens: [s("post", "feed"), s("feed"), s("comments", "post")] },
    { name: "Settings", screens: [s("profile")] },
  ],
});
const names = (m: FeatureMap) => m.areas.map((a) => `${a.name}: ${a.screens.map((x) => `${x.name}${x.locked ? "*" : ""}`).join(", ")}`);

describe("map tree", () => {
  it("puts each detail after the screen it opens from", () => {
    expect(treeRows(map().areas[0]!.screens).map((r) => `${r.screen.id}@${r.depth}<${r.parent?.id ?? ""}`)).toEqual(["feed@0<", "post@1<feed", "comments@2<post"]);
  });

  it("keeps screens whose parent lives elsewhere at the top", () => {
    expect(treeRows([s("a", "missing"), s("b", "b")]).map((r) => r.depth)).toEqual([0, 0]);
  });

  it("renames and locks a screen", () => {
    expect(names(renameScreen(map(), "profile", " Account "))).toEqual(["Feed: post, feed, comments", "Settings: Account*"]);
    expect(renameScreen(map(), "profile", "  ")).toEqual(map());
  });

  it("moves a screen with the screens that open from it", () => {
    expect(names(moveScreen(map(), "post", "Settings"))).toEqual(["Feed: feed", "Settings: profile, post*, comments*"]);
    expect(names(moveScreen(map(), "profile", "Account"))).toEqual(["Feed: post, feed, comments", "Account: profile*"]);
  });

  it("renames an area, merging when the name is taken", () => {
    expect(names(renameArea(map(), "Settings", "Account"))).toEqual(["Feed: post, feed, comments", "Account: profile*"]);
    expect(names(renameArea(map(), "Settings", "Feed"))).toEqual(["Feed: post*, feed*, comments*, profile*"]);
    expect(names(mergeAreas(map(), "Feed", "Settings"))).toEqual(["Settings: profile*, post*, feed*, comments*"]);
  });
});
