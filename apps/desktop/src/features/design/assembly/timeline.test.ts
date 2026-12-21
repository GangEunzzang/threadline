import type { Timeline, Wrote } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { parseDesign, serialise } from "../editor/model/source";
import { adoptIds } from "./adopt";
import { completePrefix } from "./partial";
import { applySplice, buildTimes, editTimes, layersOf, MAX_BUILD, MAX_GAP, pace, passed, recorded, spliceOf, STAGGER, statesOf, stepsOf, synthTimes, writeTimes } from "./timeline";

const HTML = `<!doctype html><html><head><title>t</title><style>.a{color:red}</style></head><body>
<header class="topbar"><b>Shop</b></header>
<main><h1>Pay</h1><svg viewBox="0 0 4 4"><path d="M0 0"/></svg><button>Go</button></main>
</body></html>`;

describe("layersOf", () => {
  it("lists layers in document order with the offset at which each is whole", () => {
    const layers = layersOf(parseDesign(HTML));
    expect(layers.map((l) => l.name)).toEqual(["Topbar · Shop", "Text · Shop", "Main · Pay", "Heading · Pay", "Vector", "Button · Go"]);
    expect(layers.map((l) => l.depth)).toEqual([0, 1, 0, 1, 1, 1]);
    expect(HTML.slice(0, layers[0]!.at).endsWith('<header class="topbar">')).toBe(true);
    expect(HTML.slice(0, layers[4]!.at).endsWith("</svg>")).toBe(true);
    for (const [i, l] of layers.entries()) {
      const then = layersOf(parseDesign(completePrefix(HTML.slice(0, l.at)))).length;
      expect(then, l.name).toBe(i + 1);
    }
  });
});

describe("writeTimes", () => {
  const ats = [10, 40, 80];
  it("gives each offset the moment the file first reached it", () => {
    const writes: Wrote[] = [[100, 20, 0], [300, 60, 20], [900, 100, 60]];
    expect(writeTimes(ats, writes)).toEqual([100, 300, 900]);
  });
  it("counts a rewrite as written again from where it changed", () => {
    const writes: Wrote[] = [[100, 100, 0], [2000, 120, 30]];
    expect(writeTimes(ats, writes)).toEqual([100, 2000, 2000]);
  });
  it("answers without any writes", () => {
    expect(writeTimes(ats, [])).toEqual([0, 0, 0]);
  });
});

describe("pace", () => {
  it("spreads a burst and cuts a long think", () => {
    const out = pace([0, 0, 0, 60_000, 60_010]);
    const gaps = out.slice(1).map((t, i) => t - out[i]!);
    expect(gaps).toEqual([STAGGER, STAGGER, MAX_GAP, STAGGER]);
  });
  it("fits a build of 500 layers into a few seconds, in order", () => {
    const out = pace(Array.from({ length: 500 }, (_, i) => i * 300));
    expect(out[out.length - 1]).toBeLessThanOrEqual(MAX_BUILD);
    expect(out.every((t, i) => i === 0 || t >= out[i - 1]!)).toBe(true);
  });
  it("is deterministic for a design with no recording", () => {
    const layers = layersOf(parseDesign(HTML));
    const a = buildTimes(layers, null, HTML.length, HTML.length);
    expect(a.recorded).toBe(false);
    expect(a.times).toEqual(pace(synthTimes(layers)));
    expect(a.times.length).toBe(layers.length);
    const whole: Timeline = { v: 1, by: "agent", base: null, ms: 5, writes: [[5, HTML.length, 0]], steps: [] };
    expect(buildTimes(layers, whole, HTML.length, HTML.length).recorded).toBe(false);
    expect(recorded([[1, 2, 0], [2, 3, 2], [3, 4, 3], [4, 5, 4]], 6)).toBe(true);
  });
  it("follows a recording of the file growing", () => {
    const layers = layersOf(parseDesign(HTML));
    const writes: Wrote[] = layers.map((l, i) => [i * 200, l.at, i === 0 ? 0 : layers[i - 1]!.at]);
    const { times, recorded: real } = buildTimes(layers, { v: 1, by: "agent", base: null, ms: 1000, writes, steps: [] }, HTML.length, HTML.length);
    expect(real).toBe(true);
    expect(times.slice(1).map((t, i) => t - times[i]!)).toEqual(layers.slice(1).map(() => 200));
  });
});

describe("hand edits as splices", () => {
  it("round-trips every state", () => {
    const base = HTML;
    const a = base.replace("Pay", "Pay now");
    const b = a.replace('<button>Go</button>', '<button style="color: red">Go</button>');
    const c = b.replace("<b>Shop</b>", "");
    const steps = stepsOf(base, [{ html: a, label: "Text", at: 1000 }, { html: a, label: "Nothing", at: 1500 }, { html: b, label: "Colour", at: 4000 }, { html: c, label: "Deleted", at: 9000 }]);
    expect(steps.map((s) => [s.label, s.t])).toEqual([["Text", 0], ["Colour", 3000], ["Deleted", 8000]]);
    expect(steps[0]!.put).toBe(" now");
    expect(statesOf(base, steps)!.map((s) => s.html)).toEqual([a, b, c]);
    expect(statesOf("short", steps)).toBeNull();
    const s = spliceOf("aaa", "aaaa");
    expect(applySplice("aaa", s)).toBe("aaaa");
  });
  it("plays edits after the build, at a steady pace", () => {
    expect(editTimes(2000, [0, 100, 60_000])).toEqual([2500, 2860, 3760]);
  });
  it("keeps ids across states so the page is patched, not rebuilt", () => {
    const a = parseDesign(HTML);
    const b = adoptIds(a, parseDesign(HTML.replace("<h1>Pay</h1>", "<h1>Pay</h1><p>New</p>")));
    const ids = (d: ReturnType<typeof parseDesign>) => layersOf(d).map((l) => l.id);
    const [before, after] = [ids(a), ids(b)];
    expect(after.length).toBe(before.length + 1);
    expect(after.filter((id) => before.includes(id)).length).toBe(before.length);
    expect(serialise(b)).toContain("<p>New</p>");
  });
});

describe("passed", () => {
  it("counts the moments at or before a time", () => {
    expect([0, 99, 100, 250, 9999].map((t) => passed([100, 200, 300], t))).toEqual([0, 0, 1, 2, 3]);
  });
});
