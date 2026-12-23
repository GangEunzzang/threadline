import { describe, expect, it } from "vitest";
import { format } from "./i18n";
import { finalOf, josa } from "./josa";

describe("josa", () => {
  it("picks the particle from the last sound of a Korean word", () => {
    expect(josa("문서이(가) 바뀌었어요")).toBe("문서가 바뀌었어요");
    expect(josa("규칙이(가) 바뀌었어요")).toBe("규칙이 바뀌었어요");
    expect(josa("지도을(를) 열어요")).toBe("지도를 열어요");
    expect(josa("결정은(는) 여기 있어요")).toBe("결정은 여기 있어요");
    expect(josa("세션와(과) 자동화")).toBe("세션과 자동화");
    expect(josa("브리핑와(과) 지도")).toBe("브리핑과 지도");
    expect(josa("기능와(과) 지도")).toBe("기능과 지도");
    expect(josa("지도와(과) 기능")).toBe("지도와 기능");
  });

  it("treats ㄹ as no final consonant for (으)로 only", () => {
    expect(josa("서울(으)로")).toBe("서울로");
    expect(josa("부산(으)로")).toBe("부산으로");
    expect(josa("지도(으)로")).toBe("지도로");
    expect(josa("서울이(가)")).toBe("서울이");
  });

  it("reads digits the way they are said", () => {
    expect(josa("v3(으)로 저장됨")).toBe("v3으로 저장됨");
    expect(josa("v2(으)로 저장됨")).toBe("v2로 저장됨");
    expect(josa("v7(으)로 저장됨")).toBe("v7로 저장됨");
    expect(josa("FEAT-12은(는)")).toBe("FEAT-12는");
    expect(josa("FEAT-10을(를)")).toBe("FEAT-10을");
  });

  it("reads file names, acronyms and product names", () => {
    expect(josa("CLAUDE.md와(과) AGENTS.md이(가)")).toBe("CLAUDE.md와 AGENTS.md가");
    expect(josa("package.json은(는)")).toBe("package.json은");
    expect(josa("index.html을(를)")).toBe("index.html을");
    expect(josa("main(으)로")).toBe("main으로");
    expect(josa("index.html(으)로")).toBe("index.html로");
    expect(josa("PR을(를)")).toBe("PR을");
    expect(josa("API을(를)")).toBe("API를");
    expect(josa("Threadline이(가)")).toBe("Threadline이");
    expect(josa("Notion와(과)")).toBe("Notion과");
    expect(josa("Claude Code이(가)")).toBe("Claude Code가");
    expect(josa("Codex은(는)")).toBe("Codex는");
    expect(josa("Slack을(를)")).toBe("Slack을");
    expect(josa("GitHub을(를)")).toBe("GitHub를");
    expect(josa("README이(가)")).toBe("README가");
  });

  it("looks past closing quotes and a trailing parenthesis", () => {
    expect(josa("“배송 조회”이(가) 바뀌었어요")).toBe("“배송 조회”가 바뀌었어요");
    expect(josa("`pytest`이(가) 없어요")).toBe("`pytest`가 없어요");
    expect(josa("node(pid 4120)이(가) 쓰고 있어요")).toBe("node가 쓰고 있어요".replace("node", "node(pid 4120)"));
    expect(josa("MySQL(3306)을(를) 준비하지 못함")).toBe("MySQL(3306)을 준비하지 못함");
    expect(josa("“초안”(이)라고 적혀 있어요")).toBe("“초안”이라고 적혀 있어요");
    expect(josa("“메모”(이)라고 적혀 있어요")).toBe("“메모”라고 적혀 있어요");
  });

  it("leaves text without a marker alone", () => {
    expect(josa("파일 (3개)")).toBe("파일 (3개)");
    expect(finalOf("")).toEqual({ final: false, rieul: false });
  });

  it("resolves markers in a template after the values are filled in, never inside a value", () => {
    expect(format("{file}이(가) 없는 파일을 가리켜요", { file: "AGENTS.md" })).toBe("AGENTS.md가 없는 파일을 가리켜요");
    expect(format("{a}와(과) {b}이(가) 서로 반복돼요", { a: "규칙", b: "CLAUDE.local.md" })).toBe("규칙과 CLAUDE.local.md가 서로 반복돼요");
    expect(format("{title}을(를) 옮겼어요", { title: "을(를) 쓰는 법" })).toBe("을(를) 쓰는 법을 옮겼어요");
    expect(format("문서이(가) 없어요")).toBe("문서가 없어요");
  });
});
