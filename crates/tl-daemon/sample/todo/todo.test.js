import { test } from "node:test";
import assert from "node:assert/strict";
import { addTodo } from "./todo.js";

test("adds a trimmed todo", () => {
  assert.deepEqual(addTodo([], "  Buy milk "), [{ title: "Buy milk" }]);
});

test("ignores empty titles", () => {
  assert.deepEqual(addTodo([], "   "), []);
});
