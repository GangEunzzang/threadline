import { mkdirSync, symlinkSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import { macCalls, pretendMac } from "../lib/mac.mjs";

const FAKES = join(dirname(fileURLToPath(import.meta.url)), "..", "fakes");
const NO_DOCKER = "Without Docker on the PATH";
const DOCKER_OFF = "Docker off in the cloud picker";

// One journey runs with a PATH that has node and git but no docker, the way a Mac without Docker looks.
export const env = ({ work, fakeDir, journey }) => {
  if (journey === DOCKER_OFF) return pretendMac({ fakeDir, tools: ["docker"], apps: ["Docker"], state: { docker: "stopped" } });
  if (journey !== NO_DOCKER) return {};
  const bin = join(work, "no-docker-bin");
  mkdirSync(bin, { recursive: true });
  for (const tool of ["node", "git"]) {
    try {
      symlinkSync(execFileSync("/usr/bin/which", [tool], { encoding: "utf8" }).trim(), join(bin, tool));
    } catch {
      /* already linked */
    }
  }
  return { PATH: `${FAKES}:${bin}:/usr/bin:/bin:/usr/sbin:/sbin`, THREADLINE_TOOL_DIRS: "" };
};

const RAW = /failed to connect to the docker API|dial unix|Cannot connect to the Docker daemon|No such file or directory|os error/i;

async function cloudTool(t, name = "Cloud") {
  await t.tap(t.page.getByRole("button", { name: /^(More|더 보기)$/ }));
  await t.tap(t.page.getByRole("menuitemcheckbox", { name }));
}

async function openCloud(t) {
  await t.open(t.fixture());
  const f = await t.feature("Show the cart count in the header", { build: false });
  await t.goFeature(f.id);
  await cloudTool(t);
  await t.see(t.page.getByRole("heading", { name: "Where should this feature run?" }));
  return f;
}

const docker = (t) => t.page.getByRole("radio", { name: /^Docker/ });

async function providersLoaded(t) {
  await t.until(async () => !(await t.page.getByText("Looking for Docker, gh and other CLIs…").isVisible()), { timeout: 20_000, what: "the providers to load" });
}

// why: the offer to install Docker is made only on macOS.
export const macOnly = [NO_DOCKER];

export default {
  "Pick where a feature runs": async (t) => {
    let ms = 0;
    await t.step("Feature → Cloud", async () => {
      await openCloud(t);
      const started = Date.now();
      await providersLoaded(t);
      ms = Date.now() - started;
    });
    await t.step("Every provider says whether it's ready, calmly", async () => {
      await t.see(t.page.getByRole("radio", { name: /This Mac/ }));
      await t.see(docker(t));
      const providers = await t.rpc("cloud.providers", { repo: t.repo });
      console.log(`       cloud.providers in the UI ${ms} ms: ${providers.map((p) => `${p.id}=${p.ready ? "ready" : p.reason}`).join(" | ")}`);
      const panel = await t.page.locator("main").innerText();
      if (RAW.test(panel)) throw new Error(`raw error text on the panel: ${panel.match(RAW)[0]}`);
      if (await t.page.getByRole("alert").filter({ hasText: /Couldn’t check the providers/ }).isVisible()) throw new Error("the provider list failed");
    });
    await t.step("Start waits for a ready provider", async () => {
      if (await t.page.getByRole("button", { name: "Start in the cloud" }).isEnabled()) throw new Error("Start is on with This Mac picked");
      const d = await t.rpc("cloud.providers", { repo: t.repo }).then((ps) => ps.find((p) => p.id === "docker"));
      if (!d.ready && (await docker(t).isEnabled())) throw new Error("Docker can be picked while it isn't ready");
    });
    await t.step("Cancel closes it", async () => {
      await t.tap(t.page.getByRole("button", { name: "Cancel", exact: true }));
      await t.until(async () => !(await t.page.getByRole("heading", { name: "Where should this feature run?" }).isVisible()), { what: "the panel to close" });
    });
  },

  "Docker installed but not running": async (t) => {
    await t.step("Feature → Cloud", async () => {
      await openCloud(t);
      await providersLoaded(t);
    });
    await t.step("Docker reads as not running, with what to do", async () => {
      const d = (await t.rpc("cloud.providers", { repo: t.repo })).find((p) => p.id === "docker");
      if (d.ready) return;
      const note = await docker(t).innerText();
      if (RAW.test(note)) throw new Error(`raw Docker error: ${note}`);
      await t.see(t.page.getByRole("heading", { name: /^(Docker Desktop is off|Docker isn’t installed)$/ }), 15_000);
      if (/isn’t running|isn’t installed/.test(note)) throw new Error(`the row repeats the card: ${note}`);
    });
    await t.step("Cloud panel in dark", async () => {
      await t.theme("dark");
      await cloudTool(t);
      await providersLoaded(t);
      await t.see(docker(t));
    });
    await t.step("Cloud panel in Korean", async () => {
      await t.lang("ko");
      await cloudTool(t, /^(클라우드|Cloud)$/);
      await t.see(t.page.getByRole("heading", { name: "이 기능을 어디에서 실행할까요?" }));
      await providersLoaded(t);
    });
  },

  [NO_DOCKER]: async (t) => {
    await t.step("Feature → Cloud", async () => {
      await openCloud(t);
      await providersLoaded(t);
    });
    await t.step("Docker says it isn't installed and how to get it", async () => {
      await t.see(t.page.getByText("Docker isn’t installed", { exact: true }), 15_000);
      await t.see(t.page.getByRole("button", { name: "Get Docker Desktop" }));
      const note = await docker(t).innerText();
      if (RAW.test(note)) throw new Error(`raw Docker error: ${note}`);
      if (await docker(t).isEnabled()) throw new Error("Docker can be picked");
    });
  },

  [DOCKER_OFF]: async (t) => {
    await t.step("Feature → Cloud with Docker Desktop off", async () => {
      await openCloud(t);
      await providersLoaded(t);
      await t.see(t.page.getByText("Docker Desktop is off", { exact: true }), 15_000);
      if (await docker(t).isEnabled()) throw new Error("Docker can be picked while it is off");
      if (macCalls(t.fakeDir, "open").length) throw new Error("Docker started without a click");
    });
    await t.step("Start Docker, and Docker can be picked", async () => {
      await t.tap(t.page.getByRole("button", { name: "Start Docker" }));
      await t.see(t.page.getByText(/Starting Docker… \d+ s/), 5_000);
      await t.until(async () => docker(t).isEnabled(), { timeout: 30_000, what: "the Docker row to be ready" });
    });
    await t.step("Korean", async () => {
      await t.lang("ko");
      await t.tap(t.page.getByRole("button", { name: "클라우드", exact: true })).catch(() => undefined);
    });
  },
};
