import assert from "node:assert/strict";
import { count, total } from "../src/cart.js";

const items = [{ price: 3, qty: 2 }, { price: 5, qty: 1 }];
assert.equal(total(items), 11);
assert.equal(count(items), 3);
console.log("cart: 2 checks passed");
