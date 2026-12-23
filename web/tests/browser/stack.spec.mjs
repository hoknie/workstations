import assert from "node:assert/strict";
import { appendFileSync, writeFileSync } from "node:fs";
import { test } from "playwright/test";

import { readPids } from "./stack.mjs";

test("browser fixtures only observe complete process IDs during startup and restart", () => {
  const file = test.info().outputPath("starts");
  assert.deepEqual(readPids(file), []);
  writeFileSync(file, "");
  assert.deepEqual(readPids(file), []);
  appendFileSync(file, "123\n45");
  assert.deepEqual(readPids(file), ["123"]);
  appendFileSync(file, "6\n");
  assert.deepEqual(readPids(file), ["123", "456"]);
  writeFileSync(file, "0\n");
  assert.throws(() => readPids(file));
});
