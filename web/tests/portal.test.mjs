import assert from "node:assert/strict";
import { test } from "node:test";

import { filterKey } from "#hooks/useFilters";

import { Permission, permissionFor, setPermission } from "#model/access";
import {
  cacheLifetime,
  clearOffline,
  describeWorkspace,
  offlineCopy,
  pathFor,
  portalKey,
  routeParts,
} from "#model/portal";

import { workspaceTransport } from "#api/portalWorkspace";

test("Portal routes and filter scopes isolate organizations and viewers", () => {
  const path = pathFor("team~one", "resources", "i:some?service#key");
  assert.deepEqual(routeParts(path), [
    "w",
    "team~one",
    "resources",
    "i:some?service#key",
  ]);
  assert.deepEqual(routeParts("/w/%xy"), ["missing"]);
  const keys = new Set(
    ["alice", "bob"].flatMap((id) =>
      ["one", "two"].map((organization) =>
        filterKey({
          workspace: "Shared",
          profile: "dev",
          portalScope: portalKey({ id, organization }, "app"),
        }),
      ),
    ),
  );
  assert.equal(keys.size, 4);
});
test("offline copies use an allowlist and retain status counts", () => {
  const data = offlineCopy({
    profile: "dev",
    token: "secret",
    services: [
      {
        name: "api",
        state: "running",
        health: "unhealthy",
        allowed: ["start"],
        launch: { password: "secret" },
        urls: ["secret"],
      },
      { name: "jobs", state: "stopped" },
    ],
  });
  assert.doesNotMatch(JSON.stringify(data), /secret|allowed/);
  const item = describeWorkspace(
    { id: "one" },
    { data, updated: 10, offline: true },
    [{ workspace: "two", status: "running" }],
  );
  assert.deepEqual(
    [item.offline, item.running, item.stopped, item.problems, item.operation],
    [true, 1, 1, 1, undefined],
  );
});
test("Portal sends one confirmed operation with profile and resource, never replays on navigation", async (t) => {
  globalThis.location = { pathname: "/w/one/resources" };
  t.after(() => delete globalThis.location);
  const requests = [];
  const transport = workspaceTransport({
    me: { id: "alice" },
    entry: { id: "one", name: "Production", criticality: "high" },
    observe: () => () => {},
    refresh() {},
    ask: async (question) => question.high,
    api: async (path, body) => {
      if (!body) return { profile: "release", services: [] };
      requests.push({ path, body });
      return { id: "op", status: "succeeded", result: { output: "ok" } };
    },
  });
  const connection = transport.connect(null, () => {});
  t.after(() => connection.close());
  await connection.request({ action: "status" });
  const result = await connection.request(
    { action: "up", names: ["api"] },
    "unique",
  );
  assert.equal(result.output, "ok");
  assert.deepEqual(requests, [
    {
      path: "/workspaces/one/operations",
      body: {
        action: "start",
        resource: "api",
        resources: ["api"],
        expected_profile: "release",
        request_id: "unique",
        confirm: "Production",
      },
    },
  ]);
  globalThis.location.pathname = "/w/two/resources";
  await assert.rejects(connection.request({ action: "up", names: ["api"] }));
  assert.equal(requests.length, 1);
});

test("team status retention follows the signed-in organization, sign-out clears only Portal snapshots", (t) => {
  const org = {
    organization_id: "team",
    organization_user: "bob",
    cache_ttl: 30,
  };
  assert.equal(cacheLifetime({ team: false }, org), 30);
  assert.equal(
    cacheLifetime({ team: false }, { ...org, organization_user: "" }),
    0,
  );
  assert.equal(cacheLifetime({ team: true }, {}), 0);
  const key = portalKey({ id: "bob" }, ["offline", "one"]);
  const storage = {
    [key]: "snapshot",
    "ws.language": "en",
    removeItem(k) {
      delete this[k];
    },
  };
  globalThis.window = { localStorage: storage };
  t.after(() => delete globalThis.window);
  clearOffline(new Set([key]));
  assert.equal(storage[key], "snapshot");
  clearOffline();
  assert.equal(storage[key], undefined);
  assert.equal(storage["ws.language"], "en");
});

test("changing one grant preserves unrelated permissions and removes conflicts", () => {
  const initial = { allow: ["start", "view"], deny: ["start", "logs"] };
  assert.equal(permissionFor(initial, "start"), Permission.Deny);
  const allowed = setPermission(initial, "start", Permission.Allow);
  assert.deepEqual(allowed, { allow: ["view", "start"], deny: ["logs"] });
  assert.equal(permissionFor(allowed, "start"), Permission.Allow);
  const reset = setPermission(allowed, "start", Permission.Inherit);
  assert.deepEqual(reset, { allow: ["view"], deny: ["logs"] });
  assert.equal(permissionFor(reset, "start"), Permission.Inherit);
});
