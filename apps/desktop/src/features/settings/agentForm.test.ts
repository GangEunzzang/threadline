import { describe, expect, it } from "vitest";
import { formOf, idFrom, joinArgs, specOf, splitArgs } from "./agentForm";

describe("agent form", () => {
  it("splits arguments like a shell and joins them back", () => {
    expect(splitArgs(`run --format json "{prompt}"`)).toEqual(["run", "--format", "json", "{prompt}"]);
    expect(splitArgs(`-m 'my model' --title "say \\"hi\\"" ""`)).toEqual(["-m", "my model", "--title", 'say "hi"', ""]);
    expect(splitArgs("   ")).toEqual([]);
    const args = ["-p", "{prompt}", "--name", "two words"];
    expect(splitArgs(joinArgs(args))).toEqual(args);
  });

  it("turns the form into an agent entry and back", () => {
    const f = { ...formOf(null), label: "My Agent", command: "my-agent", args: "-p {prompt} --json", output: "json_lines" as const, autoApprove: "--yes", models: "fast smart" };
    const spec = specOf(f, null);
    expect(spec).toMatchObject({ id: "my-agent", label: "My Agent", command: "my-agent", args: ["-p", "{prompt}", "--json"], auto_approve: ["--yes"], models: ["fast", "smart"], read_only: [], done_marker: undefined, version_args: ["--version"] });
    expect(formOf(spec)).toMatchObject({ args: "-p {prompt} --json", autoApprove: "--yes" });
    expect(idFrom("Gemini CLI (work)")).toBe("gemini-cli-work");
  });
});
