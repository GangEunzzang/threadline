(function () {
  if (window.__threadlinePicker || window.parent === window) return;
  window.__threadlinePicker = true;
  var on = false;
  var box = null;
  var tag = null;
  var current = null;
  var noting = false;
  var held = null;
  var heldRect = "";
  var pins = [];
  var marks = {};
  var ticking = null;
  var anchor = window.__threadlineAnchor;

  function send(msg) {
    msg.threadline = msg.threadline || "picker";
    window.parent.postMessage(msg, "*");
  }

  function esc(s) {
    return window.CSS && CSS.escape ? CSS.escape(s) : s.replace(/[^a-zA-Z0-9_-]/g, "\\$&");
  }

  function part(el) {
    var name = el.tagName.toLowerCase();
    if (el.id && document.querySelectorAll("#" + esc(el.id)).length === 1) return { text: "#" + esc(el.id), unique: true };
    var classes = Array.prototype.filter
      .call(el.classList, function (c) { return /^[a-zA-Z][\w-]*$/.test(c) && !/\d{3,}/.test(c); })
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

  function ensure() {
    if (box) return;
    box = document.createElement("div");
    box.setAttribute("data-threadline-picker", "");
    box.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;border:2px solid #7c5cff;background:rgba(124,92,255,.12);border-radius:3px;transition:all 60ms ease-out;display:none";
    tag = document.createElement("div");
    tag.setAttribute("data-threadline-picker", "");
    tag.style.cssText = "position:fixed;z-index:2147483647;pointer-events:none;background:#7c5cff;color:#fff;font:500 11px/1.4 -apple-system,system-ui,sans-serif;padding:2px 6px;border-radius:4px;white-space:nowrap;max-width:60vw;overflow:hidden;text-overflow:ellipsis;display:none";
    document.documentElement.appendChild(box);
    document.documentElement.appendChild(tag);
  }

  function show(el) {
    current = el;
    var r = el.getBoundingClientRect();
    box.style.display = "block";
    box.style.left = r.left - 2 + "px";
    box.style.top = r.top - 2 + "px";
    box.style.width = r.width + 4 + "px";
    box.style.height = r.height + 4 + "px";
    tag.style.display = "block";
    tag.textContent = part(el).text + "  " + Math.round(r.width) + "×" + Math.round(r.height);
    tag.style.left = Math.max(0, r.left) + "px";
    tag.style.top = (r.top > 22 ? r.top - 22 : r.bottom + 4) + "px";
  }

  function hide() {
    current = null;
    if (box) box.style.display = "none";
    if (tag) tag.style.display = "none";
  }

  function target(e) {
    var el = document.elementFromPoint(e.clientX, e.clientY);
    return el && !el.hasAttribute("data-threadline-picker") ? el : null;
  }

  function move(e) {
    var el = target(e);
    if (el && el !== current) show(el);
  }

  function stop(e) {
    e.preventDefault();
    e.stopPropagation();
    if (e.stopImmediatePropagation) e.stopImmediatePropagation();
  }

  var defaults = {};
  function defaultsFor(tag) {
    if (defaults[tag]) return defaults[tag];
    var probe = document.createElement(tag);
    var holder = document.createElement("div");
    holder.setAttribute("data-threadline-picker", "");
    holder.style.cssText = "position:absolute;visibility:hidden;pointer-events:none;left:-9999px;top:0";
    holder.appendChild(probe);
    document.documentElement.appendChild(holder);
    var cs = getComputedStyle(probe);
    var map = {};
    for (var i = 0; i < cs.length; i++) map[cs[i]] = cs.getPropertyValue(cs[i]);
    holder.remove();
    defaults[tag] = map;
    return map;
  }

  function copyStyles(src, dst, budget) {
    if (src.nodeType !== 1) return;
    if (--budget.left < 0) throw new Error("too many elements");
    var tag = src.tagName.toLowerCase();
    if (tag === "script" || tag === "noscript") return dst.remove();
    var cs = getComputedStyle(src);
    var base = defaultsFor(tag);
    var css = "";
    for (var i = 0; i < cs.length; i++) {
      var p = cs[i];
      var v = cs.getPropertyValue(p);
      if (base[p] !== v) css += p + ":" + v + ";";
    }
    dst.setAttribute("style", css);
    if (tag === "img") {
      try {
        var c = document.createElement("canvas");
        c.width = src.naturalWidth;
        c.height = src.naturalHeight;
        c.getContext("2d").drawImage(src, 0, 0);
        dst.setAttribute("src", c.toDataURL());
      } catch (err) {}
      dst.removeAttribute("srcset");
    } else if (tag === "input") {
      dst.setAttribute("value", src.value);
      if (src.checked) dst.setAttribute("checked", "");
    } else if (tag === "textarea") {
      dst.textContent = src.value;
    }
    var a = src.childNodes;
    var b = dst.childNodes;
    for (var j = a.length - 1; j >= 0; j--) if (b[j]) copyStyles(a[j], b[j], budget);
  }

  function backdrop(el) {
    for (var n = el; n && n.nodeType === 1; n = n.parentElement) {
      var bg = getComputedStyle(n).backgroundColor;
      if (bg && bg !== "transparent" && !/,\s*0\)$/.test(bg)) return bg;
    }
    return "#fff";
  }

  // Draws the element as it looks right now (open menus, typed text); null when the page can't draw itself.
  function raster(el, r) {
    return new Promise(function (resolve) {
      try {
        if (r.width < 1 || r.height < 1 || r.width * r.height > 4000000) return resolve(null);
        var clone = el.cloneNode(true);
        copyStyles(el, clone, { left: 3000 });
        clone.style.margin = "0";
        clone.style.position = "relative";
        clone.style.left = clone.style.top = clone.style.right = clone.style.bottom = "auto";
        clone.style.transform = "none";
        clone.style.boxSizing = "border-box";
        clone.style.width = r.width + "px";
        clone.style.height = r.height + "px";
        var w = Math.ceil(r.width);
        var h = Math.ceil(r.height);
        var html = new XMLSerializer().serializeToString(clone);
        var svg = '<svg xmlns="http://www.w3.org/2000/svg" width="' + w + '" height="' + h + '"><foreignObject x="0" y="0" width="100%" height="100%"><div xmlns="http://www.w3.org/1999/xhtml">' + html + "</div></foreignObject></svg>";
        var img = new Image();
        var done = false;
        var finish = function (v) {
          if (!done) {
            done = true;
            resolve(v);
          }
        };
        setTimeout(function () { finish(null); }, 4000);
        img.onerror = function () { finish(null); };
        img.onload = function () {
          try {
            var scale = Math.min(2, window.devicePixelRatio || 1);
            var c = document.createElement("canvas");
            c.width = Math.round(w * scale);
            c.height = Math.round(h * scale);
            var ctx = c.getContext("2d");
            ctx.scale(scale, scale);
            ctx.fillStyle = backdrop(el);
            ctx.fillRect(0, 0, w, h);
            ctx.drawImage(img, 0, 0, w, h);
            finish(c.toDataURL("image/png"));
          } catch (err) {
            finish(null);
          }
        };
        img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
      } catch (err) {
        resolve(null);
      }
    });
  }

  function boxOf(r) {
    return { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) };
  }

  function click(e) {
    stop(e);
    var el = target(e) || current;
    if (!el) return;
    var r = el.getBoundingClientRect();
    var text = (el.innerText || el.textContent || "").replace(/\s+/g, " ").trim().slice(0, 200);
    set(false);
    if (noting && anchor) return note(el, r);
    send({ threadline: "pick-capturing" });
    raster(el, r).then(function (png) {
      send({
        threadline: "picked",
        selector: selector(el),
        tag: el.tagName.toLowerCase(),
        text: text,
        box: boxOf(r),
        scroll: { x: Math.round(window.scrollX), y: Math.round(window.scrollY) },
        viewport: { width: window.innerWidth, height: window.innerHeight },
        url: location.href,
        png: png,
      });
    });
  }

  // A click while annotating: the element stays outlined while the person writes, and its picture follows.
  function note(el, r) {
    var token = String(Date.now()) + Math.random().toString(36).slice(2, 8);
    var described = anchor.describe(el);
    hold(el);
    anchor.source(el).then(
      function (found) { return found; },
      function () { return { source: null, component: null }; },
    ).then(function (found) {
      described.source = found.source;
      described.component = found.component;
      send({ threadline: "note-picked", token: token, anchor: described });
    });
    raster(el, r).then(function (png) {
      send({ threadline: "note-shot", token: token, png: png });
    });
  }

  function hold(el) {
    held = el;
    heldRect = "";
    if (el) {
      ensure();
      show(el);
    } else if (!on) hide();
    track();
  }

  function mark(id) {
    if (marks[id]) return marks[id];
    var m = document.createElement("div");
    m.setAttribute("data-threadline-picker", "");
    m.setAttribute("aria-hidden", "true");
    m.textContent = String(id);
    m.style.cssText = "position:fixed;z-index:2147483646;pointer-events:none;min-width:18px;height:18px;box-sizing:border-box;padding:0 5px;border-radius:9px 9px 9px 2px;background:#7c5cff;color:#fff;font:600 11px/18px -apple-system,system-ui,sans-serif;text-align:center;box-shadow:0 0 0 1.5px #fff,0 2px 6px rgba(0,0,0,.25);display:none";
    document.documentElement.appendChild(m);
    marks[id] = m;
    return m;
  }

  function here() {
    return location.pathname.replace(/\/+$/, "") || "/";
  }

  function place() {
    if (held) {
      if (!held.isConnected) {
        held = null;
        hide();
        send({ threadline: "note-held", rect: null });
      } else {
        show(held);
        var now = JSON.stringify(boxOf(held.getBoundingClientRect()));
        if (now !== heldRect) {
          heldRect = now;
          send({ threadline: "note-held", rect: JSON.parse(now) });
        }
      }
    }
    var seen = {};
    for (var i = 0; i < pins.length; i++) {
      var n = pins[i];
      seen[n.id] = true;
      var el = anchor && (!n.path || n.path === here()) ? anchor.find(n.selector, n.text, n.tag) : null;
      var r = el ? el.getBoundingClientRect() : null;
      var m = mark(n.id);
      if (!r || (r.width === 0 && r.height === 0)) m.style.display = "none";
      else {
        m.style.display = "block";
        m.style.left = Math.max(2, r.left - 10) + "px";
        m.style.top = Math.max(2, r.top - 15) + "px";
      }
    }
    for (var id in marks) {
      if (!seen[id]) {
        marks[id].remove();
        delete marks[id];
      }
    }
  }

  function track() {
    var busy = held || pins.length > 0;
    if (busy && !ticking) {
      ticking = setInterval(place, 400);
      window.addEventListener("scroll", place, true);
      window.addEventListener("resize", place);
    } else if (!busy && ticking) {
      clearInterval(ticking);
      ticking = null;
      window.removeEventListener("scroll", place, true);
      window.removeEventListener("resize", place);
    }
    place();
  }

  function key(e) {
    if (e.key === "Escape") {
      stop(e);
      set(false);
      send({ threadline: "pick-cancel" });
    }
  }

  function set(value) {
    if (value === on) return;
    on = value;
    var method = on ? "addEventListener" : "removeEventListener";
    document[method]("mousemove", move, true);
    document[method]("click", click, true);
    document[method]("mousedown", stop, true);
    document[method]("mouseup", stop, true);
    document[method]("keydown", key, true);
    if (on) {
      ensure();
      document.documentElement.style.cursor = "crosshair";
    } else {
      if (!held) hide();
      document.documentElement.style.cursor = "";
    }
  }

  function fmt(a) {
    try {
      if (a instanceof Error) return a.stack || String(a);
      if (a && typeof a === "object") return JSON.stringify(a);
    } catch (err) {}
    return String(a);
  }

  function short(url) {
    return String(url).replace(location.origin, "");
  }

  function caller(depth) {
    var frame = (new Error().stack || "").split("\n").filter(function (l) { return l && l !== "Error"; })[depth] || "";
    var m = frame.match(/(https?:\/\/[^\s()]+?):(\d+)(?::\d+)?\)?$/);
    if (!m) return "";
    var file = m[1].split(/[?#]/)[0].split("/").pop();
    return (file || "page") + ":" + m[2];
  }

  function report(level, text, source) {
    send({ threadline: "console", level: level, text: String(text).slice(0, 2000), source: source || "" });
  }

  ["log", "info", "warn", "error", "debug"].forEach(function (level) {
    var original = console[level];
    if (typeof original !== "function") return;
    console[level] = function () {
      try {
        report(level === "debug" ? "log" : level, Array.prototype.map.call(arguments, fmt).join(" "), caller(2));
      } catch (err) {}
      return original.apply(console, arguments);
    };
  });

  window.addEventListener(
    "error",
    function (e) {
      if (e.target && e.target !== window && e.target.tagName) {
        report("error", "Failed to load " + short(e.target.src || e.target.href || e.target.tagName.toLowerCase()), "network");
      } else if (e.message) {
        report("error", e.message, (e.filename || "").split("/").pop() + (e.lineno ? ":" + e.lineno : ""));
      }
    },
    true,
  );
  window.addEventListener("unhandledrejection", function (e) {
    report("error", "Unhandled rejection: " + fmt(e.reason), "");
  });

  function failed(method, url, status, body) {
    report("error", String(method || "GET").toUpperCase() + " " + short(url) + " " + status + (body ? " — " + String(body).slice(0, 300) : ""), "network");
  }

  if (window.fetch) {
    var originalFetch = window.fetch;
    window.fetch = function (input, init) {
      var method = (init && init.method) || (input && input.method) || "GET";
      var url = typeof input === "string" ? input : (input && input.url) || String(input);
      return originalFetch.apply(this, arguments).then(
        function (r) {
          if (r.status >= 400) {
            r.clone().text().then(function (t) { failed(method, url, r.status, t); }, function () { failed(method, url, r.status, ""); });
          }
          return r;
        },
        function (err) {
          failed(method, url, "failed", err && err.message);
          throw err;
        },
      );
    };
  }

  var xhrOpen = XMLHttpRequest.prototype.open;
  XMLHttpRequest.prototype.open = function (method, url) {
    var xhr = this;
    xhr.addEventListener("loadend", function () {
      if (xhr.status >= 400 || xhr.status === 0) failed(method, url, xhr.status || "failed", typeof xhr.response === "string" ? xhr.response : "");
    });
    return xhrOpen.apply(this, arguments);
  };

  function where() {
    send({ threadline: "location", url: location.href, title: document.title });
  }

  ["pushState", "replaceState"].forEach(function (name) {
    var original = history[name];
    history[name] = function () {
      var out = original.apply(this, arguments);
      where();
      return out;
    };
  });
  window.addEventListener("popstate", where);
  window.addEventListener("hashchange", where);
  window.addEventListener("load", where);

  window.addEventListener("message", function (e) {
    if (e.source !== window.parent || !e.data) return;
    if (e.data.threadline === "pick") {
      noting = !!e.data.note;
      if (e.data.on) hold(null);
      set(!!e.data.on);
    } else if (e.data.threadline === "note-hold" && !e.data.on) hold(null);
    else if (e.data.threadline === "notes" && Array.isArray(e.data.list)) {
      pins = e.data.list.filter(function (n) { return n && typeof n.selector === "string"; }).slice(0, 200);
      track();
    }
    else if (e.data.threadline === "nav" && e.data.reload) location.reload();
    else if (e.data.threadline === "nav" && typeof e.data.go === "number") history.go(e.data.go);
  });
  send({ threadline: "ready", url: location.href });
})();
