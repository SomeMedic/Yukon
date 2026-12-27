import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { workflowFiles } from "../lib/gpui-source.mjs";

test("smoke guards scan dormant templates with or without enabled workflows", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "yukon-ci-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const dormant = ".github/workflow-templates/check.yml";
  const active = ".github/workflows/build.yaml";
  mkdirSync(dirname(join(dir, dormant)), { recursive: true });
  writeFileSync(join(dir, dormant), "run: open Yukon.app");
  assert.deepEqual(workflowFiles(dir), [dormant]);
  mkdirSync(dirname(join(dir, active)), { recursive: true });
  writeFileSync(join(dir, active), "run: node scripts/missing.mjs");
  assert.deepEqual(workflowFiles(dir), [dormant, active]);
});
