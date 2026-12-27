import assert from "node:assert/strict";
import test from "node:test";
import { validatePrompt, verifyAccess } from "./plugin-consent.mjs";

const prompt = {
  kind: "confirm", title: "Включить «Yukon QA»?", confirmTitle: "Включить", cancelTitle: "Отменить",
  destructive: false, message: "Включённые плагины получают полный доступ. Браузер и вкладки",
};

test("test confirmation requires the exact local plugin and the requested scope", () => {
  validatePrompt(prompt, false);
  const expanded = { ...prompt, message: prompt.message + ". Панели плагина доступны в приватных окнах" };
  validatePrompt(expanded, true);
  assert.throws(() => validatePrompt(expanded, false));
  assert.throws(() => validatePrompt(prompt, true));
  for (const field of Object.keys(prompt)) {
    assert.throws(() => validatePrompt({ ...prompt, [field]: null }, false));
  }
});

test("a live plugin sees the private tab only with a declared and approved grant", () => {
  for (const declared of [true, false]) {
    const entry = { enabled: true, privateWindows: declared };
    const record = { starts: 1, count: declared ? 2 : 1, ordinary: true };
    verifyAccess(entry, record, declared);
    assert.throws(() => verifyAccess({ ...entry, enabled: false }, record, declared));
    assert.throws(() => verifyAccess({ ...entry, privateWindows: !declared }, record, declared));
    assert.throws(() => verifyAccess(entry, { ...record, count: 3 - record.count }, declared));
    assert.throws(() => verifyAccess(entry, { ...record, starts: 2 }, declared));
    assert.throws(() => verifyAccess(entry, { ...record, ordinary: false }, declared));
  }
});
