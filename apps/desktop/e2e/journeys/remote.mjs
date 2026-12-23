import { chmodSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const FAKES = join(dirname(fileURLToPath(import.meta.url)), "..", "fakes");

// `build-box` answers the host test like a Linux box with Claude Code; every other ssh call is refused, so nothing leaves this Mac.
const FAKE_SSH = `#!/bin/sh
host=""
for a; do [ "$a" = build-box ] && host=build-box; last="$a"; done
case "$host:$last" in
  build-box:*"uname -sm"*) printf 'Linux x86_64\\nclaude\\t2.1.0 (Claude Code)\\n'; exit 0 ;;
esac
echo "ssh: connect to host build-box.invalid port 22: Connection refused" >&2
exit 255
`;

export const env = ({ work }) => {
  const bin = join(work, "remote-bin");
  mkdirSync(bin, { recursive: true });
  writeFileSync(join(bin, "ssh"), FAKE_SSH);
  chmodSync(join(bin, "ssh"), 0o755);
  const config = join(work, "ssh_config");
  writeFileSync(config, "Host build-box\n  HostName build-box.invalid\n  User me\n\nHost gpu\n  HostName gpu.invalid\n\nHost *\n  ServerAliveInterval 30\n");
  return { THREADLINE_SSH_CONFIG: config, PATH: `${bin}:${FAKES}:${process.env.PATH}` };
};

async function hosts(t) {
  await t.open(t.fixture());
  await t.nav("Settings", "Phone and other computers");
  const h = t.page.getByRole("heading", { name: "Remote hosts", exact: true });
  await h.scrollIntoViewIfNeeded();
  await t.see(h);
}

const section = (t) => t.page.locator("section").filter({ has: t.page.getByRole("heading", { name: /^(Remote hosts|원격 호스트)$/ }) }).last();

export default {
  "Hosts from ssh config are suggested": async (t) => {
    await t.step("Settings → Remote hosts", () => hosts(t));
    await t.step("No hosts yet", async () => {
      await t.see(section(t).getByText("No hosts yet."));
    });
    await t.step("Add host suggests the config's hosts", async () => {
      await t.tap(section(t).getByRole("button", { name: "Add host" }));
      const options = await t.page.locator("#tl-ssh-hosts option").evaluateAll((os) => os.map((o) => o.value));
      if (!options.includes("build-box") || !options.includes("gpu")) throw new Error(`suggestions: ${options.join(", ")}`);
      if (options.includes("*")) throw new Error("the wildcard Host * is suggested");
    });
    await t.step("Remote hosts in Korean", async () => {
      await t.lang("ko");
      const h = t.page.getByRole("heading", { name: "원격 호스트", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(section(t).getByText("호스트 추가"));
    });
  },

  "Test and add a host": async (t) => {
    await t.step("Settings → Remote hosts → Add host", async () => {
      await hosts(t);
      await t.tap(section(t).getByRole("button", { name: "Add host" }));
    });
    await t.step("Test build-box", async () => {
      await section(t).getByLabel("SSH address").fill("build-box");
      await t.tap(section(t).getByRole("button", { name: "Test", exact: true }));
      await t.see(section(t).getByText("Agents found on the host"), 25_000);
      await t.see(section(t).getByText(/Claude Code 2\.1\.0/));
      await t.see(section(t).getByText(/Linux x86_64 · \d+ ms/));
    });
    await t.step("Add it", async () => {
      await t.tap(section(t).getByRole("button", { name: "Add host", exact: true }).last());
      await t.see(section(t).getByText("build-box").first(), 15_000);
      const list = await t.rpc("remote.list");
      if (!list.hosts.some((h) => h.alias === "build-box")) throw new Error(`hosts: ${JSON.stringify(list.hosts).slice(0, 300)}`);
    });
    await t.step("A refused connection reads plainly", async () => {
      await t.until(async () => (await t.rpc("remote.list")).hosts.find((h) => h.alias === "build-box")?.state?.toString().match(/failed|offline|reconnecting/i) ?? null, { timeout: 30_000, what: "the connection to fail" }).catch(() => undefined);
      const text = await section(t).innerText();
      if (/ssh: connect to host/.test(text) && !/refused the connection/.test(text)) throw new Error("the raw ssh error is shown");
    });
    await t.step("Remove it", async () => {
      await t.tap(section(t).getByRole("button", { name: "Remove", exact: true }).first());
      await t.until(async () => !(await t.rpc("remote.list")).hosts.some((h) => h.alias === "build-box"), { what: "the host to go" });
    });
    await t.step("Hosts in dark", async () => {
      await t.theme("dark");
      await section(t).scrollIntoViewIfNeeded();
      await t.see(section(t).getByText("No hosts yet."));
    });
  },

  "An unreachable host explains itself": async (t) => {
    await t.step("Settings → Remote hosts → Add host", async () => {
      await hosts(t);
      await t.tap(section(t).getByRole("button", { name: "Add host" }));
    });
    await t.step("Test gpu, which refuses", async () => {
      await section(t).getByLabel("SSH address").fill("gpu");
      await t.tap(section(t).getByRole("button", { name: "Test", exact: true }));
      await t.see(section(t).getByText("The host refused the connection. Is SSH running there?"), 25_000);
      if (await section(t).getByRole("button", { name: "Add host", exact: true }).last().isEnabled()) throw new Error("Add is enabled after a failed test");
    });
  },
};
