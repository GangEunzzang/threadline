import { Lexer, type Tokens } from "marked";
import { describe, expect, it } from "vitest";
import { fieldsOf, loneToken, routesOf } from "./tableLayout";

const table = (md: string) => Lexer.lex(md).find((t) => t.type === "table") as Tokens.Table;

describe("loneToken", () => {
  const cell = (md: string) => table(`| a |\n|---|\n| ${md} |\n`).rows[0]?.[0]?.tokens ?? [];
  it("reads one code span or one link without spaces as a name", () => {
    expect(loneToken(cell("`app/orders/router.py`"))).toEqual({ kind: "code", text: "app/orders/router.py" });
    expect(loneToken(cell("[/orders/{order_id}/items](#get-orders)"))).toMatchObject({ kind: "link", text: "/orders/{order_id}/items", href: "#get-orders" });
  });
  it("leaves sentences and mixed cells alone", () => {
    expect(loneToken(cell("Lists the orders of a customer"))).toBeNull();
    expect(loneToken(cell("`a.py`, `b.py`"))).toBeNull();
    expect(loneToken(cell("[the docs index](README.md)"))).toBeNull();
  });
});

describe("routesOf", () => {
  it("reads a method column and a path column", () => {
    const r = routesOf(table("| Method | Path | Summary |\n|---|---|---|\n| GET | [/orders](#get-orders) | Lists orders |\n| POST | [/orders](#post-orders) | |\n"));
    expect(r?.rows.map((x) => [x.method, x.path.text, x.path.href, x.rest.length])).toEqual([["GET", "/orders", "#get-orders", 1], ["POST", "/orders", "#post-orders", 1]]);
  });
  it("reads `GET /path` in one cell", () => {
    const r = routesOf(table("| Endpoint | Handler | Where |\n|---|---|---|\n| `GET /orders/{id}` | `get_order` | [app/orders/router.py:12](../../app/orders/router.py) |\n"));
    expect(r?.rows[0]).toMatchObject({ method: "GET", path: { kind: "text", text: "/orders/{id}" } });
    expect(r?.rows[0]?.rest.length).toBe(2);
  });
  it("is null for any other table", () => {
    expect(routesOf(table("| Name | Type |\n|---|---|\n| `id` | `int` |\n"))).toBeNull();
    expect(routesOf(table("| Method | Path |\n|---|---|\n| GET | [/a](#a) |\n| sometimes | [/b](#b) |\n"))).toBeNull();
    expect(routesOf(table("| Method | Path |\n|---|---|\n| GET | [/a](#a) |\n| `POST /b` | x |\n"))).toBeNull();
  });
});

describe("fieldsOf", () => {
  it("reads names, types and what else is known from an Attributes table", () => {
    const f = fieldsOf(table("| Column | Type | Attributes |\n|---|---|---|\n| `id` | `Integer` | `PK` |\n| `note` | `String(200)` | |\n| `user_id` | `Integer` | `FK` → [users.id](accounts.md#users) · `nullable` |\n"));
    expect(f?.rows.map((r) => [r.name, r.kind, r.facts?.text ?? null])).toEqual([["id", "Integer", "`PK`"], ["note", "String(200)", null], ["user_id", "Integer", "`FK` → [users.id](accounts.md#users) · `nullable`"]]);
    expect(fieldsOf(table("| 컬럼 | 타입 | 속성 |\n|---|---|---|\n| `id` | `int` | `PK` |\n"))?.rows).toHaveLength(1);
  });
  it("is null for any other table", () => {
    expect(fieldsOf(table("| Name | Type | Notes |\n|---|---|---|\n| `id` | `int` | The key |\n"))).toBeNull();
    expect(fieldsOf(table("| Column | Type | Attributes |\n|---|---|---|\n| the id | `int` | |\n"))).toBeNull();
    expect(fieldsOf(table("| Column | Type |\n|---|---|\n| `id` | `int` |\n"))).toBeNull();
  });
});
