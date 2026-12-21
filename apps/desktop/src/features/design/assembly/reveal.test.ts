import { describe, expect, it } from "vitest";
import { ASSEMBLY_ATTR, Mirror } from "../editor/dom/mirror";
import { start, type History } from "../editor/model/history";
import { parseDesign, serialise, setAttr, type Doc } from "../editor/model/source";
import { adoptIds } from "./adopt";
import { completePrefix } from "./partial";
import { Revealer } from "./reveal";
import { layersOf, statesOf } from "./timeline";
import { EditTrail } from "./trail";

const BLANK = "<!doctype html><html><head></head><body></body></html>";
const PAGE = `<!doctype html><html><head><title>t</title><style>.card{padding:8px}.pay{color:red}</style></head><body>
<header><b>Shop</b></header>
<main class="card"><h1>Pay</h1><p>Total <b>$30</b></p><button class="pay">Go</button></main>
</body></html>`;

function load(html: string): Document {
  const page = document.implementation.createHTMLDocument("");
  page.open();
  page.write(html.replace(/<\/body>\s*<\/html>\s*$/i, ""));
  page.close();
  return page;
}

/** A frame that starts empty and is fed a growing file, the way a design comes in. */
function live() {
  const page = load(BLANK);
  const mirror = new Mirror(page);
  let doc = parseDesign(BLANK);
  expect(mirror.attach(doc)).toBe(true);
  const revealer = new Revealer(page, (id) => mirror.el(id), "#5b56d6");
  const feed = (source: string) => {
    doc = adoptIds(doc, parseDesign(completePrefix(source)));
    mirror.sync(doc);
    const layers = layersOf(doc);
    revealer.layers(layers.map((l) => l.id));
    return layers;
  };
  const state = () => [...page.body.querySelectorAll("*")].map((e) => `${e.localName}:${e.getAttribute(ASSEMBLY_ATTR) ?? "-"}`);
  return { page, mirror, revealer, feed, state, doc: () => doc };
}

describe("a design coming together in its frame", () => {
  it("patches the page as the file grows and never rebuilds what is already there", () => {
    const f = live();
    f.feed(PAGE.slice(0, PAGE.indexOf("<main")));
    const header = f.page.querySelector("header");
    expect(header?.textContent).toBe("Shop");
    f.feed(PAGE.slice(0, PAGE.indexOf("<p>Total")));
    expect(f.page.querySelector("header")).toBe(header);
    expect(f.page.querySelector("h1")?.textContent).toBe("Pay");
    expect(f.page.querySelector("p")).toBeNull();
    f.feed(PAGE);
    expect(f.page.querySelector("header")).toBe(header);
    f.revealer.clear();
    expect(f.page.body.innerHTML.replace(/\s+/g, "")).toBe(load(PAGE).body.innerHTML.replace(/\s+/g, ""));
  });

  it("applies styles as their rules arrive", () => {
    const f = live();
    f.feed(PAGE.slice(0, PAGE.indexOf(".pay{")));
    expect(f.page.querySelector("style")?.textContent).toBe(".card{padding:8px}");
    f.feed(PAGE.slice(0, PAGE.indexOf("<body")));
    expect(f.page.querySelector("style")?.textContent).toBe(".card{padding:8px}.pay{color:red}");
  });

  it("holds new layers back until they are shown, and a sync leaves that alone", () => {
    const f = live();
    f.feed(PAGE.slice(0, PAGE.indexOf("<main")));
    expect(f.state()).toEqual(["header:wait", "b:wait"]);
    f.revealer.show(1, true);
    expect(f.state()).toEqual(["header:in", "b:wait"]);
    expect(f.page.querySelector("header")?.hasAttribute(`${ASSEMBLY_ATTR}-now`)).toBe(true);
    const layers = f.feed(PAGE);
    expect(layers.length).toBe(7);
    expect(f.state().slice(0, 4)).toEqual(["header:in", "b:wait", "main:wait", "h1:wait"]);
    f.revealer.show(4, true);
    expect(f.page.querySelector("header")?.hasAttribute(`${ASSEMBLY_ATTR}-now`)).toBe(false);
    expect(f.page.querySelector("h1")?.hasAttribute(`${ASSEMBLY_ATTR}-now`)).toBe(true);
    f.revealer.show(2, false);
    expect(f.state().slice(0, 4)).toEqual(["header:in", "b:in", "main:wait", "h1:wait"]);
    f.revealer.clear();
    expect(f.state().every((s) => s.endsWith(":-"))).toBe(true);
    expect(f.page.querySelectorAll(`[${ASSEMBLY_ATTR}-now]`).length).toBe(0);
  });

  it("keeps its marks out of the design: a model change does not wipe them and they are never saved", () => {
    const f = live();
    f.feed(PAGE);
    f.revealer.show(3, true);
    const main = layersOf(f.doc())[2]!;
    const next: Doc = setAttr(f.doc(), main.id, "class", "card wide");
    f.mirror.sync(next);
    expect(f.page.querySelector("main")?.getAttribute("class")).toBe("card wide");
    expect(f.page.querySelector("main")?.getAttribute(ASSEMBLY_ATTR)).toBe("in");
    expect(serialise(next)).not.toContain(ASSEMBLY_ATTR);
  });
});

describe("EditTrail", () => {
  const history = (docs: Doc[], index = docs.length - 1): History => ({ ...start(docs[0]!, "Opened", 1000), entries: docs.map((doc, i) => ({ doc, label: i === 0 ? "Opened" : `Edit ${i}`, edits: [], selection: [], at: 1000 + i * 2000 })), index });

  it("saves this session's steps after the ones saved before, from the version they all started from", () => {
    const base = PAGE;
    const earlier = base.replace("Go", "Pay now");
    const a = parseDesign(earlier);
    const button = layersOf(a).find((l) => l.name.startsWith("Button"))!;
    const b = setAttr(a, button.id, "style", "color: blue");
    const trail = new EditTrail({ path: "v1/A.html", html: base, timeline: null }, [{ html: earlier, label: "Button text", t: 0 }]);
    const timeline = trail.timeline(history([a, b]));
    expect(timeline.by).toBe("person");
    expect(timeline.base).toBe("v1/A.html");
    expect(timeline.steps.map((s) => s.label)).toEqual(["Button text", "Edit 1"]);
    expect(timeline.steps[1]!.t).toBeGreaterThan(timeline.steps[0]!.t);
    expect(statesOf(base, timeline.steps)!.at(-1)!.html).toBe(serialise(b));
  });

  it("leaves out undone steps and carries on after the history starts over", () => {
    const a = parseDesign(PAGE);
    const main = layersOf(a)[2]!;
    const b = setAttr(a, main.id, "class", "card b");
    const c = setAttr(b, main.id, "class", "card c");
    const trail = new EditTrail({ path: "v1/A.html", html: PAGE, timeline: null }, []);
    expect(trail.states(history([a, b, c], 1)).length).toBe(1);
    trail.carry(history([a, b, c]));
    const d = setAttr(c, main.id, "class", "card d");
    const states = trail.states(history([c, d]));
    expect(states.map((s) => s.label)).toEqual(["Edit 1", "Edit 2", "Edit 1"]);
    expect(states[2]!.t).toBeGreaterThan(states[1]!.t);
  });
});
