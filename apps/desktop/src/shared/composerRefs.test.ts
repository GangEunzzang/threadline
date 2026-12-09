import { describe, expect, it } from "vitest";
import { elementLabel, refShots, refTarget, useComposerRefs, withRefs, type ElementRef } from "./composerRefs";

const el: ElementRef = {
  kind: "element",
  id: "e1",
  selector: "main > div.toolbar > button.primary:nth-of-type(2)",
  tag: "button",
  text: "Save changes to the whole order now",
  box: { x: 120, y: 40, width: 96, height: 32 },
  viewport: { width: 1024, height: 700 },
  url: "http://localhost:3000/orders",
  shot: "/repo/.threadline/picks/FEAT-1/pick-1.png",
};

describe("composer refs", () => {
  it("keeps one option target and adds picked elements as context", () => {
    const store = useComposerRefs.getState();
    store.add("F", { kind: "variant", id: "v1", round: 1, key: "A", title: "A" });
    store.add("F", { kind: "variant", id: "v2", round: 1, key: "B", title: "B" });
    store.add("F", el);
    const refs = useComposerRefs.getState().byFeature.F ?? [];
    expect(refs.map((r) => r.id)).toEqual(["v2", "e1"]);
    expect(refTarget(refs)).toEqual({ round: 1, key: "B" });
    expect(refShots(refs)).toEqual([el.shot]);
    const text = withRefs("Make this bigger", refs);
    expect(text.startsWith("Make this bigger\n\nAbout this element in the running app (http://localhost:3000/orders):")).toBe(true);
    expect(text).toContain("- selector: `main > div.toolbar > button.primary:nth-of-type(2)`");
    expect(text).toContain("x 120, y 40, 96×32 px in a 1024×700 window");
    expect(withRefs("Hi", [])).toBe("Hi");
    store.remove("F", "e1");
    expect(useComposerRefs.getState().byFeature.F?.length).toBe(1);
    store.clear("F");
    expect(refTarget(useComposerRefs.getState().byFeature.F ?? [])).toBeUndefined();
  });

  it("labels an element by its last selector part and its words", () => {
    expect(elementLabel(el)).toBe("button.primary:nth-of-type(2) “Save changes to the whol…”");
    expect(elementLabel({ ...el, text: "" })).toBe("button.primary:nth-of-type(2)");
  });
});
