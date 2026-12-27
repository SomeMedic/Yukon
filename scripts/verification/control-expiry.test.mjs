import assert from "node:assert/strict";
import test from "node:test";
import { accepted, refused, revoked } from "./control-expiry.mjs";

test("only a successful handshake counts as an authorized response", () => {
  const ok = { id: 1, result: { protocol: 4 } };
  assert.equal(accepted(ok), true);
  for (const value of [null, {}, { id: 1 }, { ...ok, error: {} }, { ...ok, id: null }, { id: 1, result: {} },
    { id: 1, result: { protocol: 3 } }, { id: 1, result: { queued: 2 } }]) {
    assert.equal(accepted(value), false);
  }
});

test("a refused connection must explicitly decline the caller without returning a result", () => {
  const no = { id: null, error: { code: "refused", message: "Unavailable" } };
  assert.equal(refused(no), true);
  for (const result of [null, {}, { ...no, id: "test" }, { ...no, result: [] }, { ...no, error: { code: "closed" } }]) {
    assert.equal(refused(result), false);
  }
});

test("a revoked program must lose both the approval and the existing connection before expiry", () => {
  for (const received of [0, 2, 8]) {
    for (const clicked of [1, 3, 9]) {
      for (const ended of [0, 2, 4, 8, 10, 13]) {
        for (const removed of [false, true]) {
          assert.equal(revoked({ received, clicked, ended, removed, deadline: 10, grace: 5 }),
            removed && received < clicked && clicked <= ended && ended < 10 && ended - clicked <= 5);
        }
      }
    }
  }
});
