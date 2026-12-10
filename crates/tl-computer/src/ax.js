ObjC.import("CoreGraphics");
ObjC.import("Foundation");

function locked() {
  const d = $.CGSessionCopyCurrentDictionary();
  if (!d) return false;
  const s = ObjC.deepUnwrap(ObjC.castRefToObject(d));
  return !!(s && s.CGSSessionScreenIsLocked);
}

function proc(app) {
  const se = Application("System Events");
  const list = se.processes.whose({ name: app });
  if (list.length > 0) return list[0];
  const byFile = se.processes.whose({ displayedName: app });
  if (byFile.length > 0) return byFile[0];
  throw new Error("NOT_RUNNING");
}

function label(el) {
  let n = "";
  try { n = el.name() || ""; } catch (e) {}
  if (!n) try { n = el.title() || ""; } catch (e) {}
  if (!n) try { n = el.description() || ""; } catch (e) {}
  return String(n);
}

function value(el) {
  try {
    const v = el.value();
    return v === null || v === undefined ? "" : String(v);
  } catch (e) {
    return "";
  }
}

function walk(el, path, depth, out, limit) {
  let kids = [];
  try { kids = el.uiElements(); } catch (e) {}
  for (let i = 0; i < kids.length && out.length < limit; i++) {
    const k = kids[i];
    const p = path.concat([i + 1]);
    let role = "";
    try { role = k.role(); } catch (e) {}
    const name = label(k);
    const v = value(k).slice(0, 60).replace(/\n/g, " ");
    out.push("  ".repeat(depth) + role + (name ? ' "' + name + '"' : "") + (v ? " = " + v : "") + "  [" + p.join(".") + "]");
    if (depth < 7) walk(k, p, depth + 1, out, limit);
  }
}

const PRESSABLE = ["AXButton", "AXMenuItem", "AXMenuButton", "AXPopUpButton", "AXCheckBox", "AXRadioButton", "AXLink", "AXTab", "AXMenuBarItem"];

function find(win, target) {
  if (/^path:/.test(target)) {
    let el = win;
    for (const i of target.slice(5).split(".")) el = el.uiElements[Number(i) - 1];
    return el;
  }
  const want = target.toLowerCase();
  const all = win.entireContents();
  const exact = [];
  let loose = null;
  for (const el of all) {
    const n = label(el).toLowerCase();
    if (!n) continue;
    if (n === want) exact.push(el);
    else if (!loose && n.indexOf(want) >= 0) loose = el;
  }
  // A label and the control it names often share a name; the control is what can be pressed.
  const control = exact.find((el) => {
    let role = "";
    try { role = el.role(); } catch (e) {}
    return PRESSABLE.indexOf(role) >= 0;
  });
  if (control) return control;
  if (exact.length) return exact[0];
  if (loose) return loose;
  throw new Error("NO_ELEMENT");
}

const KEYS = { return: 36, enter: 76, tab: 48, space: 49, delete: 51, escape: 53, esc: 53, left: 123, right: 124, down: 125, up: 126, home: 115, end: 119, pageup: 116, pagedown: 121 };
const MODS = { cmd: "command down", command: "command down", shift: "shift down", alt: "option down", option: "option down", opt: "option down", ctrl: "control down", control: "control down" };

function press(keys) {
  const se = Application("System Events");
  const parts = keys.toLowerCase().split("+").map((s) => s.trim()).filter(Boolean);
  const key = parts.pop();
  const using = parts.map((m) => MODS[m]).filter(Boolean);
  if (KEYS[key] !== undefined) se.keyCode(KEYS[key], using.length ? { using } : {});
  else se.keystroke(key, using.length ? { using } : {});
}

function windowId(app, pid) {
  const list = ObjC.deepUnwrap(ObjC.castRefToObject($.CGWindowListCopyWindowInfo(1 | 16, 0))) || [];
  const mine = list.filter((w) => w.kCGWindowLayer === 0 && (w.kCGWindowOwnerPID === pid || w.kCGWindowOwnerName === app));
  return mine.length ? mine[0].kCGWindowNumber : null;
}

function run(argv) {
  const req = JSON.parse(argv[0]);
  const app = req.app;
  const act = req.action;
  if (locked()) return JSON.stringify({ ok: false, error: "LOCKED" });
  try {
    if (act.do === "open") {
      // The app was started with `open -a`, which also shows a window when it was running without one.
      const shown = () => {
        try { return proc(app).windows.length > 0; } catch (e) { return false; }
      };
      for (let i = 0; i < 60 && !shown(); i++) delay(0.25);
      return JSON.stringify({ ok: true, output: shown() ? app + " is open" : app + " is open with no window" });
    }
    const p = proc(app);
    const pid = p.unixId();
    if (act.do === "shot_id") return JSON.stringify({ ok: true, output: String(windowId(app, pid) || "") });
    if (act.do === "windows") {
      const ws = p.windows().map((w, i) => {
        let pos = [0, 0], size = [0, 0];
        try { pos = w.position(); size = w.size(); } catch (e) {}
        return i + 1 + ". " + label(w) + "  (" + pos.join(",") + " " + size.join("x") + ")";
      });
      return JSON.stringify({ ok: true, output: ws.join("\n") || "No windows" });
    }
    const win = p.windows.length > 0 ? p.windows[0] : null;
    if (act.do === "tree") {
      if (!win) return JSON.stringify({ ok: true, output: "No windows" });
      const out = ['window "' + label(win) + '"'];
      walk(win, [], 1, out, 400);
      return JSON.stringify({ ok: true, output: out.join("\n") });
    }
    if (act.do === "click") {
      const m = /^\s*(\d+)\s*,\s*(\d+)\s*$/.exec(act.target);
      if (m) {
        const pos = win ? win.position() : [0, 0];
        Application("System Events").click({ at: [pos[0] + Number(m[1]), pos[1] + Number(m[2])] });
      } else {
        if (!win) throw new Error("NO_WINDOW");
        const el = find(win, act.target);
        try { el.actions.byName("AXPress").perform(); } catch (e) { el.click(); }
      }
      return JSON.stringify({ ok: true, output: "Clicked " + act.target });
    }
    if (act.do === "type") {
      if (act.target) {
        if (!win) throw new Error("NO_WINDOW");
        const el = find(win, act.target);
        el.value = act.text;
        return JSON.stringify({ ok: true, output: "Set " + act.target });
      }
      Application(app).activate();
      delay(0.2);
      Application("System Events").keystroke(act.text);
      return JSON.stringify({ ok: true, output: "Typed" });
    }
    if (act.do === "key") {
      Application(app).activate();
      delay(0.2);
      press(act.keys);
      return JSON.stringify({ ok: true, output: "Pressed " + act.keys });
    }
    if (act.do === "shot") return JSON.stringify({ ok: true, output: win ? 'Captured "' + label(win) + '"' : "No windows" });
    if (act.do === "quit") {
      // macOS saves documents by itself when an app quits, so each window is closed first: a new document then asks
      // whether to keep it, answered with the button that is neither the default (Keep, Save) nor Cancel.
      Application(app).activate();
      delay(0.2);
      let quitting = false;
      for (let i = 0; i < 80; i++) {
        let still;
        try { still = proc(app); } catch (e) { return JSON.stringify({ ok: true, output: app + " quit without saving" }); }
        let wins = [];
        try { wins = still.windows(); } catch (e) {}
        let sheet = null;
        for (const w of wins) {
          try { sheet = w.uiElements().find((el) => el.role() === "AXSheet") || sheet; } catch (e) {}
        }
        if (sheet) {
          const named = (attr) => { try { return label(sheet.attributes.byName(attr).value()); } catch (e) { return ""; } };
          const keep = [named("AXDefaultButton"), named("AXCancelButton")];
          const buttons = sheet.entireContents().filter((el) => { try { return el.role() === "AXButton"; } catch (e) { return false; } });
          const discard = buttons.find((b) => label(b) && keep.indexOf(label(b)) < 0);
          if (discard) discard.actions.byName("AXPress").perform();
        } else if (wins.length > 0 && !quitting) {
          press("cmd+w");
        } else if (!quitting) {
          press("cmd+q");
          quitting = true;
        }
        delay(0.4);
      }
      return JSON.stringify({ ok: false, error: "NOT_QUIT" });
    }
    return JSON.stringify({ ok: false, error: "UNKNOWN" });
  } catch (e) {
    return JSON.stringify({ ok: false, error: String(e && e.message ? e.message : e) });
  }
}
