import { EditorState } from "@codemirror/state";
import { history, undo } from "@codemirror/commands";
import { describe, expect, it } from "vitest";
import { dirtyKey, featureKey, nameProblem, useFiles } from "./model";
import { fit, sized, zoomAt } from "./panzoom";
import { moveSessions, sessions, type Session } from "./sessions";

describe("tree edits", () => {
  it("rejects names that aren't one plain segment", () => {
    expect(nameProblem("Coupon.tsx")).toBe(false);
    expect(nameProblem("a/b")).toBe(true);
    expect(nameProblem("..")).toBe(true);
    expect(nameProblem("   ")).toBe(true);
  });

  it("moves tabs, open folders and unsaved marks with a rename, and drops them on delete", () => {
    const key = featureKey("/repo", "FEAT-9");
    const s = useFiles.getState();
    s.open(key, "web/cart/Cart.tsx");
    s.open(key, "web/cart/Total.tsx");
    s.open(key, "README.md");
    s.setDirty(key, "web/cart/Cart.tsx", true);
    s.moved(key, "web/cart", "web/basket");
    let f = useFiles.getState().byFeature[key];
    expect(f?.tabs).toEqual(["web/basket/Cart.tsx", "web/basket/Total.tsx", "README.md"]);
    expect(f?.expanded).toContain("web/basket");
    expect(useFiles.getState().dirty[dirtyKey(key, "web/basket/Cart.tsx")]).toBe(true);
    s.activate(key, "web/basket/Total.tsx");
    s.removed(key, "web/basket");
    f = useFiles.getState().byFeature[key];
    expect(f?.tabs).toEqual(["README.md"]);
    expect(f?.active).toBe("README.md");
    expect(useFiles.getState().dirty[dirtyKey(key, "web/basket/Cart.tsx")]).toBeUndefined();
  });

  it("keeps an editor's undo history under its new path", () => {
    const key = featureKey("/repo", "FEAT-9");
    let state = EditorState.create({ doc: "one", extensions: [history()] });
    state = state.update({ changes: { from: 3, insert: " two" } }).state;
    sessions.set(dirtyKey(key, "src/a.ts"), { state, base: "v", baseText: "one" } as Session);
    moveSessions(key, "src", "lib");
    const moved = sessions.get(dirtyKey(key, "lib/a.ts"));
    expect(sessions.has(dirtyKey(key, "src/a.ts"))).toBe(false);
    let after = moved?.state;
    undo({ state: after!, dispatch: (tr) => (after = tr.state) });
    expect(after?.doc.toString()).toBe("one");
    moveSessions(key, "lib/a.ts", null);
    expect(sessions.has(dirtyKey(key, "lib/a.ts"))).toBe(false);
  });
});

describe("pan and zoom", () => {
  it("zooms around the pointer and stays in bounds", () => {
    const v = zoomAt({ x: 0, y: 0, zoom: 1 }, 2, { x: 100, y: 50 });
    expect(v).toEqual({ zoom: 2, x: -100, y: -50 });
    expect(zoomAt({ x: 0, y: 0, zoom: 5 }, 10, { x: 0, y: 0 }).zoom).toBe(6);
    expect(zoomAt({ x: 0, y: 0, zoom: 0.3 }, 0.1, { x: 0, y: 0 }).zoom).toBe(0.25);
  });

  it("fits a large drawing and leaves a small one at 100%", () => {
    expect(fit({ width: 2000, height: 1000 }, { width: 1048, height: 800 }).zoom).toBe(0.5);
    const small = fit({ width: 200, height: 100 }, { width: 800, height: 600 });
    expect(small).toEqual({ zoom: 1, x: 300, y: 250 });
  });

  it("gives a diagram its natural size", () => {
    const out = sized('<svg xmlns="http://www.w3.org/2000/svg" width="100%" style="max-width: 320px;" viewBox="0 0 320.5 240"><g/></svg>');
    expect(out).toContain('width="321"');
    expect(out).toContain('height="240"');
    expect(out).not.toContain("max-width");
  });
});
