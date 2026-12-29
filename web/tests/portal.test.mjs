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

test("Portal renders a partial snapshot before health completes, even across split UTF-8 frames", async (t) => {
  const { portalApi } = await import("#api/portal");
  const previous = globalThis.fetch;
  t.after(() => {
    globalThis.fetch = previous;
  });
  let source;
  globalThis.fetch = async (_, options) => {
    assert.equal(options.headers.Accept, "application/x-ndjson");
    return new Response(
      new ReadableStream({
        start(controller) {
          source = controller;
        },
      }),
      { headers: { "content-type": "application/x-ndjson" } },
    );
  };
  const partial = {
    services: [{ name: "База", state: "running", health_pending: true }],
  };
  const complete = {
    services: [{ name: "База", state: "running", health: "healthy" }],
  };
  const received = Promise.withResolvers();
  const result = portalApi("")("/workspaces/a", undefined, {
    onSnapshot: received.resolve,
  });
  const bytes = new TextEncoder().encode(JSON.stringify({ partial }) + "\n");
  const cut = bytes.indexOf(208) + 1;
  source.enqueue(bytes.slice(0, cut));
  source.enqueue(bytes.slice(cut));
  assert.deepEqual(await received.promise, partial);
  source.enqueue(new TextEncoder().encode(JSON.stringify({ complete }) + "\n"));
  source.close();
  assert.deepEqual(await result, complete);
});

test("A pending health stream leaves status polling free and cannot undo a stop", async () => {
  const { portalSnapshots } = await import("#hooks/portalSnapshots");
  const gate = Promise.withResolvers();
  let polls = 0,
    view = {};
  const state = (row) => ({
    profile: "dev",
    services: [{ name: "api", ...row }],
  });
  const snapshots = portalSnapshots({
    me: { id: "local" },
    prefsRef: { current: { offline: false } },
    signal: new AbortController().signal,
    update(fn) {
      view = fn(view);
    },
    async read(path, send) {
      if (path.endsWith("/layout")) return state({ state: "unreported" });
      if (++polls === 1) {
        send(
          state({ state: "running", health_id: "old", health_pending: true }),
        );
        await gate.promise;
        return state({ state: "running", health_id: "old", health: "healthy" });
      }
      return state({ state: "stopped" });
    },
  });
  const entry = { id: "a" };
  await snapshots.load(entry);
  await snapshots.load(entry);
  assert.equal(view.a.data.services[0].health_pending, true);
  await snapshots.load(entry);
  assert.equal(polls, 2);
  gate.resolve();
  await new Promise((resolve) => setTimeout(resolve, 0));
  assert.deepEqual(view.a.data, state({ state: "stopped" }));
});

test("Only results for the current probe can update a newer snapshot", async () => {
  const { mergeHealth } = await import("#api/statusCycle");
  const state = {
    profile: "a",
    services: [
      {
        name: "service",
        state: "running",
        health_pending: true,
        health_id: "current",
        title: "latest",
      },
    ],
  };
  const result = {
    profile: "a",
    services: [
      {
        name: "service",
        state: "running",
        health: "healthy",
        health_id: "current",
        title: "old",
      },
    ],
  };
  assert.equal(mergeHealth(state, { ...result, profile: "b" }), state);
  assert.equal(
    mergeHealth(state, {
      ...result,
      services: [{ ...result.services[0], health_id: "stale" }],
    }),
    state,
  );
  const merged = mergeHealth(state, result);
  assert.equal(merged.services[0].title, "latest");
  assert.equal(merged.services[0].health, "healthy");
  assert.equal(merged.services[0].health_pending, false);
});

test("slow host updates do not replace a newer fast host during overlapping polls", async () => {
  const { retainPending, mergeHealth } = await import("#api/statusCycle");
  const old = {
    services: [
      { name: "slow", state: "running" },
      { name: "fast", state: "stopped" },
    ],
  };
  const fast = { name: "fast", host_id: "new", state: "running" };
  const current = retainPending(old, {
    services: [{ name: "slow", host_pending: "p", state: "unreported" }, fast],
  });
  assert.equal(current.services[0].state, "running");
  const late = {
    services: [
      { name: "slow", host_id: "p", state: "stopped" },
      { name: "fast", host_id: "old", state: "stopped" },
    ],
  };
  const merged = mergeHealth(current, late);
  assert.equal(merged.services[0].state, "stopped");
  assert.equal(merged.services[1].state, "running");
  assert.equal(mergeHealth(merged, late), merged);
});
