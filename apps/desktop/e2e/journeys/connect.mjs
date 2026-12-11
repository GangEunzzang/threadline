import { join } from "node:path";
import { FAKES } from "../lib/paths.mjs";
import { approve, startOauth } from "../fakes/oauth.mjs";

const oauth = await startOauth();

/** Keychain items go to a stand-in `security` in the journey's fake folder; the fake home has no login keychain. */
export const env = ({ journey }) => {
  const vars = {
    PATH: `${join(FAKES, "keychain")}:${FAKES}:${process.env.PATH}`,
    THREADLINE_OAUTH_BASE: oauth.url,
    THREADLINE_OAUTH_PORT: "0",
    THREADLINE_CLIENT_ID_LINEAR: "e2e-linear",
  };
  if (journey === USE_FOUND) vars.LINEAR_API_KEY = "lin_api_e2e";
  return vars;
};

const USE_FOUND = "Use a sign-in already on this Mac";

const SERVICE = { Linear: "linear", GitLab: "gitlab", GitHub: "github" };
/** The service's row in the section opened last; GitHub shows in both Git hosts and Issues. */
const block = (t, title) => t.page.locator(`[data-service="${SERVICE[title]}"]`).first();

async function openSection(t, heading) {
  await t.open(t.fixture());
  await t.nav("Settings");
  const h = t.page.getByRole("heading", { name: heading, exact: true }).first();
  await h.scrollIntoViewIfNeeded();
  await t.see(h);
}

async function lastOpened(t) {
  return t.until(async () => {
    const opened = await t.page.evaluate(() => window.__tl.opened);
    return opened.length && opened[opened.length - 1].url;
  }, { what: "the browser to open" });
}

export default {
  "Sign in to Linear in one click": async (t) => {
    await t.step("Settings → Issues shows Linear with Sign in, and the key form only as a fallback", async () => {
      await openSection(t, "Issues");
      const linear = block(t, "Linear");
      await t.see(linear.getByRole("button", { name: "Sign in", exact: true }));
      await t.tap(linear.getByRole("button", { name: "Paste a key instead" }));
      await t.see(t.page.getByText("Personal API key"));
      await t.tap(linear.getByRole("button", { name: "Hide key form" }));
    });
    await t.step("Sign in opens the browser and waits", async () => {
      await t.tap(block(t, "Linear").getByRole("button", { name: "Sign in", exact: true }));
      await t.see("Finish signing in in your browser.");
    });
    await t.step("Approving in the browser connects the account", async () => {
      const url = await lastOpened(t);
      if (!url.includes("code_challenge_method=S256") || !url.includes("client_id=e2e-linear")) throw new Error(`not a PKCE sign-in: ${url}`);
      const page = await approve(url);
      if (!page.includes("Connected")) throw new Error(`the browser page said: ${page.slice(0, 200)}`);
      await t.see("Ada Lovelace (ada@acme.dev) · Browser sign-in · Acme", 15_000);
      await t.see(block(t, "Linear").getByRole("button", { name: "Disconnect" }));
    });
    await t.step("Dark", async () => {
      await t.theme("dark");
      await t.nav("Settings");
      await t.page.getByRole("heading", { name: "Issues", exact: true }).first().scrollIntoViewIfNeeded();
      await t.see("Ada Lovelace (ada@acme.dev) · Browser sign-in · Acme");
    });
    await t.step("Disconnect", async () => {
      await t.tap(block(t, "Linear").getByRole("button", { name: "Disconnect" }));
      await t.see(block(t, "Linear").getByRole("button", { name: "Sign in", exact: true }));
    });
  },
  [USE_FOUND]: async (t) => {
    await t.step("Linear offers the LINEAR_API_KEY already set", async () => {
      await openSection(t, "Issues");
      await t.see(block(t, "Linear").getByRole("button", { name: "Use LINEAR_API_KEY" }));
    });
    await t.step("One click connects it", async () => {
      await t.tap(block(t, "Linear").getByRole("button", { name: "Use LINEAR_API_KEY" }));
      await t.see("Ada Lovelace (ada@acme.dev) · From LINEAR_API_KEY · Acme");
      const sent = oauth.seen.filter((r) => r.service === "linear" && r.path === "api").pop();
      if (sent?.auth !== "lin_api_e2e") throw new Error(`a personal key goes without Bearer, got "${sent?.auth}"`);
    });
    await t.step("In Korean", async () => {
      await t.lang("ko");
      await t.nav("설정");
      await t.page.getByRole("heading", { name: "이슈", exact: true }).first().scrollIntoViewIfNeeded();
      await t.see("Ada Lovelace (ada@acme.dev) · LINEAR_API_KEY 사용 · Acme");
      await t.see(block(t, "Linear").getByRole("button", { name: "연결 끊기" }));
    });
  },
  "Register GitLab once and sign in": async (t) => {
    await t.step("Git hosts → GitLab asks to set up sign-in once", async () => {
      await openSection(t, "Git hosts");
      await t.tap(block(t, "GitLab").getByRole("button", { name: "Set up sign-in" }));
      await t.see("Register Threadline with GitLab once");
      await t.see("http://127.0.0.1:53117/callback");
      const save = t.page.getByRole("button", { name: "Save and sign in" });
      if (await save.isEnabled()) throw new Error("Save is on before a client ID");
    });
    await t.step("Open GitLab goes to its applications page", async () => {
      await t.tap(t.page.getByRole("button", { name: "Open GitLab" }));
      const url = await lastOpened(t);
      if (url !== "https://gitlab.com/-/user_settings/applications") throw new Error(url);
    });
    await t.step("Save the client ID and sign in", async () => {
      await t.page.getByLabel("Client ID").fill("e2e-gitlab-app");
      await t.tap(t.page.getByRole("button", { name: "Save and sign in" }));
      await t.see("Finish signing in in your browser.");
      const url = await t.until(async () => {
        const u = await lastOpened(t);
        return u.includes("/gitlab/oauth/authorize") && u;
      }, { what: "the GitLab sign-in page" });
      await approve(url);
      await t.see("Grace Hopper (grace) · Browser sign-in", 15_000);
    });
    await t.step("The host list sees the connection", async () => {
      const hosts = await t.rpc("hosts.list", { repo: t.repo });
      const gitlab = hosts.find((h) => h.host === "gitlab");
      if (!gitlab?.connected) throw new Error(JSON.stringify(gitlab));
    });
  },
  "GitHub signs in with a one-time code": async (t) => {
    t.gh({ auth: false });
    await t.step("Git hosts → GitHub offers Sign in with GitHub", async () => {
      await openSection(t, "Git hosts");
      await t.see(block(t, "GitHub").getByRole("button", { name: "Sign in with GitHub" }));
    });
    await t.step("The code shows and the device page opens", async () => {
      await t.tap(block(t, "GitHub").getByRole("button", { name: "Sign in with GitHub" }));
      await t.see(t.page.getByLabel("One-time code"));
      await t.see("E2E0-CODE");
      if ((await lastOpened(t)) !== "https://github.com/login/device") throw new Error("the device page didn't open");
    });
    await t.step("Once approved, the account shows", async () => {
      await t.see("E2E Person (e2e) · GitHub CLI", 15_000);
    });
  },
};
