import assert from "node:assert/strict";
import { test } from "node:test";

import { activityItems, recordActivity } from "#model/activity";

test("history deduplicates jobs and retains only the latest 15 live results", () => {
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
});

test("the server index determines membership, timestamps and order across sessions", () => {
  const entry = {
    id: "recent",
    action: "action",
    task: "report",
    profile: "dev",
    names: ["worker"],
    finishedAt: 42,
    events: [{ resource: "worker", stage: "done" }],
  };
  const previous = {
    id: "earlier",
    action: "up",
    finishedAt: 21,
    error: { code: "command_failed", params: { command: "sh", exit_code: 7 } },
  };
  const data = {
    profile: "dev",
    services: [
      {
        name: "worker",
        title: "Worker",
        actions: [{ id: "report", name: "Report" }],
      },
    ],
  };
  const live = [
    { ...entry, finishedAt: 1, output: "live only" },
    { id: "expired" },
  ];
  const items = activityItems([entry, previous], live, data);
  assert.deepEqual(
    items.map((item) => item.id),
    ["recent", "earlier"],
  );
  assert.equal(items[0].finishedAt, 42);
  assert.equal(items[0].output, "live only");
  const [restored, failed] = activityItems([entry, previous], [], data);
  assert.equal(restored.title.name, "Report");
  assert.equal(restored.title.target, "Worker");
  assert.equal(restored.resources.get("worker").stage, "done");
  assert.equal(restored.output, undefined);
  assert.deepEqual(failed.error, previous.error);
  assert.equal(restored.restored, true);
  assert.deepEqual(activityItems([], live, data), []);
});
