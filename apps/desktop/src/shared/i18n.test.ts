import { describe, expect, it } from "vitest";
import { format, tr, useLang, type Dict } from "./i18n";

const text: Dict<"files" | "file" | "hello"> = {
  en: { file: "{n} file", files: "{n} files", hello: "Hi {name}" },
  ko: { file: "파일 {n}개", files: "파일 {n}개", hello: "{name}님 안녕하세요" },
};

describe("i18n", () => {
  it("formats, pluralizes and follows the chosen language", () => {
    expect(format("{a} and {b}", { a: 1 })).toBe("1 and {b}");
    useLang.getState().setPref("en");
    expect(tr(text).plural(1, "file", "files")).toBe("1 file");
    expect(tr(text).plural(3, "file", "files")).toBe("3 files");
    useLang.getState().setPref("ko");
    expect(tr(text)("hello", { name: "강은" })).toBe("강은님 안녕하세요");
    expect(tr(text).plural(1, "file", "files")).toBe("파일 1개");
  });
});
