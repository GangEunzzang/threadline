import { existsSync, mkdirSync, readFileSync, symlinkSync } from "node:fs";
import { join } from "node:path";
import { mcp, tl } from "../lib/cli.mjs";
import { macCalls, pretendAndroid, pretendMac, SIM_UDID } from "../lib/mac.mjs";
import { FAKES } from "../lib/paths.mjs";

const SPEC = "Add an expense from the budget screen\nPeople type an amount and add it.\n\n## Done when\n- The saved amount shows";
const BY_HAND = "Boot attach and drive a simulator by hand";
const AGENT = "An agent drives the device and you take over";
const ANDROID = "Drive an Android emulator";
const NO_IDB = "A simulator without idb can be watched";
const NO_TOOLS = "No device tools on this Mac";
const VIDEO = "The device plays as video where idb can stream it";
const INFO_PLIST = `<?xml version="1.0" encoding="UTF-8"?>\n<plist version="1.0"><dict>\n<key>CFBundleIdentifier</key>\n<string>com.acme.pocket</string>\n</dict></plist>\n`;

/** A folder holding only these stand-in tools, for the one place the Device pane looks. */
function only(fakeDir, name, tools) {
  const dir = join(fakeDir, name);
  mkdirSync(dir, { recursive: true });
  for (const tool of tools) {
    try {
      symlinkSync(join(FAKES, "mac", tool), join(dir, tool));
    } catch {
      /* already linked */
    }
  }
  return dir;
}

export const env = ({ fakeDir, journey }) => {
  if (journey === ANDROID) {
    const mac = pretendAndroid({ fakeDir, has: ["adb"], state: { android: "booted", pane: true } });
    return { ...mac, THREADLINE_DEVICE_TOOL_DIRS: only(fakeDir, "device-tools", ["adb"]) };
  }
  const state = { simulator: journey === BY_HAND ? "shutdown" : "booted" };
  // Video needs idb on the service's own PATH; the other journeys leave it off so the pane shows the stand-in app's pictures.
  const mac = pretendMac({ fakeDir, tools: journey === VIDEO ? ["idb"] : [], state });
  const tools = journey === NO_TOOLS ? ["brew"] : journey === NO_IDB ? ["xcrun"] : ["xcrun", "idb"];
  return { ...mac, THREADLINE_ANDROID_SDK_DIRS: join(fakeDir, "no-android-sdk"), THREADLINE_DEVICE_TOOL_DIRS: only(fakeDir, "device-tools", tools) };
};

async function openDevice(t, options = {}) {
  await t.open(t.fixture("pocket", options));
  const f = await t.feature(SPEC);
  await t.goFeature(f.id);
  await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
  return f;
}

const picture = (t) => t.page.getByRole("img", { name: /The device’s screen/ });
const seq = async (t) => Number(await picture(t).getAttribute("data-seq"));
const calls = (t, tool, ...words) => macCalls(t.fakeDir, tool).filter((c) => words.every((w) => c.args.includes(w)));
const last = (list) => list[list.length - 1];

/** A point on the picture `x`, `y` of the way across and down. */
async function spot(t, x, y) {
  const box = await picture(t).boundingBox();
  return { x: box.x + box.width * x, y: box.y + box.height * y };
}

async function changes(t, act) {
  const before = await seq(t);
  await act();
  await t.until(async () => (await seq(t)) > before, { what: "a new picture of the screen" });
}

const near = (got, want, slack = 3) => Math.abs(Number(got) - want) <= slack;

export default {
  [BY_HAND]: async (t) => {
    let f;
    await t.step("Open Device with nothing running", async () => {
      f = await openDevice(t, { files: { "mobile/ios/build/Pocket.app/Info.plist": INFO_PLIST } });
      await t.see(t.page.getByText("No simulator or emulator is running"));
      await t.see(t.page.getByRole("button", { name: "Boot iPhone 17 Pro" }));
      if (calls(t, "xcrun", "boot").length) throw new Error("the simulator was booted without being asked");
    });
    await t.step("Boot iPhone 17 Pro then Attach", async () => {
      await t.tap(t.page.getByRole("button", { name: "Boot iPhone 17 Pro" }));
      await t.tap(t.page.getByRole("button", { name: "Attach: iPhone 17 Pro" }));
      await t.see(picture(t));
      await t.see(t.page.getByText("iPhone 17 Pro · iOS 26.0 · Simulator"));
      if (!calls(t, "xcrun", "boot", SIM_UDID).length) throw new Error("the Boot button didn't run simctl boot");
      if (macCalls(t.fakeDir, "open").length) throw new Error(`a window was opened: ${JSON.stringify(macCalls(t.fakeDir, "open"))}`);
    });
    await t.step("Click the Add button on the picture", async () => {
      const at = await spot(t, 0.5, 624 / 852);
      await changes(t, () => t.page.mouse.click(at.x, at.y));
      const tap = last(calls(t, "idb", "ui", "tap"));
      if (!tap || !near(tap.args[2], 196.5) || !near(tap.args[3], 624)) throw new Error(`idb got ${JSON.stringify(tap?.args)}; the button's middle is 196.5, 624`);
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText("Tapped"));
      await t.see(t.page.getByText("You are driving"));
    });
    await t.step("Hold to long-press and drag to swipe", async () => {
      const at = await spot(t, 0.25, 0.25);
      await t.page.mouse.move(at.x, at.y);
      await t.page.mouse.down();
      await t.page.waitForTimeout(650);
      await t.page.mouse.up();
      const held = await t.until(() => last(calls(t, "idb", "ui", "tap", "--duration")), { what: "a tap with a duration" });
      if (!near(held.args[2], 98.25) || !near(held.args[3], 213)) throw new Error(`the long press landed at ${held.args.slice(2, 4)}`);
      const from = await spot(t, 0.5, 0.8);
      const to = await spot(t, 0.5, 0.3);
      await t.page.mouse.move(from.x, from.y);
      await t.page.mouse.down();
      await t.page.mouse.move(to.x, to.y, { steps: 5 });
      await t.page.mouse.up();
      const swipe = await t.until(() => last(calls(t, "idb", "ui", "swipe")), { what: "a swipe" });
      const [x1, y1, x2, y2] = swipe.args.slice(2, 6);
      if (!near(x1, 196.5) || !near(y1, 681.6) || !near(x2, 196.5) || !near(y2, 255.6)) throw new Error(`the swipe went ${swipe.args.slice(2, 6)}`);
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText("Swiped"));
    });
    await t.step("Type from the field and on the picture", async () => {
      await t.page.getByRole("textbox", { name: "Text to type" }).fill("12.50");
      await changes(t, () => t.tap(t.page.getByRole("button", { name: "Type", exact: true })));
      if (!calls(t, "idb", "ui", "text", "12.50").length) throw new Error("idb didn't get the text");
      await picture(t).focus();
      await t.page.keyboard.press("7");
      await t.until(() => calls(t, "idb", "ui", "text", "7").length > 0, { what: "the key typed on the picture" });
    });
    await t.step("Home, an app link, a screenshot and the build", async () => {
      await t.tap(t.page.getByRole("button", { name: "Home", exact: true }));
      await t.until(() => calls(t, "idb", "ui", "button", "HOME").length > 0, { what: "the home button" });
      const rotate = t.page.getByRole("button", { name: "Rotate" });
      if (!(await rotate.isDisabled())) throw new Error("Rotate is offered though a simulator can't be turned");
      await t.page.getByRole("textbox", { name: "Address or app link" }).fill("pocket://budget/3");
      await t.tap(t.page.getByRole("button", { name: "Open", exact: true }));
      await t.until(() => calls(t, "xcrun", "openurl", SIM_UDID, "pocket://budget/3").length > 0, { what: "simctl openurl" });
      await t.tap(t.page.getByRole("button", { name: "Screenshot" }));
      const saved = await t.see(t.page.getByText(/^Saved to .+\.(png|jpg)$/));
      const file = (await saved.textContent()).replace("Saved to ", "");
      if (!existsSync(file) || readFileSync(file).subarray(1, 4).toString() !== "PNG") throw new Error(`no picture at ${file}`);
      await t.tap(t.page.getByRole("button", { name: "Install Pocket.app" }));
      await t.until(() => calls(t, "xcrun", "launch", SIM_UDID, "com.acme.pocket").length > 0, { what: "the build to be installed and started" });
      if (!last(calls(t, "xcrun", "install", SIM_UDID)).args[3].endsWith("mobile/ios/build/Pocket.app")) throw new Error("the wrong build was installed");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
      await t.see(picture(t));
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText("Installed"));
    });
  },
  [AGENT]: async (t) => {
    let f;
    const says = async (args, expected) => {
      const r = await tl(t, f.id, args);
      for (const e of [expected].flat()) if (!r.out.includes(e)) throw new Error(`threadline ${args.join(" ")} printed:\n${r.out}`);
      return r.out;
    };
    await t.step("An agent attaches while the window shows Device", async () => {
      f = await openDevice(t);
      await says(["device", "list"], ["booted", "iPhone 17 Pro", SIM_UDID]);
      await says(["device", "attach"], "Attached iPhone 17 Pro");
      await t.see(picture(t));
      await t.see(t.page.getByText("An agent is driving"));
      await t.see(t.page.getByLabel("An agent is driving the device"));
    });
    await t.step("It reads the screen and acts by ref", async () => {
      await says(["device", "snapshot"], ['- TextField "Amount" [ref=e3]', '- Button "Add expense" [ref=e4]', "393×852 points, portrait"]);
      await says(["device", "tap", "e3"], 'Tapped TextField "Amount"');
      await says(["device", "type", "42"], "Typed 2 characters");
      await says(["device", "tap", "Add expense"], 'Tapped Button "Add expense"');
      await says(["device", "wait", "--text", "Saved 42", "--timeout", "8"], "It shows");
      const tap = last(calls(t, "idb", "ui", "tap"));
      if (!near(tap.args[2], 196.5, 1) || !near(tap.args[3], 624, 1)) throw new Error(`the tap by label landed at ${tap.args.slice(2, 4)}`);
      await says(["device", "snapshot", "--interactive"], '- TextField "Amount" value "42" [ref=e3]');
    });
    await t.step("It saves a screenshot and the pane lists what it did", async () => {
      const shot = join(t.work, "device-shot.png");
      await says(["device", "screenshot", shot], shot);
      if (readFileSync(shot).subarray(1, 4).toString() !== "PNG") throw new Error("the screenshot isn't a PNG");
      const log = t.page.getByRole("region", { name: "Activity" });
      await t.see(log.getByText('Button "Add expense"'));
      await t.see(log.getByText("Waited for"));
      await t.see(log.getByText("Agent").first());
    });
    await t.step("What the tools can't do is said plainly", async () => {
      const turn = await tl(t, f.id, ["device", "rotate", "landscape"], { fails: true });
      if (turn.code !== 1 || !turn.err.includes("can't turn a simulator")) throw new Error(`rotate answered: ${turn.err || turn.out}`);
      const pinch = await tl(t, f.id, ["device", "pinch", "2"], { fails: true });
      if (!pinch.err.includes("one finger at a time")) throw new Error(`pinch answered: ${pinch.err}`);
      const off = await tl(t, f.id, ["device", "wait", "--text", "Never there", "--timeout", "1"], { fails: true });
      if (off.code !== 1 || !off.err.includes("didn't show")) throw new Error(`wait answered: ${off.err}`);
    });
    await t.step("Take over: the agent's tap is refused but it can still look", async () => {
      await t.tap(t.page.getByRole("button", { name: "Take over" }));
      await t.see(t.page.getByText("You are driving"));
      const refused = await tl(t, f.id, ["device", "tap", "e4", "--json"], { fails: true });
      const error = JSON.parse(refused.out).error;
      if (error?.code !== "rejected" || !error.message.includes("took over")) throw new Error(`the tap answered ${refused.out}`);
      await says(["device", "snapshot"], "Saved 42");
      await t.tap(t.page.getByRole("button", { name: "Hand back" }));
      await says(["device", "tap", "e4"], "Tapped");
    });
    await t.step("Over MCP: snapshot, tap and an inline screenshot", async () => {
      const c = await mcp(t);
      const snap = await c.tool("device_snapshot", { repo: t.repo, id: f.id, interactive: true });
      if (!snap.content[0].text.includes('Button "Add expense" [ref=e4]')) throw new Error(`device_snapshot: ${snap.content[0].text}`);
      await c.tool("device_tap", { repo: t.repo, id: f.id, x: 0.5, y: 0.26 });
      const shot = await c.tool("device_screenshot", { repo: t.repo, id: f.id, inline: true });
      if (!shot.content.some((part) => part.type === "image" && part.mimeType === "image/png")) throw new Error("device_screenshot returned no image");
      const far = await c.tool("device_tap", { repo: t.repo, id: f.id, x: 1.4, y: 0.5 }, { fails: true });
      if (!far.content[0].text.includes("outside the screen")) throw new Error(`a tap off the screen answered: ${far.content[0].text}`);
      c.close();
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
      await t.see(picture(t));
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText("Handed back to agents"));
    });
  },
  [ANDROID]: async (t) => {
    let f;
    await t.step("Attach the emulator", async () => {
      f = await openDevice(t);
      await t.tap(t.page.getByRole("button", { name: /^Attach: .*emulator-5554/ }));
      await t.see(picture(t));
      await t.see(t.page.getByText(/emulator-5554\) · Emulator/));
    });
    await t.step("Back, Recents and volume", async () => {
      for (const [label, key] of [["Back", "KEYCODE_BACK"], ["Recents", "KEYCODE_APP_SWITCH"], ["Volume up", "KEYCODE_VOLUME_UP"], ["Volume down", "KEYCODE_VOLUME_DOWN"], ["Lock", "KEYCODE_POWER"]]) {
        await t.tap(t.page.getByRole("button", { name: label, exact: true }));
        await t.until(() => calls(t, "adb", "keyevent", key).length > 0, { what: `${label} to reach adb` });
      }
    });
    await t.step("Type text with spaces", async () => {
      await t.page.getByRole("textbox", { name: "Text to type" }).fill("lunch & tea");
      await changes(t, () => t.tap(t.page.getByRole("button", { name: "Type", exact: true })));
      const typed = last(calls(t, "adb", "input", "text"));
      if (last(typed.args) !== "'lunch%s&%stea'") throw new Error(`adb got ${last(typed.args)}`);
    });
    await t.step("Rotate: the picture turns and taps still land", async () => {
      await changes(t, () => t.tap(t.page.getByRole("button", { name: "Rotate" })));
      await t.until(() => calls(t, "adb", "user_rotation", "1").length > 0, { what: "the rotation to reach adb" });
      await t.until(async () => {
        const box = await picture(t).boundingBox();
        return box.width > box.height;
      }, { what: "a landscape picture" });
      const at = await spot(t, 0.25, 0.75);
      await t.page.mouse.click(at.x, at.y);
      const tap = await t.until(() => last(calls(t, "adb", "input", "tap")), { what: "a tap" });
      const [x, y] = tap.args.slice(-2);
      if (!near(x, 600, 8) || !near(y, 810, 8)) throw new Error(`a tap a quarter across and three quarters down a 2400×1080 screen went to ${x}, ${y}`);
    });
    await t.step("An agent reads the tree and turns it back", async () => {
      await t.see(t.page.getByText("You are driving"));
      await t.tap(t.page.getByRole("button", { name: "Hand back" }));
      const snap = await tl(t, f.id, ["device", "snapshot"]);
      for (const e of ['- EditText "Amount" value "lunch & tea" [ref=e2]', '- Button "Add expense" [ref=e3]', "2400×1080 pixels, landscape"]) if (!snap.out.includes(e)) throw new Error(`snapshot printed:\n${snap.out}`);
      await tl(t, f.id, ["device", "rotate", "portrait"]);
      await t.until(() => calls(t, "adb", "user_rotation", "0").length > 0, { what: "portrait to reach adb" });
      await t.until(async () => {
        const box = await picture(t).boundingBox();
        return box.height > box.width;
      }, { what: "an upright picture" });
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
      await t.see(picture(t));
    });
  },
  [NO_IDB]: async (t) => {
    let f;
    await t.step("Attach a simulator on a Mac without idb", async () => {
      f = await openDevice(t);
      await t.see(t.page.getByText(/isn’t installed/));
      await t.tap(t.page.getByRole("button", { name: "Attach: iPhone 17 Pro" }));
      await t.see(picture(t));
      await t.see(t.page.getByText("You can look, but taps and typing need idb."));
    });
    await t.step("Buttons and typing are off and a click sends nothing", async () => {
      for (const name of ["Home", "Lock"]) if (!(await t.page.getByRole("button", { name, exact: true }).isDisabled())) throw new Error(`${name} is offered without idb`);
      if (!(await t.page.getByRole("textbox", { name: "Text to type" }).isDisabled())) throw new Error("typing is offered without idb");
      const before = await t.page.getByRole("alert").count();
      const at = await spot(t, 0.5, 0.5);
      await t.page.mouse.click(at.x, at.y);
      await t.page.waitForTimeout(400);
      if ((await t.page.getByRole("alert").count()) !== before) throw new Error("a click on the picture raised an error");
      if (await t.page.getByText("You are driving").count()) throw new Error("a click that can't reach the device took over from agents");
    });
    await t.step("An agent is told what it can still do", async () => {
      const tap = await tl(t, f.id, ["device", "tap", "0.5", "0.5"], { fails: true });
      if (!tap.err.includes("`idb` isn't installed")) throw new Error(`tap answered: ${tap.err}`);
      const shot = join(t.work, "look.png");
      await tl(t, f.id, ["device", "screenshot", shot]);
      if (!existsSync(shot)) throw new Error("a screenshot should work without idb");
      await tl(t, f.id, ["device", "open", "https://example.com/"]);
      if (!calls(t, "xcrun", "openurl", "https://example.com/").length) throw new Error("opening an address should work without idb");
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
      await t.see(t.page.getByText(/isn’t installed/));
      await t.see(picture(t));
    });
  },
  [NO_TOOLS]: async (t) => {
    let f;
    await t.step("Open Device on a Mac with neither Xcode nor adb", async () => {
      f = await openDevice(t);
      await t.see(t.page.getByText("No simulator or emulator tools on this Mac"));
      await t.see(t.page.getByRole("button", { name: "Get Xcode" }));
      await t.see(t.page.getByRole("button", { name: "Install adb" }));
      if (await picture(t).count()) throw new Error("a picture shows with nothing attached");
    });
    await t.step("An agent gets the reason, not a stack trace", async () => {
      const r = await tl(t, f.id, ["device", "attach", "--json"], { fails: true });
      const error = JSON.parse(r.out).error;
      if (error?.code !== "rejected" || !error.message.includes("Ask the person to boot one")) throw new Error(`attach answered ${r.out}`);
      const list = await tl(t, f.id, ["device", "list"]);
      if (!list.out.includes("No simulators, emulators or devices on this Mac.")) throw new Error(`list printed ${list.out}`);
    });
    await t.step("Dark mode", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
      await t.see(t.page.getByText("No simulator or emulator tools on this Mac"));
    });
  },
  [VIDEO]: async (t) => {
    let f;
    const video = () => t.page.locator("[data-video] canvas");
    await t.step("Attach a simulator idb can stream", async () => {
      f = await openDevice(t);
      await t.tap(t.page.getByRole("button", { name: "Attach: iPhone 17 Pro" }));
      await t.see(video(), 20_000);
      const a = await video().evaluate((c) => c.toDataURL("image/jpeg", 0.5));
      await t.until(async () => (await video().evaluate((c) => c.toDataURL("image/jpeg", 0.5))) !== a, { timeout: 5000, what: "the picture to move" });
      if (!calls(t, "idb", "video-stream", SIM_UDID).length) throw new Error("idb video-stream wasn't asked for the simulator");
    });
    await t.step("A click on the video lands at the same place on the device", async () => {
      const box = await video().boundingBox();
      await t.page.mouse.click(box.x + box.width * 0.5, box.y + box.height * (624 / 852));
      const tap = await t.until(() => last(calls(t, "idb", "ui", "tap")), { what: "a tap" });
      if (!near(tap.args[2], 196.5) || !near(tap.args[3], 624)) throw new Error(`the tap went to ${tap.args.slice(2, 4)}`);
      await t.see(t.page.getByRole("region", { name: "Activity" }).getByText("Tapped"));
    });
    await t.step("Dark mode joins the same capture", async () => {
      await t.theme("dark");
      await t.goFeature(f.id);
      await t.tap(t.page.getByRole("button", { name: "Device", exact: true }));
      await t.see(video(), 20_000);
      if (calls(t, "idb", "video-stream").length > 2) throw new Error("the capture restarted for every viewer instead of being shared");
    });
  },
};
