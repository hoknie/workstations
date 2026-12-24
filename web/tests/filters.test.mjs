import assert from "node:assert/strict";
import { test } from "node:test";

import {
  filterKey,
  filterReducer,
  restoreFilters,
  saveFilters,
} from "#hooks/useFilters";

test("category, environment and status compose in any order and reset together", () => {
  const initial = filterReducer(undefined, { type: "reset" });
  const actions = [
    { type: "category", group: "docker", tag: "data", tags: [] },
    { type: "scope", value: "shared" },
    { type: "filter", value: "Stopped" },
  ];
  for (const sequence of [actions, [...actions].reverse()]) {
    const start = { ...initial, query: "db", checked: ["db"], menu: true };
    const combined = sequence.reduce(filterReducer, start);
    assert.deepEqual(combined, {
      ...initial,
      query: "db",
      group: "docker",
      tag: "data",
      scope: "shared",
      filter: "Stopped",
    });
    assert.deepEqual(filterReducer(combined, { type: "scope", value: "" }), {
      ...combined,
      scope: "",
    });
    assert.deepEqual(filterReducer(combined, { type: "reset" }), initial);
  }
});

test("filters survive reload per profile without restoring bulk actions or the menu", () => {
  const values = new Map();
  const storage = {
    getItem: (key) => values.get(key) ?? null,
    setItem: (key, value) => values.set(key, value),
    removeItem: (key) => values.delete(key),
  };
  const data = {
    workspace: "demo",
    profile: "one",
    services: [{ kind: "docker", tags: ["data:db"] }],
    scopes: [{ id: "shared" }],
  };
  const key = filterKey(data);
  const other = filterKey({ ...data, profile: "two" });
  const initial = restoreFilters(key, data, storage);
  const selected = {
    ...initial,
    group: "docker",
    tags: ["data:db"],
    scope: "shared",
    query: "db",
    filter: "Stopped",
  };
  saveFilters({ ...selected, key, menu: true, checked: ["db"] }, storage);
  assert.deepEqual(restoreFilters(key, data, storage), selected);
  assert.deepEqual(restoreFilters(other, data, storage), initial);
  saveFilters({ ...initial, key: other, query: "other" }, storage);
  saveFilters(filterReducer({ ...selected, key }, { type: "reset" }), storage);
  assert.deepEqual(restoreFilters(key, data, storage), initial);
  assert.equal(restoreFilters(other, data, storage).query, "other");
  values.set(key, "{");
  assert.deepEqual(restoreFilters(key, data, storage), initial);
  values.set(key, JSON.stringify({ filter: "invalid", scope: "missing" }));
  assert.deepEqual(restoreFilters(key, data, storage), initial);
});

test("restoring filters drops legacy resource selections and keeps tags", () => {
  const data = { services: [{ name: "api", kind: "app", tags: ["backend"] }] };
  const storage = {
    getItem: () => JSON.stringify({ picks: ["resource:api", "app:backend"] }),
  };
  assert.deepEqual(restoreFilters("key", data, storage).picks, ["app:backend"]);
});
