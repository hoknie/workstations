import assert from "node:assert/strict";
import { test } from "node:test";

import { buildDiagram } from "#model/diagram";

test("separate service and infrastructure columns by hard dependency depth", () => {
  const entries = [
    ["front", ["api"], [], "app"],
    ["api", ["broker"], [], "app"],
    ["app", [], ["front"], "app"],
    ["broker", [], [], "docker"],
    ["monitor", ["broker"], [], "docker"],
    ["db", [], [], "docker"],
  ];
  const { nodes, edges } = buildDiagram(JSON.stringify(entries));
  const x = Object.fromEntries(nodes.map((n) => [n.name, n.position.x]));
  assert.ok(x.front < x.api && x.api < x.broker && x.broker < x.monitor);
  assert.equal(x.app, x.api);
  assert.equal(x.db, x.broker);
  assert.equal(edges.find((e) => e.source === "4").sourceHandle, "outLeft");
  assert.equal(
    new Set(nodes.map((n) => JSON.stringify(n.position))).size,
    nodes.length,
  );
});
