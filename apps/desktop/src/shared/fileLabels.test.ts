import { describe, expect, it } from "vitest";
import { fileLabels } from "./fileLabels";

describe("fileLabels", () => {
  it("shows the bare name when it is the only one", () => {
    expect(fileLabels(["app/orders/export.py", "README.md"]).get("app/orders/export.py")).toBe("export.py");
  });

  it("adds the folder to files that share a name", () => {
    const labels = fileLabels(["app/orders/router.py", "app/customers/router.py", "app/orders/export.py"]);
    expect(labels.get("app/orders/router.py")).toBe("orders/router.py");
    expect(labels.get("app/customers/router.py")).toBe("customers/router.py");
    expect(labels.get("app/orders/export.py")).toBe("export.py");
  });

  it("goes as far up as it has to", () => {
    const labels = fileLabels(["a/x/deps.py", "b/x/deps.py", "deps.py"]);
    expect([...labels.values()]).toEqual(["a/x/deps.py", "b/x/deps.py", "deps.py"]);
  });
});
