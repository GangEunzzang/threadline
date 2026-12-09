import type { EnvKind, Environment } from "@threadline/api-client";
import { describe, expect, it } from "vitest";
import { nextEnvironment } from "./newEnvironment";

const env = (name: string, kind: EnvKind): Environment => ({ name, kind, deploy: "d", url: "" });

describe("adding an environment", () => {
  it("fills the missing kinds in order", () => {
    expect(nextEnvironment([]).kind).toBe("staging");
    expect(nextEnvironment([env("staging", "staging")]).kind).toBe("production");
    expect(nextEnvironment([env("staging", "staging"), env("production", "production")]).kind).toBe("preview");
  });

  it("never adds a second preview or a name already in use", () => {
    const next = nextEnvironment([env("staging", "staging"), env("production", "production"), env("preview", "preview")]);
    expect(next).toMatchObject({ kind: "staging", name: "staging-2" });
  });
});
