import assert from "node:assert/strict";
import { test } from "node:test";
import { shouldRun } from "../scripts/nightly.mjs";

function scheduled(id, other, jobs = []) {
  const responses = {
    [`runs/${id}`]: { created_at: "2026-12-25T03:17:30Z" },
    "workflows/nightly.yml/runs?event=schedule&created=2026-12-25&per_page=100":
      {
        workflow_runs: [{ id }, ...other],
      },
    "runs/1/jobs?filter=all": { jobs },
  };
  return shouldRun("schedule", String(id), (path) => responses[path]);
}

test("either cron can start first, even with the other queued", () => {
  assert.equal(scheduled(2, []), true);
  assert.equal(scheduled(2, [{ id: 1, status: "pending" }]), true);
  assert.equal(scheduled(1, [{ id: 2, status: "queued" }]), true);
});

test("a started suite blocks the second cron even on failure", () => {
  for (const conclusion of ["success", "failure", "cancelled", null]) {
    const status = conclusion ? "completed" : "in_progress";
    const full = {
      name: "full",
      started_at: "2026-12-25T02:18:00Z",
      conclusion,
    };
    assert.equal(scheduled(2, [{ id: 1, status }], [full]), false);
  }
});

test("an unsuccessful gate does not suppress the fallback", () => {
  assert.equal(
    scheduled(
      2,
      [{ id: 1, status: "completed" }],
      [
        {
          name: "gate",
          conclusion: "failure",
          started_at: "2026-12-25T02:17:50Z",
        },
        { name: "full", conclusion: "skipped" },
      ],
    ),
    true,
  );
});

test("manual dispatch bypasses schedule history", () => {
  assert.equal(shouldRun("workflow_dispatch", "3", assert.fail), true);
});
