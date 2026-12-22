import assert from "node:assert/strict";
import { test } from "node:test";

import {
  recordActivity,
  restoreActivity,
  serializeActivity,
} from "#model/activity";

test("history deduplicates jobs and retains only the latest 15 summaries without logs", () => {
  let items = [];
  for (let i = 0; i <= 16; i++) {
    items = recordActivity(
      items,
      {
        id: String(Math.min(i, 15)),
        title: "test",
        error: "private",
        complete: true,
        resources: new Map([["a", { stage: "failed", message: "private" }]]),
      },
      i,
    );
  }
  assert.equal(items.length, 15);
  assert.equal(items[0].finishedAt, 15);
  assert.equal(items.at(-1).id, "1");
  const raw = serializeActivity(items);
  assert.ok(!raw.includes("private"));
  assert.equal(restoreActivity(raw)[0].resources.get("a").stage, "failed");
  assert.deepEqual(restoreActivity("{"), []);
});

test("nested errors and failed stages survive repeated reloads without private fields", () => {
  const cause = {
    code: "command_failed",
    params: { context: "api", command: "sh", exit_code: 17 },
  };
  const error = { code: "stack_start_failed", params: {}, cause };
  const job = {
    id: "test",
    title: "test",
    finishedAt: 1,
    output: "private",
    error: {
      ...error,
      message: "private",
      cause: { ...cause, params: { ...cause.params, token: "private" } },
    },
    resources: new Map([
      ["api", { stage: "failed", message: cause }],
      ["db", { stage: "running", message: "private" }],
    ]),
  };
  const raw = serializeActivity([job]);
  assert.ok(!raw.includes("private"));
  const [restored] = restoreActivity(serializeActivity(restoreActivity(raw)));
  assert.deepEqual(restored.error, error);
  assert.deepEqual(restored.events, [
    { resource: "api", stage: "failed", message: cause },
  ]);
});

test("legacy and malformed diagnostics retain the failed summary", () => {
  for (const error of [
    undefined,
    "private",
    { code: "constructor", params: {} },
    { code: "missing_variable", params: { variable: {} } },
  ]) {
    const [entry] = restoreActivity(
      JSON.stringify([
        {
          id: "old",
          title: "test",
          finishedAt: 1,
          failed: true,
          error,
          stages: [["api", "failed"]],
        },
      ]),
    );
    assert.equal(entry.error, "Error details were not saved.");
    assert.equal(entry.resources.get("api").stage, "failed");
  }
});
