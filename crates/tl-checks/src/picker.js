(function () {
  if (window.__threadlinePicker || window.parent === window) return;
  window.__threadlinePicker = true;
  var on = false;
  var box = null;
  var tag = null;
  var current = null;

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

  function click(e) {
    stop(e);
    var el = target(e) || current;
    if (!el) return;
    var r = el.getBoundingClientRect();
    var text = (el.innerText || el.textContent || "").replace(/\s+/g, " ").trim().slice(0, 200);
    set(false);
    send({ threadline: "pick-capturing" });
    raster(el, r).then(function (png) {
      send({
        threadline: "picked",
        selector: selector(el),
        tag: el.tagName.toLowerCase(),
        text: text,
        box: { x: Math.round(r.left), y: Math.round(r.top), width: Math.round(r.width), height: Math.round(r.height) },
        scroll: { x: Math.round(window.scrollX), y: Math.round(window.scrollY) },
        viewport: { width: window.innerWidth, height: window.innerHeight },
        url: location.href,
        png: png,
      });
    });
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
      hide();
      document.documentElement.style.cursor = "";
    }
  }

  window.addEventListener("message", function (e) {
    if (e.source !== window.parent || !e.data || e.data.threadline !== "pick") return;
    set(!!e.data.on);
  });
  send({ threadline: "ready", url: location.href });
})();
