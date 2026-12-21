import { execFileSync } from "node:child_process";
import { mkdirSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const welcome = (t) => t.see("Welcome to Threadline", 20_000);

export default {
  "Open a local repository": async (t) => {
    const repo = t.fixture();
    await t.step("See the welcome screen", async () => {
      await welcome(t);
      await t.see("Claude Code");
    });
    await t.step("Pick a git folder", async () => {
      await t.page.evaluate((p) => window.__tl.dialogs.push(p), repo);
      await t.tap(t.page.getByRole("button", { name: /Open a local repository/ }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first(), 20_000);
      await t.see("Start your first feature");
    });
  },
  "Try it with a sample project": async (t) => {
    await t.step("Start the sample", async () => {
      await welcome(t);
      await t.tap(t.page.getByRole("button", { name: /Try it with a sample project/ }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first(), 30_000);
    });
    await t.step("The sample opens with its guide", async () => {
      const recent = await t.rpc("repo.recent");
      if (!recent.length) throw new Error("the sample isn't in the recent list");
    });
  },
  "Reopen a recent repository": async (t) => {
    const repo = t.fixture();
    const other = t.fixture();
    const name = repo.split("/").pop();
    await t.step("Reload with a recent repository restores it", async () => {
      await t.rpc("repo.open", { path: other });
      await t.rpc("repo.open", { path: repo });
      await t.page.reload();
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first(), 20_000);
      await t.see(name);
    });
    await t.step("Add a repository lists Recent", async () => {
      await t.tap(t.page.getByRole("button", { name: "Add a repository" }));
      await t.see(t.page.getByRole("heading", { name: "Add a repository" }));
      await t.see("Recent");
      await t.see(other.split("/").pop());
      await t.see(`← Back to ${name}`);
    });
    await t.step("Welcome screen in dark and Korean", async () => {
      await t.page.evaluate(() => {
        localStorage.setItem("threadline.theme", "dark");
        localStorage.setItem("threadline.lang", "ko");
      });
      await t.page.reload();
      await t.tap(t.page.getByRole("button", { name: "저장소 추가" }));
      await t.see(t.page.getByRole("heading", { name: "저장소 추가" }), 20_000);
      await t.see("샘플 프로젝트로 해 보기");
    });
    await t.step("Open the other one from Recent", async () => {
      await t.tap(t.page.getByRole("button", { name: new RegExp(other.split("/").pop()) }).first());
      await t.see(t.page.getByRole("button", { name: "기능", exact: true }).first(), 20_000);
      await t.see(other.split("/").pop());
    });
  },

  "Make a plain folder a repository": async (t) => {
    const dir = join(t.work, "plain-notes");
    mkdirSync(dir, { recursive: true });
    writeFileSync(join(dir, "notes.md"), "# Notes\n");
    await t.step("Pick a folder that isn't a git repository", async () => {
      await welcome(t);
      await t.page.evaluate((p) => window.__tl.dialogs.push(p), dir);
      await t.tap(t.page.getByRole("button", { name: /Open a local repository/ }));
      await t.see("That folder isn’t inside a git repository.");
      await t.see(t.page.getByRole("button", { name: "Make it a git repository" }));
    });
    await t.step("Make it one and it opens", async () => {
      await t.tap(t.page.getByRole("button", { name: "Make it a git repository" }));
      await t.see("Setting up plain-notes", 20_000);
      const files = execFileSync("git", ["ls-files"], { cwd: dir, encoding: "utf8" }).trim();
      if (files !== "notes.md") throw new Error(`first commit holds: ${files}`);
    });
    await t.step("Closing setup leaves its features", async () => {
      await t.tap(t.page.getByRole("button", { name: "Close", exact: true }));
      await t.see(t.page.getByRole("button", { name: "Features", exact: true }).first());
      await t.see("Start your first feature");
    });
  },

  "Welcome options are compact rows": async (t) => {
    await t.step("See the welcome screen", async () => {
      await welcome(t);
    });
    await t.step("Each way in is one short row", async () => {
      for (const name of [/Open a local repository/, /Clone/, /Try it with a sample project/]) {
        const box = await t.page.getByRole("button", { name }).first().boundingBox();
        if (!box || box.height > 64) throw new Error(`${name} is ${box?.height}px tall`);
      }
    });
    await t.step("In Korean, dark", async () => {
      await t.lang("ko");
      await t.theme("dark");
      await t.see(t.page.getByRole("button", { name: /샘플/ }).first(), 20_000);
    });
  },
};
