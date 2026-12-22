// Stands in for the Tauri shell inside a headless browser: `rpc` goes to the harness bridge, daemon events stream back.
(() => {
  // Design previews are sandboxed frames with no origin; they get no Tauri, and an event stream from them is refused.
  if (window !== window.top) return;
  // Terminals draw as DOM rows unless a journey asks for the GPU, so journeys can read what a pane shows.
  try {
    if (localStorage.getItem("threadline.termGpu") === null) localStorage.setItem("threadline.termGpu", "off");
  } catch {
    /* no storage on this page */
  }
  const callbacks = new Map();
  const listeners = new Map();
  let nextId = 1;
  // A reload cuts the calls in flight; WebKit reports each as an access-control error unless they are aborted first.
  const leaving = new AbortController();
  window.addEventListener("pagehide", () => leaving.abort());
  window.addEventListener("beforeunload", () => leaving.abort());
  const post = (url, body) =>
    fetch(url, { method: "POST", body: JSON.stringify(body), signal: leaving.signal }).catch((e) => {
      if (leaving.signal.aborted) return new Promise(() => {});
      throw e;
    });
  const state = (window.__tl = { opened: [], dialogs: [], notifications: [], invoked: [], links: [], copied: null });
  // WebKit has no clipboard permissions to grant, so a journey reads what the app copied from here.
  const write = navigator.clipboard?.writeText?.bind(navigator.clipboard);
  if (write) navigator.clipboard.writeText = (text) => ((state.copied = String(text)), write(text).catch(() => undefined));
  const emit = (event, payload) => {
    for (const [id, l] of listeners) if (l.event === event) callbacks.get(l.handler)?.({ event, id, payload });
  };
  window.__tlEmit = emit;
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: (_event, id) => listeners.delete(id) };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    plugins: {},
    transformCallback(cb, once) {
      const id = nextId++;
      callbacks.set(id, (p) => {
        if (once) callbacks.delete(id);
        return cb?.(p);
      });
      return id;
    },
    unregisterCallback(id) {
      callbacks.delete(id);
    },
    convertFileSrc: (p) => p,
    async invoke(cmd, args = {}) {
      state.invoked.push(cmd);
      switch (cmd) {
        case "rpc": {
          const r = await post("/__tl/rpc", { method: args.method, params: args.params ?? null });
          const msg = await r.json();
          if (msg.ok) return msg.result;
          throw typeof msg.result === "string" ? msg.result : JSON.stringify(msg.result);
        }
        case "daemon_connected":
          return true;
        case "record_crash":
          await post("/__tl/crash", args);
          return null;
        case "update_state":
          return { version: "0.0.0-e2e", prefs: { channel: "stable", auto: false }, source: null };
        case "update_check":
          return { available: false };
        case "tray_set":
          state.tray = args.model;
          return null;
        case "take_links":
          return state.links.splice(0);
        case "voice_status":
          return { available: false, mic: null };
        case "plugin:event|listen": {
          const id = nextId++;
          listeners.set(id, { event: args.event, handler: args.handler });
          if (args.event === "daemon://status") setTimeout(() => emit("daemon://status", { connected: true }), 0);
          return id;
        }
        case "plugin:event|unlisten":
          listeners.delete(args.eventId);
          return null;
        case "plugin:dialog|open":
        case "plugin:dialog|save":
          return state.dialogs.length ? state.dialogs.shift() : null;
        case "plugin:dialog|ask":
        case "plugin:dialog|confirm":
          return true;
        case "plugin:notification|is_permission_granted":
          return true;
        case "plugin:notification|request_permission":
          return "granted";
        case "plugin:notification|notify":
          state.notifications.push(args.options ?? args);
          return null;
        default:
          if (cmd.startsWith("plugin:opener|")) {
            state.opened.push(args);
            return null;
          }
          return null;
      }
    },
  };
  const events = new EventSource("/__tl/events");
  events.onmessage = (m) => emit("daemon://event", JSON.parse(m.data));
})();
