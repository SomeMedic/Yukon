import assert from "node:assert/strict";
import test from "node:test";
import { accepted, refused } from "./control-expiry.mjs";

test("only a successful handshake counts as an authorized response", () => {
  const ok = { id: 1, result: { protocol: 4 } };
  assert.equal(accepted(ok), true);
  for (const value of [null, {}, { id: 1 }, { ...ok, error: {} }, { ...ok, id: null }]) assert.equal(accepted(value), false);
});

test("a refused connection must explicitly decline the caller without returning a result", () => {
  const no = { id: null, error: { code: "refused", message: "Unavailable" } };
  assert.equal(refused(no), true);
  for (const result of [null, {}, { ...no, id: "test" }, { ...no, result: [] }, { ...no, error: { code: "closed" } }]) {
    assert.equal(refused(result), false);
  }
});
