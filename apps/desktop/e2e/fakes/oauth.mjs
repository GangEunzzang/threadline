// A stand-in OAuth server for every service: /{service}/oauth/authorize sends the browser straight back with a code,
// /{service}/oauth/token trades it for tokens, and /{service}/api says who signed in. Nothing reaches a real account.
import { createServer } from "node:http";

const PEOPLE = {
  linear: { data: { viewer: { name: "Ada Lovelace", email: "ada@acme.dev", avatarUrl: null }, organization: { name: "Acme" } } },
  gitlab: { name: "Grace Hopper", username: "grace", avatar_url: null },
  gitea: { full_name: "Linus", login: "linus", avatar_url: null },
  bitbucket: { display_name: "Barbara Liskov", username: "barbara", links: { avatar: { href: null } } },
};

export async function startOauth() {
  const seen = [];
  const server = createServer((req, res) => {
    const url = new URL(req.url, "http://x");
    const [, service, ...rest] = url.pathname.split("/");
    const path = rest.join("/");
    let body = "";
    req.on("data", (d) => (body += d));
    req.on("end", () => {
      seen.push({ method: req.method, service, path, body, auth: req.headers.authorization ?? "" });
      const json = (status, value) => {
        res.writeHead(status, { "Content-Type": "application/json" });
        res.end(JSON.stringify(value));
      };
      if (path === "oauth/authorize") {
        const back = new URL(url.searchParams.get("redirect_uri"));
        back.searchParams.set("code", `code-${service}`);
        back.searchParams.set("state", url.searchParams.get("state"));
        res.writeHead(302, { Location: back.toString() });
        return res.end();
      }
      if (path === "oauth/token") {
        const form = new URLSearchParams(body);
        if (form.get("grant_type") === "authorization_code" && (form.get("code") !== `code-${service}` || !form.get("code_verifier"))) return json(400, { error: "invalid_grant" });
        return json(200, { access_token: `at-${service}`, refresh_token: `rt-${service}`, expires_in: 86400, token_type: "Bearer" });
      }
      if (path.startsWith("api") && PEOPLE[service]) return json(200, PEOPLE[service]);
      json(404, { message: `no route ${url.pathname}` });
    });
  });
  await new Promise((r) => server.listen(0, "127.0.0.1", r));
  const { port } = server.address();
  server.unref();
  return { url: `http://127.0.0.1:${port}`, seen, close: () => server.close() };
}

/** What the browser does once the person approves: follow the sign-in page back to Threadline. */
export async function approve(url) {
  const first = await fetch(url, { redirect: "manual" });
  const back = first.headers.get("location");
  if (!back) throw new Error(`the sign-in page didn't send the browser back (${first.status})`);
  const page = await fetch(back);
  return page.text();
}
