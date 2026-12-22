import assert from "node:assert/strict";
import { test } from "node:test";

import {
  can,
  matchesResource,
  mutable,
  rowTags,
  tagMenu,
  webUrl,
} from "#model/workspace";

const row = {
  name: "i:db",
  scope: "local",
  kind: "docker",
  tags: ["database:pg", "database", "internal", "queue"],
  ports: ["5432"],
  endpoints: { postgres: "postgresql://localhost:5432" },
};
test("navigation groups by first segment and honors ordering, visibility and shorthand", () => {
  const menu = tagMenu(
    {
      services: [
        row,
        { ...row, name: "i:sqlite", tags: ["database:lite"] },
        { ...row, kind: "app" },
      ],
      tags: {
        infrastructure: {
          queue: null,
          internal: { visible: false },
          database: { name: "Database", order: 5 },
        },
      },
    },
    "docker",
  );
  assert.deepEqual(
    menu.map((t) => [t.name, t.count]),
    [
      ["Database", 2],
      ["queue", 1],
    ],
  );
});
test("row tags preserve full IDs and hide only configured groups of this kind", () => {
  const data = { tags: { infrastructure: { internal: { visible: false } } } };
  const tags = [...row.tags, "internal:test", "queue"];
  assert.deepEqual(rowTags(data, { ...row, tags }), [
    "database:pg",
    "database",
    "queue",
  ]);
  assert.deepEqual(rowTags(data, { ...row, kind: "app" }), row.tags);
});
test("search includes hidden tags and endpoint addresses, respecting the selected scope and tag", () => {
  for (const query of ["pg", "INTERNAL", "localhost", "5432"])
    assert.equal(matchesResource(row, { query, tag: "database" }), true);
  assert.equal(matchesResource(row, { query: "local", scope: "dev" }), false);
  assert.equal(matchesResource(row, { query: "", tag: "data" }), false);
});
test("permissions fail closed", () => {
  assert.equal(mutable(row), false);
  assert.equal(mutable({ ...row, allowed: ["logs"] }), false);
  assert.equal(can({ ...row, allowed: ["logs"] }, "logs"), true);
});
test("only resolved HTTP endpoints are linked", () => {
  for (const value of [
    "javascript:alert(1)",
    "https://user:pass@example.org",
    "https://${KEY}",
    "localhost:9092",
  ])
    assert.equal(webUrl(value), null);
  assert.equal(webUrl("https://example.org"), "https://example.org/");
});

test("tag filters use exact IDs, combine alternatives and respect scope", () => {
  const f = { query: "", tags: ["missing", "database:pg"] };
  assert.equal(matchesResource(row, f), true);
  assert.equal(matchesResource(row, { ...f, scope: "other" }), false);
  assert.equal(matchesResource(row, { ...f, tags: ["pg"] }), false);
});
