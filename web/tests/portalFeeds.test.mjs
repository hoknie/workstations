import assert from "node:assert/strict";
import { test } from "node:test";

import { configurationDiff } from "#model/portalConfig";

import { portalFeeds } from "#api/portalFeeds";

function fixture() {
  const load = portalFeeds();
  const rows = {
    workspaces: [],
    operations: [{ id: "job" }],
    organizations: [{ id: "org" }],
    notifications: [{ id: "notice" }],
  };
  const poll = (team = false) =>
    load(
      async (path) => {
        const page = path === "/notifications/page/all/0";
        const result = rows[page ? "notifications" : path.slice(1)];
        if (result instanceof Error) throw result;
        return page
          ? { items: result, total: result.length, unread: {}, revision: "v1" }
          : result;
      },
      team,
      new AbortController().signal,
      { current: {} },
    );
  return { rows, poll };
}

for (const key of ["operations", "organizations", "notifications"]) {
  test(
    key +
      " keeps the last successful value on transient failure and clears it on denial",
    async () => {
      const { poll, rows } = fixture();
      const first = await poll();
      const error = new Error("unavailable");
      rows[key] = error;
      const failed = await poll();
      assert.deepEqual(failed.errors, { [key]: error });
      assert.deepEqual(failed[key], first[key]);
      rows[key] = Object.assign(new Error("denied"), { status: 403 });
      assert.deepEqual((await poll())[key], []);
      rows[key] = error;
      assert.deepEqual((await poll())[key], []);
      rows[key] = [{ id: "new" }];
      const recovered = await poll();
      assert.deepEqual(recovered.errors, {});
      assert.deepEqual(recovered[key], rows[key]);
    },
  );
}

test("Team skips organizations and a failed first feed read is distinct from an empty response", async () => {
  const { rows, poll } = fixture();
  rows.organizations = new Error("unexpected");
  rows.operations = new Error("unavailable");
  rows.notifications = [];
  const result = await poll(true);
  assert.deepEqual(Object.keys(result.errors), ["operations"]);
  assert.deepEqual(result.notifications, []);
  rows.workspaces = new Error("offline");
  await assert.rejects(poll(), /offline/);
});

test("configuration comparison includes additions, changes and removals", () => {
  assert.equal(
    configurationDiff("a: 1\nb: 2", "a: 1\nb: 3\nc: 4"),
    "- b: 2\n+ b: 3\n+ c: 4",
  );
  assert.equal(configurationDiff("a: 1\nb: 2", "a: 1"), "- b: 2");
});
