// Feature pulse: an example Threadline plugin. No dependencies; needs Node 18 or later.
import net from "node:net";

const socket = net.createConnection(process.env.THREADLINE_SOCKET);
const pending = new Map();
let nextId = 1;
let repo = null;

function call(method, params) {
  const id = nextId++;
  const message = params === undefined ? { id, method } : { id, method, params };
  socket.write(JSON.stringify(message) + "\n");
  return new Promise((resolve, reject) => pending.set(id, { resolve, reject }));
}

let buffer = "";
socket.setEncoding("utf8");
socket.on("data", (chunk) => {
  buffer += chunk;
  for (let at = buffer.indexOf("\n"); at >= 0; at = buffer.indexOf("\n")) {
    const line = buffer.slice(0, at);
    buffer = buffer.slice(at + 1);
    if (!line.trim()) continue;
    const message = JSON.parse(line);
    if (message.event?.kind === "plugin_command") onCommand(message.event);
    else if (pending.has(message.id)) {
      const { resolve, reject } = pending.get(message.id);
      pending.delete(message.id);
      if (message.ok) resolve(message.result);
      else reject(new Error(String(message.result)));
    }
  }
});
socket.on("close", () => process.exit(0));
socket.on("error", (error) => {
  console.error(error.message);
  process.exit(1);
});

function onCommand(event) {
  if (event.repo) repo = event.repo;
  if (event.command === "refresh") refresh().catch(showError);
}

async function refresh() {
  if (!repo) {
    const recent = await call("repo.recent");
    repo = recent[0]?.path ?? null;
  }
  if (!repo) {
    await call("plugin.panel", { nodes: [{ type: "text", text: "Open a repository to see its features.", tone: "muted" }] });
    return;
  }
  const features = await call("features.list", { repo });
  const count = (group) => features.filter((f) => f.group === group).length;
  const waiting = features.filter((f) => f.group === "needs_you").slice(0, 8);
  const name = repo.split("/").pop();
  const nodes = [
    { type: "heading", text: name },
    { type: "stat", label: "Needs you", value: String(count("needs_you")) },
    { type: "stat", label: "In progress", value: String(count("in_progress")) },
    { type: "stat", label: "Shipped", value: String(count("shipped")) },
    { type: "divider" },
  ];
  if (waiting.length > 0) nodes.push({ type: "list", items: waiting.map((f) => ({ title: `${f.id} · ${f.title}`, meta: f.status_line, badge: "Needs you" })) });
  else nodes.push({ type: "text", text: features.length ? "Nothing is waiting on you." : "No features yet.", tone: features.length ? "good" : "muted" });
  nodes.push({ type: "text", text: `Updated ${new Date().toLocaleTimeString()}`, tone: "muted" });
  nodes.push({ type: "button", label: "Refresh", command: "refresh" });
  await call("plugin.panel", { nodes });
}

function showError(error) {
  console.error(error.message);
  call("plugin.panel", { nodes: [{ type: "text", text: error.message, tone: "bad" }, { type: "button", label: "Try again", command: "refresh" }] }).catch(() => undefined);
}

const hello = await call("plugin.hello", { token: process.env.THREADLINE_PLUGIN_TOKEN });
console.error(`connected as ${hello.id} with ${hello.permissions.join(", ")}`);
await refresh().catch(showError);
setInterval(() => refresh().catch(showError), 60_000);
