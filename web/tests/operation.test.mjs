import assert from "node:assert/strict";
import { test } from "node:test";

import {
  append,
  operation,
  resourceFinished,
  resourceSucceeded,
} from "#model/operation";
import { resourceWaits } from "#model/operationNotices";

test("resource waits are scoped to the active profile and workspace", () => {
  const entry = {
    id: "a",
    data: { profile: "dev" },
    services: [{ name: "db", title: "Database" }],
  };
  const job = {
    workspace: "a",
    profile: "dev",
    action: "start",
    status: "running",
    resources: ["api"],
    waits: { api: { kind: "dependencies", resources: ["db"] } },
  };
  assert.deepEqual(resourceWaits([job], entry).get("api").resources, [
    "Database",
  ]);
  for (const patch of [
    { workspace: "b" },
    { profile: "test" },
    { cancelling: true },
    { status: "succeeded" },
    { progress: { api: "running" } },
    { waits: {} },
  ])
    assert.equal(resourceWaits([{ ...job, ...patch }], entry).size, 0);
});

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

test("resource completion depends on the action, not just the stage", () => {
  for (const action of ["up", "start", "restart"]) {
    assert.equal(resourceFinished(action, "stopped"), false);
    assert.equal(resourceFinished(action, "running"), true);
    assert.equal(resourceFinished(action, "waiting"), false);
  }
  assert.equal(resourceFinished("stop", "running"), false);
  assert.equal(resourceFinished("stop", "stopped"), true);
  assert.equal(resourceFinished("start", "done"), true);
  for (const stage of ["cancelled", "skipped", "failed"]) {
    assert.equal(resourceFinished("restart", stage), true);
    assert.equal(resourceSucceeded("restart", stage), false);
  }
});
