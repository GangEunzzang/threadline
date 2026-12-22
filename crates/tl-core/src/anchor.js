(function () {
  if (window.__threadlineAnchor) return;

  function esc(s) {
    return window.CSS && CSS.escape ? CSS.escape(s) : String(s).replace(/[^a-zA-Z0-9_-]/g, "\\$&");
  }

  function ours(el) {
    return !!(el && el.hasAttribute && el.hasAttribute("data-threadline-picker"));
  }

  var TEST_IDS = ["data-testid", "data-test-id", "data-test", "data-cy", "data-qa"];

  function part(el) {
    var name = el.tagName.toLowerCase();
    if (el.id && /^[a-zA-Z][\w-]*$/.test(el.id) && !/\d{4,}/.test(el.id) && document.querySelectorAll("#" + esc(el.id)).length === 1) return { text: "#" + esc(el.id), unique: true };
    for (var i = 0; i < TEST_IDS.length; i++) {
      var v = el.getAttribute(TEST_IDS[i]);
      if (v && v.length < 80) {
        var sel = "[" + TEST_IDS[i] + '="' + v.replace(/["\\]/g, "\\$&") + '"]';
        if (document.querySelectorAll(sel).length === 1) return { text: sel, unique: true };
      }
    }
    var classes = Array.prototype.filter
      .call(el.classList, function (c) { return /^[a-zA-Z][\w-]*$/.test(c) && !/\d{3,}/.test(c) && !/^(css|sc|jsx)-/.test(c); })
      .slice(0, 2)
      .map(function (c) { return "." + esc(c); })
      .join("");
    var text = name + classes;
    var parent = el.parentElement;
    if (parent) {
      var same = Array.prototype.filter.call(parent.children, function (c) { return c.tagName === el.tagName; });
      if (same.length > 1) text += ":nth-of-type(" + (same.indexOf(el) + 1) + ")";
    }
    return { text: text, unique: false };
  }

  function selector(el) {
    var parts = [];
    while (el && el.nodeType === 1 && el !== document.body && el !== document.documentElement) {
      var p = part(el);
      parts.unshift(p.text);
      if (p.unique) break;
      el = el.parentElement;
    }
    return parts.join(" > ") || "body";
  }

  function words(el) {
    return (el.innerText || el.textContent || el.getAttribute("aria-label") || el.getAttribute("alt") || el.value || "").replace(/\s+/g, " ").trim().slice(0, 200);
  }

  function rect(el) {
    var r = el.getBoundingClientRect();
    return { x: Math.round(r.left), y: Math.round(r.top), width: Math.max(0, Math.round(r.width)), height: Math.max(0, Math.round(r.height)) };
  }

  function describe(el) {
    return {
      selector: selector(el),
      tag: el.tagName.toLowerCase(),
      text: words(el),
      rect: rect(el),
      scroll_x: Math.round(window.scrollX || 0),
      scroll_y: Math.round(window.scrollY || 0),
      viewport_width: window.innerWidth,
      viewport_height: window.innerHeight,
      url: location.href,
    };
  }

  function at(x, y) {
    var el = document.elementFromPoint(x, y);
    while (el && ours(el)) el = el.parentElement;
    return el && el !== document.documentElement ? el : null;
  }

  // The element a note was pinned to: by its selector when that still names the same thing, else by its words.
  function find(selector, text, tag) {
    var el = null;
    try {
      el = document.querySelector(selector);
    } catch (err) {}
    if (el && (!text || words(el) === text)) return el;
    if (text) {
      var name = tag || (el && el.tagName.toLowerCase()) || "*";
      var same = Array.prototype.filter.call(document.getElementsByTagName(name), function (c) { return !ours(c) && words(c) === text; });
      if (same.length === 1) return same[0];
      if (same.length > 1 && el) return el;
      if (same.length > 1) return null;
    }
    return el;
  }

  function locate(list) {
    return list.map(function (n) {
      var el = find(n.selector, n.text, n.tag);
      var r = el ? rect(el) : null;
      return { id: n.id, rect: r && (r.width > 0 || r.height > 0) ? r : null };
    });
  }

  var FILE_ATTRS = ["data-source", "data-source-file", "data-component-file", "data-sentry-source-file", "data-astro-source-file", "data-v-inspector", "data-loc", "data-insp-path", "data-inspector-relative-path"];
  var NAME_ATTRS = ["data-component", "data-component-name", "data-sentry-component"];

  function fromAttributes(el) {
    var out = { source: null, component: null };
    for (var n = el; n && n.nodeType === 1 && (!out.source || !out.component); n = n.parentElement) {
      if (!out.source) {
        for (var i = 0; i < FILE_ATTRS.length; i++) {
          var v = n.getAttribute(FILE_ATTRS[i]);
          if (v) {
            var line = FILE_ATTRS[i] === "data-inspector-relative-path" ? n.getAttribute("data-inspector-line") : n.getAttribute("data-source-line") || n.getAttribute("data-astro-source-loc");
            out.source = line && !/:\d+/.test(v) ? v + ":" + String(line).split(":")[0] : v;
            break;
          }
        }
      }
      if (!out.component) {
        for (var j = 0; j < NAME_ATTRS.length; j++) {
          var c = n.getAttribute(NAME_ATTRS[j]);
          if (c) {
            out.component = c;
            break;
          }
        }
      }
    }
    return out;
  }

  function fiberOf(el) {
    for (var n = el; n && n.nodeType === 1; n = n.parentElement) {
      for (var k in n) if (k.indexOf("__reactFiber$") === 0 || k.indexOf("__reactInternalInstance$") === 0) return n[k];
    }
    return null;
  }

  function typeName(type) {
    if (!type) return null;
    if (typeof type === "function") return type.displayName || type.name || null;
    if (typeof type === "object") return type.displayName || typeName(type.render) || typeName(type.type) || null;
    return null;
  }

  var BUNDLED = /\/node_modules\/|\/@vite\/|\/@react-refresh|\/@id\/|chrome-extension:|\(native\)|<anonymous>/;

  function frames(stack) {
    var out = [];
    String(stack || "").split("\n").forEach(function (l) {
      var m = l.match(/((?:https?|file|webpack|webpack-internal|rsc):\/\/[^\s()]+?):(\d+):(\d+)\)?\s*$/);
      if (m && !BUNDLED.test(m[1])) out.push({ url: m[1], line: Number(m[2]), column: Number(m[3]) });
    });
    return out;
  }

  // The nearest component React rendered this element in, and where its JSX was written when React kept that.
  function fromReact(el) {
    var out = { source: null, component: null, frame: null };
    var fiber = fiberOf(el);
    for (var f = fiber, hops = 0; f && hops < 60 && (!out.source || !out.component); f = f._debugOwner || f.return, hops++) {
      if (!out.source && f._debugSource && f._debugSource.fileName) out.source = f._debugSource.fileName + (f._debugSource.lineNumber ? ":" + f._debugSource.lineNumber : "");
      if (!out.source && !out.frame && f._debugStack) {
        var list = frames(f._debugStack.stack || f._debugStack);
        if (list.length) out.frame = list[0];
      }
      if (!out.component) {
        var name = typeName(f.type || f.elementType);
        if (name && !/^(Fragment|Suspense|StrictMode|Provider|Consumer)$/.test(name)) out.component = name;
      }
    }
    return out;
  }

  function fromOtherFrameworks(el) {
    for (var n = el; n && n.nodeType === 1; n = n.parentElement) {
      var meta = n.__svelte_meta;
      if (meta && meta.loc && meta.loc.file) return { source: meta.loc.file + (meta.loc.line ? ":" + meta.loc.line : ""), component: null };
      var vue = n.__vueParentComponent;
      if (vue && vue.type && vue.type.__file) return { source: vue.type.__file, component: vue.type.name || vue.type.__name || null };
    }
    return { source: null, component: null };
  }

  var B64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

  function vlq(segment) {
    var out = [];
    var value = 0;
    var shift = 0;
    for (var i = 0; i < segment.length; i++) {
      var digit = B64.indexOf(segment.charAt(i));
      if (digit < 0) return out;
      value += (digit & 31) << shift;
      if (digit & 32) shift += 5;
      else {
        out.push(value & 1 ? -(value >> 1) : value >> 1);
        value = 0;
        shift = 0;
      }
    }
    return out;
  }

  // Where a place in built code (line and column from 1) was written, by a version 3 source map.
  function original(map, line, column) {
    if (!map || typeof map.mappings !== "string" || !map.sources) return null;
    var rows = map.mappings.split(";");
    var source = 0;
    var srcLine = 0;
    var best = null;
    for (var r = 0; r < rows.length && r < line; r++) {
      var col = 0;
      var segments = rows[r] ? rows[r].split(",") : [];
      for (var s = 0; s < segments.length; s++) {
        var v = vlq(segments[s]);
        if (!v.length) continue;
        col += v[0];
        if (v.length < 4) continue;
        source += v[1];
        srcLine += v[2];
        if (r === line - 1 && col <= column - 1) best = { source: source, line: srcLine + 1 };
        else if (r === line - 1 && !best) best = { source: source, line: srcLine + 1 };
      }
    }
    if (!best || map.sources[best.source] == null) return null;
    var name = String(map.sources[best.source]);
    var root = map.sourceRoot ? String(map.sourceRoot).replace(/\/?$/, "/") : "";
    return { file: /^([a-z-]+:)?\/\//.test(name) || name.charAt(0) === "/" ? name : root + name, line: best.line };
  }

  function mapUrl(code) {
    var all = String(code).match(/\/\/[#@]\s*sourceMappingURL=([^\s'"]+)/g);
    var last = all && all.length ? all[all.length - 1].match(/sourceMappingURL=([^\s'"]+)/) : null;
    return last ? last[1] : null;
  }

  function readMap(url, base) {
    if (url.indexOf("data:") === 0) {
      var comma = url.indexOf(",");
      var body = url.slice(comma + 1);
      try {
        var text = /;base64/.test(url.slice(0, comma)) ? decodeURIComponent(escape(atob(body))) : decodeURIComponent(body);
        return Promise.resolve(JSON.parse(text));
      } catch (err) {
        return Promise.resolve(null);
      }
    }
    return fetch(new URL(url, base).href).then(function (r) { return r.ok ? r.json() : null; }, function () { return null; });
  }

  var maps = {};
  function sourceOfFrame(frame) {
    if (!/^https?:/.test(frame.url) || typeof fetch !== "function") return Promise.resolve(frame.url + ":" + frame.line);
    if (!maps[frame.url]) {
      maps[frame.url] = fetch(frame.url)
        .then(function (r) { return r.ok ? r.text() : ""; })
        .then(function (code) {
          var url = mapUrl(code);
          return url ? readMap(url, frame.url) : null;
        })
        .catch(function () { return null; });
    }
    return maps[frame.url].then(function (map) {
      var hit = original(map, frame.line, frame.column);
      if (!hit) return frame.url + ":" + frame.line;
      var file = /^([a-z-]+:)?\/\//.test(hit.file) || hit.file.charAt(0) === "/" ? hit.file : new URL(hit.file, frame.url).href;
      return file + ":" + hit.line;
    });
  }

  // { source, component }: from attributes build tools leave, then React, Svelte and Vue's own records, then source maps.
  function source(el) {
    var a = fromAttributes(el);
    var r = fromReact(el);
    var o = a.source ? { source: null, component: null } : fromOtherFrameworks(el);
    var out = { source: a.source || r.source || o.source, component: a.component || r.component || o.component };
    if (out.source || !r.frame) return Promise.resolve(out);
    var slow = new Promise(function (resolve) { setTimeout(function () { resolve(null); }, 2500); });
    return Promise.race([sourceOfFrame(r.frame), slow]).then(
      function (s) {
        out.source = s || r.frame.url + ":" + r.frame.line;
        return out;
      },
      function () { return out; },
    );
  }

  window.__threadlineAnchor = { selector: selector, describe: describe, at: at, find: find, locate: locate, source: source, words: words, original: original, vlq: vlq, frames: frames, mapUrl: mapUrl, fromAttributes: fromAttributes, fromReact: fromReact };
})();
