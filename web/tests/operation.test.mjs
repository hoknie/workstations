import assert from "node:assert/strict";
import { test } from "node:test";

import { append, operation } from "#model/operation";

test("replayed switches retain both profiles, progress and log history", () => {
  const job = operation({
    id: "switch-1",
    action: "switch",
    profile: "first",
    nextProfile: "second",
    events: [
      { resource: "api", stage: "starting" },
      { resource: "api", stage: "log", message: "boot" },
    ],
  });
  const next = append(job, [{ resource: "api", stage: "running" }]);
  assert.deepEqual(next.title.profiles, ["first", "second"]);
  assert.equal(next.id, "switch-1");
  assert.equal(next.events[1].message, "boot");
  assert.equal(next.resources.get("api").stage, "running");
});

test("progress preserves earlier snapshots and ignores log lines for resource stages", () => {
  const start = { resource: "service", stage: "starting" };
  const job = operation({ action: "up", events: [start] });
  const next = append(job, [
    { resource: "service", stage: "running" },
    { resource: "service", stage: "log" },
    { resource: "other", stage: "queued" },
  ]);
  assert.equal(job.resources.get("service"), start);
  assert.equal(job.events.length, 1);
  assert.equal(next.resources.get("service").stage, "running");
  assert.equal(next.latest.stage, "running");
  assert.equal(next.resources.get("other").stage, "queued");
  assert.equal(next.events.length, 4);
});

test("long operations retain their first event and every subsequent log entry", () => {
  const job = operation({
    action: "up",
    events: [{ resource: "service", stage: "running" }],
  });
  const next = append(
    job,
    Array.from({ length: 401 }, (_, index) => ({ stage: "log", index })),
  );
  assert.equal(next.events.length, 402);
  assert.equal(next.events[0], job.events[0]);
  assert.equal(next.events[1].index, 0);
  assert.equal(next.events.at(-1).index, 400);
  assert.equal(next.resources.get("service").stage, "running");
});
