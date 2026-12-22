// A stand-in Linear workspace over HTTP: one GraphQL endpoint answered by operation name, with the same shapes Linear returns.
// THREADLINE_LINEAR_API points the daemon here, so no journey ever reaches a real workspace.
import { createServer } from "node:http";

export const KEY = "lin_api_e2e";

const STATES = {
  t1: [
    ["s-triage", "Triage", "triage", "#fc7840", 0],
    ["s-back", "Backlog", "backlog", "#bec2c8", 0],
    ["s-todo", "Todo", "unstarted", "#e2e2e2", 1],
    ["s-prog", "In Progress", "started", "#f2c94c", 2],
    ["s-review", "In Review", "started", "#0f783c", 3],
    ["s-done", "Done", "completed", "#5e6ad2", 4],
    ["s-cancel", "Canceled", "canceled", "#95a2b3", 5],
  ],
  t2: [
    ["o-back", "Backlog", "backlog", "#bec2c8", 0],
    ["o-todo", "Todo", "unstarted", "#e2e2e2", 1],
    ["o-prog", "In Progress", "started", "#f2c94c", 2],
    ["o-done", "Done", "completed", "#5e6ad2", 3],
  ],
};

const PEOPLE = [
  { id: "u1", name: "Ada Lovelace", displayName: "ada", email: "ada@acme.dev", avatarUrl: null, active: true },
  { id: "u2", name: "Grace Hopper", displayName: "grace", email: "grace@acme.dev", avatarUrl: null, active: true },
  { id: "u3", name: "Linus Berg", displayName: "linus", email: "linus@acme.dev", avatarUrl: null, active: true },
];

const SEED = [
  // [title, state, priority, assignee, labels, estimate, cycle, project]
  ["Bulk export of orders", "s-prog", 2, "u1", ["l-feat"], 5, "c1", "p1"],
  ["Export fails on orders with no line items", "s-todo", 1, "u1", ["l-bug"], 2, "c1", "p1"],
  ["Retry failed exports automatically", "s-todo", 3, "u2", ["l-feat"], 3, "c1", "p1"],
  ["Show export progress in the toolbar", "s-review", 3, "u1", ["l-feat", "l-design"], 2, "c1", "p1"],
  ["Slow order list above 10k rows", "s-prog", 2, "u3", ["l-bug", "l-perf"], 5, "c1", null],
  ["Empty state for the orders page", "s-back", 4, null, ["l-design"], 1, null, null],
  ["Keyboard shortcuts for the order table", "s-back", 0, null, ["l-feat"], null, null, null],
  ["CSV import for customers", "s-back", 3, "u2", ["l-feat"], 8, null, "p2"],
  ["Customer merge loses notes", "s-todo", 2, "u1", ["l-bug"], 3, null, "p2"],
  ["Audit log for refunds", "s-todo", 3, null, ["l-feat"], 5, "c2", null],
  ["Refund button stays disabled after an error", "s-triage", 0, null, ["l-bug"], null, null, null],
  ["Dark mode contrast on invoices", "s-done", 4, "u1", ["l-design"], 1, "c1", null],
  ["Upgrade the PDF renderer", "s-done", 3, "u3", ["l-chore"], 2, "c1", null],
  ["Remove the legacy export endpoint", "s-cancel", 4, "u2", ["l-chore"], 1, null, "p1"],
  ["Paginate the customers API", "s-review", 2, "u2", ["l-perf"], 3, "c1", "p2"],
  ["Webhook for finished exports", "s-back", 3, null, ["l-feat"], 3, null, "p1"],
];

const iso = (ms) => new Date(ms).toISOString();

/** `key` is the first team's key and `startAt` the number its issues start at, for journeys whose branches already name an issue; `github` says the workspace has Linear's own GitHub integration. */
export function seed({ key = "ABC", startAt = 1, github = false } = {}) {
  const t0 = Date.now() - 2 * 86400e3;
  const world = {
    clock: t0,
    seq: 0,
    viewer: PEOPLE[0],
    organization: { id: "o1", name: "Acme", urlKey: "acme" },
    teams: [
      { id: "t1", key, name: "Product", cyclesEnabled: true, issueEstimationType: "fibonacci", activeCycle: { id: "c1" } },
      { id: "t2", key: "OPS", name: "Platform", cyclesEnabled: false, issueEstimationType: "notUsed", activeCycle: null },
    ],
    people: PEOPLE,
    labels: [
      { id: "l-bug", name: "Bug", color: "#eb5757", team: null },
      { id: "l-feat", name: "Feature", color: "#bb87fc", team: null },
      { id: "l-design", name: "Design", color: "#4ea7fc", team: "t1" },
      { id: "l-perf", name: "Performance", color: "#f2994a", team: "t1" },
      { id: "l-chore", name: "Chore", color: "#95a2b3", team: null },
    ],
    cycles: {
      t1: [
        { id: "c1", number: 12, name: null, startsAt: iso(t0 - 6 * 86400e3), endsAt: iso(t0 + 8 * 86400e3) },
        { id: "c2", number: 13, name: null, startsAt: iso(t0 + 8 * 86400e3), endsAt: iso(t0 + 22 * 86400e3) },
      ],
      t2: [],
    },
    projects: [
      { id: "p1", name: "Exports", color: "#4ea7fc", url: "https://linear.app/acme/project/exports", teams: ["t1"], status: { name: "In Progress", type: "started" } },
      { id: "p2", name: "Customers", color: "#f2c94c", url: "https://linear.app/acme/project/customers", teams: ["t1"], status: { name: "Planned", type: "planned" } },
    ],
    integrations: github ? [{ service: "github" }] : [],
    templates: [
      { id: "tpl1", name: "Bug report", type: "issue", team: { id: "t1" }, templateData: JSON.stringify({ title: "Bug: ", description: "## What happened\n\n## Steps to reproduce\n\n1. \n\n## Expected\n", priority: 2, labelIds: ["l-bug"] }) },
      { id: "tpl2", name: "Feature request", type: "issue", team: null, templateData: JSON.stringify({ title: "", description: "## Problem\n\n## Proposal\n", labelIds: ["l-feat"] }) },
    ],
    issues: [],
    comments: [],
    relations: [],
    attachments: [],
    history: [],
    limitNext: 0,
    retryAfter: 30,
    revoked: false,
    failNext: null,
    seen: [],
  };
  const add = (team, key, [title, state, priority, assignee, labels, estimate, cycle, project]) => {
    world.seq += 1;
    world.clock += 60_000;
    const n = world.issues.filter((i) => i.team.id === team).length + (team === "t1" ? startAt : 1);
    const done = state.endsWith("done") ? iso(world.clock) : null;
    world.issues.push({
      id: `i${world.seq}`, identifier: `${key}-${n}`, number: n, title, description: "", url: `https://linear.app/acme/issue/${key}-${n}`,
      priority, estimate, sortOrder: -world.seq, branchName: `ada/${key.toLowerCase()}-${n}-${title.toLowerCase().replace(/[^a-z0-9]+/g, "-").slice(0, 40)}`, dueDate: null, labelIds: labels,
      createdAt: iso(world.clock), updatedAt: iso(world.clock), completedAt: done, canceledAt: state.endsWith("cancel") ? iso(world.clock) : null, archivedAt: null, trashed: false,
      state: { id: state }, team: { id: team }, assignee: assignee ? { id: assignee } : null, creator: { id: "u2" }, cycle: cycle ? { id: cycle } : null, project: project ? { id: project } : null, parent: null,
    });
    return world.issues.at(-1);
  };
  for (const row of SEED) add("t1", key, row);
  add("t2", "OPS", ["Rotate the staging database password", "o-todo", 2, "u3", ["l-chore"], null, null, null]);
  add("t2", "OPS", ["Alert when the export queue backs up", "o-prog", 1, "u3", ["l-feat"], null, null, null]);
  const first = world.issues[0];
  first.description = "## Why\n\nSupport exports orders one page at a time. They want **everything matching a filter** in one file.\n\n## Scope\n\n- [x] CSV with the visible columns\n- [ ] A background job above 5,000 rows\n- [ ] An email with the link when it is ready\n\n```ts\nexportOrders({ filter, format: \"csv\" });\n```\n";
  world.issues[1].parent = { id: first.id };
  world.issues[2].parent = { id: first.id };
  world.comments.push(
    { id: "c1", body: "Do we cap the file size, or stream it?", createdAt: iso(t0 + 3600e3), editedAt: null, url: `${first.url}#comment-c1`, user: { id: "u2" }, parent: null, issue: first.id },
    { id: "c2", body: "Stream it. The job writes straight to storage.", createdAt: iso(t0 + 2 * 3600e3), editedAt: null, url: `${first.url}#comment-c2`, user: { id: "u1" }, parent: { id: "c1" }, issue: first.id },
  );
  world.relations.push({ id: "r1", type: "blocks", issue: world.issues[4].id, relatedIssue: first.id });
  world.attachments.push({ id: "a1", title: "Export flow", subtitle: "Figma", url: "https://www.figma.com/file/abc/export-flow", sourceType: "figma", createdAt: iso(t0), issue: first.id });
  world.history.push({ id: "h1", createdAt: iso(t0 + 1800e3), actor: { id: "u1" }, fromState: { id: "s-todo" }, toState: { id: "s-prog" }, issue: first.id });
  return world;
}

const ref = (id) => (id ? { id } : null);

function apply(world, issue, input) {
  const before = { state: issue.state.id, assignee: issue.assignee?.id ?? null, priority: issue.priority };
  for (const [k, v] of Object.entries(input)) {
    if (k === "stateId") issue.state = { id: v };
    else if (k === "assigneeId") issue.assignee = ref(v);
    else if (k === "cycleId") issue.cycle = ref(v);
    else if (k === "projectId") issue.project = ref(v);
    else if (k === "parentId") issue.parent = ref(v);
    else if (k === "teamId" || k === "templateId") continue;
    else issue[k] = v;
  }
  const kind = [...Object.values(STATES.t1), ...Object.values(STATES.t2)].find((s) => s[0] === issue.state.id)?.[2];
  issue.completedAt = kind === "completed" ? iso(world.clock) : null;
  issue.canceledAt = kind === "canceled" ? iso(world.clock) : null;
  const h = { id: `h${world.history.length + 1}`, createdAt: iso(world.clock), actor: { id: world.viewer.id }, issue: issue.id };
  if (before.state !== issue.state.id) Object.assign(h, { fromState: { id: before.state }, toState: { id: issue.state.id } });
  if (before.assignee !== (issue.assignee?.id ?? null)) Object.assign(h, { fromAssignee: ref(before.assignee), toAssignee: issue.assignee });
  if (before.priority !== issue.priority) Object.assign(h, { fromPriority: before.priority, toPriority: issue.priority });
  if ("description" in input) h.updatedDescription = true;
  if (Object.keys(h).length > 4) world.history.push(h);
}

function page(world, id) {
  const issue = world.issues.find((i) => i.id === id || i.identifier === id);
  if (!issue) return null;
  const brief = (iid) => {
    const o = world.issues.find((i) => i.id === iid);
    return o ? { id: o.id, identifier: o.identifier, title: o.title } : null;
  };
  return {
    ...issue,
    comments: { nodes: world.comments.filter((c) => c.issue === issue.id) },
    relations: { nodes: world.relations.filter((r) => r.issue === issue.id).map((r) => ({ id: r.id, type: r.type, relatedIssue: brief(r.relatedIssue) })) },
    inverseRelations: { nodes: world.relations.filter((r) => r.relatedIssue === issue.id).map((r) => ({ id: r.id, type: r.type, issue: brief(r.issue) })) },
    attachments: { nodes: world.attachments.filter((a) => a.issue === issue.id) },
    history: { nodes: world.history.filter((h) => h.issue === issue.id) },
  };
}

function answer(world, op, vars) {
  const touch = (issue) => {
    world.clock += 1000;
    issue.updatedAt = iso(world.clock);
  };
  switch (op) {
    case "Viewer":
      return { viewer: world.viewer, organization: world.organization };
    case "Teams":
      return { teams: { nodes: world.teams } };
    case "Team": {
      const id = vars.id;
      return {
        team: {
          id,
          states: { nodes: (STATES[id] ?? []).map(([sid, name, type, color, position]) => ({ id: sid, name, type, color, position })) },
          labels: { nodes: world.labels.filter((l) => l.team === id).map(({ id, name, color }) => ({ id, name, color })) },
          members: { nodes: world.people.map((p) => ({ id: p.id })) },
          cycles: { nodes: world.cycles[id] ?? [] },
        },
      };
    }
    case "Shared":
      return {
        users: { nodes: world.people },
        issueLabels: { nodes: world.labels.filter((l) => !l.team).map(({ id, name, color }) => ({ id, name, color })) },
        projects: { nodes: world.projects.map((p) => ({ ...p, teams: { nodes: p.teams.map((id) => ({ id })) } })) },
        integrations: { nodes: world.integrations },
      };
    case "Issues": {
      const team = vars.filter?.team?.id?.eq;
      const since = vars.filter?.updatedAt?.gte;
      const list = world.issues.filter((i) => i.team.id === team && (!since || i.updatedAt >= since)).sort((a, b) => (a.updatedAt < b.updatedAt ? 1 : -1));
      const from = Number(vars.after ?? 0);
      const end = Math.min(from + (vars.first ?? 50), list.length);
      return { issues: { nodes: list.slice(from, end), pageInfo: { hasNextPage: end < list.length, endCursor: String(end) } } };
    }
    case "Issue":
      return { issue: page(world, vars.id) };
    case "Templates":
      return { templates: world.templates };
    case "IssueUpdate": {
      const issue = world.issues.find((i) => i.id === vars.id);
      if (!issue) return { issueUpdate: { success: false, issue: null } };
      touch(issue);
      apply(world, issue, vars.input);
      return { issueUpdate: { success: true, issue } };
    }
    case "IssueCreate": {
      const team = world.teams.find((t) => t.id === vars.input.teamId);
      if (!team) throw new Error("teamId must be a team in the workspace");
      world.seq += 1;
      world.clock += 1000;
      const n = Math.max(0, ...world.issues.filter((i) => i.team.id === team.id).map((i) => i.number)) + 1;
      const title = vars.input.title ?? "";
      const issue = {
        id: `i${world.seq}`, identifier: `${team.key}-${n}`, number: n, title, description: "", url: `https://linear.app/acme/issue/${team.key}-${n}`,
        priority: 0, estimate: null, sortOrder: -world.seq, branchName: `ada/${team.key.toLowerCase()}-${n}`, dueDate: null, labelIds: [],
        createdAt: iso(world.clock), updatedAt: iso(world.clock), completedAt: null, canceledAt: null, archivedAt: null, trashed: false,
        state: { id: STATES[team.id][team.id === "t1" ? 1 : 0][0] }, team: { id: team.id }, assignee: null, creator: { id: world.viewer.id }, cycle: null, project: null, parent: null,
      };
      world.issues.push(issue);
      apply(world, issue, vars.input);
      return { issueCreate: { success: true, issue } };
    }
    case "CommentCreate": {
      world.seq += 1;
      world.clock += 1000;
      const issue = world.issues.find((i) => i.id === vars.input.issueId);
      const c = { id: `c${world.seq}x`, body: vars.input.body, createdAt: iso(world.clock), editedAt: null, url: `${issue?.url}#comment`, user: { id: world.viewer.id }, parent: ref(vars.input.parentId), issue: vars.input.issueId };
      world.comments.push(c);
      if (issue) touch(issue);
      return { commentCreate: { success: true, comment: c } };
    }
    case "CommentUpdate": {
      const c = world.comments.find((x) => x.id === vars.id);
      if (!c) return { commentUpdate: { success: false, comment: null } };
      world.clock += 1000;
      c.body = vars.input.body;
      c.editedAt = iso(world.clock);
      return { commentUpdate: { success: true, comment: c } };
    }
    case "CommentDelete": {
      const n = world.comments.length;
      world.comments = world.comments.filter((x) => x.id !== vars.id && x.parent?.id !== vars.id);
      return { commentDelete: { success: world.comments.length < n } };
    }
    case "RelationCreate":
      world.relations.push({ id: `r${world.relations.length + 1}x`, type: vars.input.type, issue: vars.input.issueId, relatedIssue: vars.input.relatedIssueId });
      return { issueRelationCreate: { success: true } };
    case "RelationDelete":
      world.relations = world.relations.filter((r) => r.id !== vars.id);
      return { issueRelationDelete: { success: true } };
    case "LinkCreate":
      world.attachments.push({ id: `a${world.attachments.length + 1}x`, title: vars.title ?? vars.url, subtitle: null, url: vars.url, sourceType: "", createdAt: iso(world.clock), issue: vars.issueId });
      return { attachmentLinkURL: { success: true } };
    case "LinkDelete":
      world.attachments = world.attachments.filter((a) => a.id !== vars.id);
      return { attachmentDelete: { success: true } };
    default:
      throw new Error(`unknown operation ${op}`);
  }
}

export async function startLinear(world = seed()) {
  const server = createServer((req, res) => {
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      const json = (status, value, headers = {}) => {
        res.writeHead(status, { "Content-Type": "application/json", ...headers });
        res.end(JSON.stringify(value));
      };
      let asked;
      try {
        asked = JSON.parse(body);
      } catch {
        return json(400, { errors: [{ message: "not JSON" }] });
      }
      const op = asked.operationName;
      const auth = req.headers.authorization ?? "";
      world.seen.push({ op, variables: asked.variables ?? {}, auth });
      if (world.revoked || (auth !== KEY && auth !== "Bearer at-linear")) return json(401, { errors: [{ message: "Authentication required, not authenticated", extensions: { code: "AUTHENTICATION_ERROR" } }] });
      if (world.limitNext > 0) {
        world.limitNext -= 1;
        return json(400, { errors: [{ message: "Rate limit exceeded", extensions: { code: "RATELIMITED" } }] }, { "Retry-After": String(world.retryAfter) });
      }
      if (world.failNext && (world.failNext === op || world.failNext === "*")) {
        world.failNext = null;
        return json(200, { errors: [{ message: "Entity not found", extensions: { code: "INVALID_INPUT", userPresentableMessage: "Linear could not save that change." } }] });
      }
      if (!asked.query?.includes(op)) return json(400, { errors: [{ message: `operation ${op} is not in the document` }] });
      try {
        json(200, { data: answer(world, op, asked.variables ?? {}) });
      } catch (e) {
        json(200, { errors: [{ message: String(e.message ?? e) }] });
      }
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address();
  server.unref();
  return {
    url: `http://127.0.0.1:${port}/graphql`,
    world,
    issue: (key) => world.issues.find((i) => i.identifier === key),
    /** What a teammate does in Linear itself. */
    teammate(key, input) {
      const issue = world.issues.find((i) => i.identifier === key);
      world.clock += 1000;
      issue.updatedAt = iso(world.clock);
      const me = world.viewer;
      world.viewer = PEOPLE[1];
      apply(world, issue, input);
      world.viewer = me;
    },
    asked: (op) => world.seen.filter((s) => s.op === op),
    close: () => server.close(),
  };
}
