# Plugins

A plugin is a program Threadline starts next to its background service. It talks to the service over the same JSON-RPC connection the app uses, but only with the methods its permissions open, and it can add commands to ⌘K and a panel to the sidebar. Nothing a plugin sends runs inside the app: panels are described as data and drawn with the app's own components.

Plugins run as you, like any program you start. Permissions limit what Threadline answers; they don't sandbox the process. Add only plugins you trust.

An example ships with the app: [examples/plugins/feature-pulse](../examples/plugins/feature-pulse). **Settings → Plugins → Add the example** installs it.

## Add one

1. Put the plugin in a folder with a `threadline-plugin.json`.
2. **Settings → Plugins → Add a plugin…** and pick the folder. It's added switched off, with its permissions listed.
3. Turn it on. Threadline starts the command in the folder; the row says **Running** once it connected, or **Stopped** with its last output when it exits. A plugin that exits is started again up to three times.

The list of added plugins is kept in `plugins.json` in the app data folder. Removing a plugin you added from your own folder leaves the folder alone; removing the example deletes its copy.

## The manifest

```json
{
  "id": "feature-pulse",
  "name": "Feature pulse",
  "version": "1.0.0",
  "description": "Counts features by state and lists the ones waiting on you.",
  "command": "node",
  "args": ["index.mjs"],
  "permissions": ["features.read", "panel", "commands"],
  "commands": [{ "id": "refresh", "title": "Refresh feature pulse" }],
  "panel": { "title": "Feature pulse" }
}
```

| Field | |
|---|---|
| `id` | Lowercase letters, digits and `-`. One plugin per id. |
| `name`, `version`, `description` | Shown in Settings. |
| `command`, `args` | What to run, in the plugin's folder, found on your login shell's `PATH`. |
| `permissions` | What the plugin may do; see below. Unknown permissions are refused. |
| `commands` | ⌘K entries. Needs the `commands` permission. |
| `panel` | A sidebar panel with this title. Needs the `panel` permission. |

### Permissions

| Permission | Opens |
|---|---|
| `features.read` | `repo.recent`, `features.list`, `feature.get` |
| `runs.read` | `repo.recent`, `runs.list` |
| `panel` | `plugin.panel` |
| `commands` | Commands in ⌘K (received as events; no methods) |

Every plugin may call `plugin.hello` and `daemon.info`. Any other method answers `"<method> isn't allowed for <id>; add the permission to its manifest"`.

## Talking to Threadline

Threadline starts the command with three variables:

| Variable | |
|---|---|
| `THREADLINE_SOCKET` | The background service's Unix socket. |
| `THREADLINE_PLUGIN_TOKEN` | A token made for this start of this plugin. |
| `THREADLINE_PLUGIN_ID` | The manifest's `id`. |

Connect to the socket and send one JSON object per line. Each request has an `id` (a number you choose), a `method` and, if the method takes any, `params`:

```json
{"id":1,"method":"plugin.hello","params":{"token":"…"}}
```

Replies carry the same `id`:

```json
{"id":1,"ok":true,"result":{"id":"feature-pulse","permissions":["features.read","panel","commands"]}}
```

`ok: false` puts the error text in `result`. **Say hello first**: until then the connection isn't a plugin's. After it, the connection is scoped to the plugin's permissions, and the app's own events (thread updates, terminal output) are not sent to it. Threadline treats the plugin as running once it says hello; one that hasn't within 15 seconds is stopped.

### Methods

| Method | Params | Result |
|---|---|---|
| `plugin.hello` | `{ token }` | `{ id, permissions }` |
| `plugin.panel` | `{ nodes: UiNode[] }` | `null`. Replaces what the panel shows. |
| `repo.recent` | — | Repositories opened in Threadline, newest first: `{ path, name, branch }[]` |
| `features.list` | `{ repo }` | Every feature of the repository (`id`, `title`, `group`: `needs_you` / `in_progress` / `shipped`, `status_line`, `stages`, …) |
| `feature.get` | `{ repo, id }` | One feature, the same shape |
| `runs.list` | `{ repo }` | Agent runs with agent, purpose, start, duration, cost and result |

The shapes are the generated TypeScript types in [`packages/api-client/src/generated`](../packages/api-client/src/generated) (`FeatureView`, `RunRecord`, `UiNode`).

### Commands

When someone runs one of the plugin's commands from ⌘K or a panel button, the plugin's connection gets an event:

```json
{"event":{"kind":"plugin_command","command":"refresh","repo":"/Users/me/shop","feature":"FEAT-4"}}
```

`repo` is the repository open in the window and `feature` the feature on screen, when there is one. Events have no `id`; tell them from replies by the `event` key.

### Panels

A panel is a list of nodes. They are checked before they show: at most 200 items (a list counts each of its items), text up to 600 characters, and buttons only for commands the manifest declares.

| Node | Shows |
|---|---|
| `{ "type": "heading", "text": "…" }` | A heading |
| `{ "type": "text", "text": "…", "tone": "normal" \| "muted" \| "good" \| "bad" }` | A paragraph; `tone` is optional |
| `{ "type": "stat", "label": "Open", "value": "4" }` | A figure; stats next to each other form a row |
| `{ "type": "list", "items": [{ "title": "…", "meta": "…", "badge": "…" }] }` | Rows; `meta` and `badge` are optional |
| `{ "type": "button", "label": "Refresh", "command": "refresh" }` | Runs one of the plugin's commands |
| `{ "type": "divider" }` | A line |

The panel shows in the sidebar under **Plugins**, and its title in ⌘K.

## A minimal plugin

```js
import net from "node:net";

const socket = net.createConnection(process.env.THREADLINE_SOCKET);
let next = 1;
const send = (method, params) => socket.write(JSON.stringify({ id: next++, method, params }) + "\n");

send("plugin.hello", { token: process.env.THREADLINE_PLUGIN_TOKEN });
send("plugin.panel", { nodes: [{ type: "heading", text: "Hello from a plugin" }] });
socket.on("close", () => process.exit(0));
```

Exit when the socket closes, so the plugin ends with the background service.
