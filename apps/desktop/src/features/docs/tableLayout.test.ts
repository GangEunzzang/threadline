import { Lexer, type Tokens } from "marked";
import { describe, expect, it } from "vitest";
import { loneToken, routesOf } from "./tableLayout";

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
