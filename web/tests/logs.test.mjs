import assert from "node:assert/strict";
import { test } from "node:test";

import { cleanOutput, liveLogs, parseLogs, prependLogs } from "#model/logs";

test("compose prefixes, terminal colors and multiline traces", () => {
  const rows = parseLogs(
    "api-1  | 2026-10-22T10:20:30.012Z \x1b[31mERROR\x1b[0m: failed\r\napi-1  |     at main\n",
  );
  assert.equal(rows.length, 2);
  assert.equal(rows[0].time, "2026-10-22T10:20:30.012Z");
  assert.equal(rows[0].level, "ERROR");
  assert.equal(rows[0].source, "api-1");
  assert.equal(rows[0].message, "failed");
  assert.equal(rows[1].message, "    at main");
  assert.equal(rows[1].number, 2);
  assert.equal(cleanOutput("\x1b]0;title\x07plain"), "plain");
});
test("structured logs retain nested metadata and the original line", () => {
  const raw =
    '{"time":"12:05","level":"warn","fields":{"message":"slow","ms":42},"target":"db"}';
  const [row] = parseLogs(raw);
  assert.equal(row.raw, raw);
  assert.equal(row.level, "WARN");
  assert.equal(row.message, "slow");
  assert.deepEqual(JSON.parse(row.details), {
    fields: { ms: 42 },
    target: "db",
  });
});
test("unrecognized text and malformed JSON remain readable", () => {
  assert.deepEqual(parseLogs(""), []);
  for (const raw of [
    '{"msg":',
    '{"id":1}',
    "important warning",
    "  stack",
    "<script>",
  ]) {
    assert.equal(parseLogs(raw)[0].message, raw);
  }
});

test("older pages survive overlapping live updates and reset on rotation", () => {
  const initial = liveLogs({}, { output: "3\n4\n", has_more: true });
  const history = prependLogs(initial, {
    output: "1\n2\n",
    boundary: "3",
    has_more: false,
  });
  const updated = liveLogs(history, { output: "4\n5\n", has_more: true });
  assert.equal(updated.output, "1\n2\n3\n4\n5\n");
  assert.equal(updated.hasMore, false);
  assert.equal(prependLogs(updated, { boundary: "moved" }), null);
  assert.equal(liveLogs(updated, { output: "new\n" }).output, "new\n");
});
