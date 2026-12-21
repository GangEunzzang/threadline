import { describe, expect, it } from "vitest";
import { layerOrder } from "../editor/model/layers";
import { parseDesign } from "../editor/model/source";
import { completeCss, completePrefix, isWhole } from "./partial";

const PAGE = `<!doctype html>
<html lang="en">
<head>
  <meta charset="utf-8">
  <title>A · Summary on the right</title>
  <style>
    body { margin: 0; font: 14px/1.5 system-ui; }
    .card { padding: 20px; border-radius: 12px; }
    @media (max-width: 600px) { .card { padding: 8px; } .row { gap: 4px; } }
  </style>
</head>
<body>
  <header class="topbar"><span class="brand">Greengrocer</span></header>
  <main>
    <h1 title="a > b">Pick a slot &amp; pay</h1>
    <svg viewBox="0 0 4 4"><path d="M0 0L4 4"/><g><path d="M1 1"/></g></svg>
    <select><option>Thu<option>Fri</select>
    <p>If a < b then <b>bold</b></p>
    <button class="pay" disabled>Pay $30.50</button>
  </main>
</body>
</html>
`;

describe("completePrefix", () => {
  it("never ends inside a tag, an attribute or a run of text", () => {
    for (let n = 0; n <= PAGE.length; n++) {
      const cut = completePrefix(PAGE.slice(0, n));
      const styled = cut.endsWith("</style>") && !PAGE.startsWith(cut);
      if (!styled) expect(PAGE.startsWith(cut), `at ${n}`).toBe(true);
      expect(/<[a-zA-Z/!][^>]*$/.test(cut), `half tag at ${n}: ${cut.slice(-30)}`).toBe(false);
      if (!styled) expect(cut === "" || cut.endsWith(">") || PAGE[cut.length] === "<", `text cut short at ${n}: ${cut.slice(-30)}`).toBe(true);
    }
  });

  it("grows by whole nodes: every cut parses to a start of the final layer list", () => {
    const whole = layerOrder(parseDesign(PAGE)).length;
    let last = 0;
    for (let n = 0; n <= PAGE.length; n += 7) {
      const count = layerOrder(parseDesign(completePrefix(PAGE.slice(0, n)) || "<html></html>")).length;
      expect(count).toBeGreaterThanOrEqual(last);
      expect(count).toBeLessThanOrEqual(whole);
      last = count;
    }
    expect(layerOrder(parseDesign(completePrefix(PAGE))).length).toBe(whole);
  });

  it("shows an svg, a select and a title only once they are closed", () => {
    const upTo = (mark: string, extra = 0) => completePrefix(PAGE.slice(0, PAGE.indexOf(mark) + extra));
    expect(upTo("</g>")).not.toContain("<svg");
    expect(upTo("</svg>", 6)).toContain("</svg>");
    expect(upTo("<option>Fri")).not.toContain("<select");
    expect(upTo("Summary on")).not.toContain("<title");
    expect(upTo("If a < b then")).toMatch(/<\/select>\s*<p>$/);
  });

  it("applies the style rules that have arrived and closes a block left open", () => {
    const cut = completePrefix(PAGE.slice(0, PAGE.indexOf(".row { gap")));
    expect(cut.endsWith("@media (max-width: 600px) { .card { padding: 8px; }}</style>")).toBe(true);
    expect(completePrefix(PAGE.slice(0, PAGE.indexOf("font: 14px")))).toMatch(/<style><\/style>$/);
    expect(completeCss("a{color:red}b{content:'}';col")).toBe("a{color:red}");
    expect(completeCss("a{color:red}/* } */ b{")).toBe("a{color:red}");
  });

  it("knows a finished document", () => {
    expect(isWhole(PAGE)).toBe(true);
    expect(isWhole(PAGE.slice(0, -9))).toBe(false);
    expect(completePrefix(PAGE)).toBe(PAGE.trimEnd());
  });
});
