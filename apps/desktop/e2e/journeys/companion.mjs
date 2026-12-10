import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

// The companion listens on the LAN; a port of its own keeps it off the installed app's 7463.
const PORT = 17463 + (Number(process.env.E2E_PORT_OFFSET) || 0);

export const env = ({ dataDir }) => {
  mkdirSync(join(dataDir, "companion"), { recursive: true });
  writeFileSync(join(dataDir, "companion", "prefs.json"), JSON.stringify({ enabled: false, port: PORT, allow_commands: true, notify: true, tunnel: false, muted: [] }));
  return {};
};

async function phone(t) {
  await t.open(t.fixture());
  await t.nav("Settings");
  const h = t.page.getByRole("heading", { name: "Phone", exact: true });
  await h.scrollIntoViewIfNeeded();
  await t.see(h);
}

const sw = (t) => t.page.getByRole("switch", { name: "Phone companion" });

export default {
  "Turn on the phone companion and pair": async (t) => {
    await t.step("Settings → Phone", () => phone(t));
    await t.step("Turn the companion on", async () => {
      await t.tap(sw(t));
      await t.until(async () => (await sw(t).getAttribute("aria-checked")) === "true", { what: "the companion to turn on" });
      await t.see(t.page.getByRole("button", { name: "Pair a phone" }));
      const v = await t.rpc("companion.get");
      if (!v.prefs.enabled) throw new Error(`companion.get: ${JSON.stringify(v).slice(0, 300)}`);
    });
    await t.step("Pair a phone shows both QR codes and a code", async () => {
      await t.tap(t.page.getByRole("button", { name: "Pair a phone" }));
      await t.see(t.page.getByRole("img", { name: "QR code to pair" }));
      await t.see(t.page.getByRole("img", { name: "QR code for the certificate page" }));
      const code = (await t.page.getByLabel("Code", { exact: true }).innerText()).replace(/\s/g, "");
      if (!/^[A-Z0-9-]{6,}$/.test(code)) throw new Error(`code is "${code}"`);
    });
    await t.step("The pairing page answers on this Mac", async () => {
      const r = await fetch(`http://127.0.0.1:${PORT + 1}/`).catch((e) => ({ ok: false, status: e.message }));
      if (!r.ok) throw new Error(`setup page on ${PORT + 1}: ${r.status}`);
    });
    await t.step("Pairing in dark", async () => {
      await t.theme("dark");
      await sw(t).scrollIntoViewIfNeeded();
      await t.see(sw(t));
    });
  },
  "No phone paired yet": async (t) => {
    await t.step("Settings → Phone", () => phone(t));
    await t.step("Off by default, nothing paired", async () => {
      if ((await sw(t).getAttribute("aria-checked")) !== "false") throw new Error("the companion is on by default");
      const v = await t.rpc("companion.get");
      if (v.devices?.length) throw new Error(`${v.devices.length} devices paired`);
    });
    await t.step("Phone in Korean", async () => {
      await t.lang("ko");
      const h = t.page.getByRole("heading", { name: "휴대폰", exact: true });
      await h.scrollIntoViewIfNeeded();
      await t.see(h);
      await t.see(t.page.getByRole("switch", { name: "휴대폰 연결" }));
    });
  },
};
