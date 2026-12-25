import assert from "node:assert/strict";
import { test } from "node:test";

import { formatCpu, formatMemory } from "#model/status";
import {
  can,
  filterLaunchVariables,
  formatDotenv,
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
test("shared groups include empty declarations and count each resource once", () => {
  const data = {
    tags: {
      groups: {
        database: { name: "Storage", order: 2 },
        planned: { name: "Planned", order: 1 },
        unused: null,
        internal: { visible: false },
      },
    },
    services: [row, { ...row, kind: "app", tags: ["database:app"] }],
  };
  assert.deepEqual(
    tagMenu(data).map((item) => [item.name, item.count]),
    [
      ["Planned", 0],
      ["Storage", 2],
      ["unused", 0],
    ],
  );
  assert.deepEqual(
    tagMenu(data, "docker").map((item) => item.id),
    ["queue"],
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

test("launch search only matches names and currently visible values", () => {
  const entries = Object.entries({
    HOST: { value: null },
    PASSWORD: { value: "stale" },
    EMPTY: { value: null },
  });
  const values = { HOST: " Api.Local ", EMPTY: "" };
  const find = (query, revealed = null) =>
    filterLaunchVariables(entries, values, revealed, query);
  assert.equal(find("   ").length, 3);
  assert.equal(find(" API.local ")[0].display, " Api.Local ");
  assert.equal(find("empty")[0].display, "");
  assert.equal(find("pass")[0].display, null);
  assert.deepEqual(find("stale"), []);
  assert.deepEqual(find("secret"), []);
  assert.equal(
    find("secret", { key: "PASSWORD", value: "Secret" })[0].display,
    "Secret",
  );
});

test("dotenv copy follows the search and excludes temporarily revealed values", () => {
  const vars = Object.entries({
    APP_PORT: {},
    APP_PASS: {},
    APP_EMPTY: {},
    HOST: {},
  });
  const values = { APP_PORT: "8123", APP_EMPTY: "", HOST: "localhost" };
  const exportQuery = (query) =>
    formatDotenv(
      filterLaunchVariables(
        vars,
        values,
        { key: "APP_PASS", value: "secret" },
        query,
      ),
    );
  assert.equal(exportQuery("app"), "APP_PORT=8123\nAPP_EMPTY=");
  assert.equal(exportQuery("LOCAL"), "HOST=localhost");
  assert.equal(exportQuery("secret"), "");
  assert.equal(exportQuery(""), "APP_PORT=8123\nAPP_EMPTY=\nHOST=localhost");
});

test("dotenv copy quotes special characters and keeps each assignment on one line", () => {
  const display = '  # "quoted" \\ $HOME\r\nNEXT=value  ';
  assert.equal(
    formatDotenv([{ name: "TEXT", display, masked: false }]),
    String.raw`TEXT="  # \"quoted\" \\ \$HOME\nNEXT=value  "`,
  );
});
test("search includes SSH and individual Compose service names", () => {
  const remote = { ...row, ssh: true, compose_services: ["jobs", "scheduler"] };
  assert.equal(matchesResource(remote, { query: "ssh" }), true);
  assert.equal(matchesResource(remote, { query: "SCHEDULER" }), true);
  assert.equal(matchesResource(row, { query: "ssh" }), false);
});

test("group and resource filters intersect in both directions", () => {
  for (const picks of [
    ["group:database", "docker:queue"],
    ["docker:queue", "group:database"],
  ]) {
    assert.equal(
      matchesResource(
        { ...row, tags: ["queue", "database:pg"] },
        { query: "", picks },
      ),
      true,
    );
    for (const tags of [["queue"], ["database"]])
      assert.equal(
        matchesResource({ ...row, tags }, { query: "", picks }),
        false,
      );
  }
});

test("CPU usage distinguishes idle and missing readings and supports multiple cores", () => {
  assert.equal(formatCpu(0, "en"), "0.0%");
  assert.equal(formatCpu(123.4, "en"), "123.4%");
  assert.match(formatCpu(5.2, "ru"), /^5,2\s*%$/);
  for (const missing of [null, undefined, -1, NaN])
    assert.equal(formatCpu(missing), null);
});

test("process memory scales RSS and follows the dashboard language", () => {
  assert.equal(formatMemory("0", "en"), "0 KB");
  assert.equal(formatMemory("512", "ru"), "512 \u041a\u0411");
  assert.equal(formatMemory("1024", "en"), "1 MB");
  assert.equal(formatMemory("1536", "ru"), "1,5 \u041c\u0411");
  assert.equal(formatMemory("1048576", "en"), "1 GB");
  assert.equal(formatMemory("1572864", "ru"), "1,5 \u0413\u0411");
  for (const missing of [null, "", "-", "-1"])
    assert.equal(formatMemory(missing), null);
});
