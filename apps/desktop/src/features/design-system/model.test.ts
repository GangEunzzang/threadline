import { describe, expect, it } from "vitest";
import { offSystemValues } from "./model";

describe("offSystemValues", () => {
  it("lists a value once with its first place and how many places use it", () => {
    const found = [
      { value: "#222222", file: "src/App.tsx", line: 3, nearest: "--ink" },
      { value: "#F8FAFC", file: "src/App.tsx", line: 9, nearest: null },
      { value: "#222222", file: "src/Card.tsx", line: 1, nearest: "--ink" },
      { value: "#f8fafc", file: "src/Card.tsx", line: 4, nearest: null },
      { value: "#222222", file: "src/Card.tsx", line: 7, nearest: "--ink" },
    ];
    expect(offSystemValues(found)).toEqual([
      { value: "#222222", file: "src/App.tsx", line: 3, nearest: "--ink", places: 3 },
      { value: "#F8FAFC", file: "src/App.tsx", line: 9, nearest: null, places: 2 },
    ]);
  });

  it("is empty for nothing found", () => {
    expect(offSystemValues([])).toEqual([]);
  });
});
