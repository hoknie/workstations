import assert from "node:assert/strict";
import { test } from "node:test";

import { commandLines } from "#model/runtime";

test("Docker command breaks preserve quoted paths and the full action", () => {
  const lines = [
    "docker -H tcp://db.example.org:2376",
    "--tlsverify",
    `--tlscacert="$HOME"/'a --tlskey=other/ca.pem'`,
    `--tlscert='/tmp/O'"'"'Brien logs test.pem'`,
    "--tlskey='keys/ exec secret.pem'",
    "exec -it stack-db-1 sh",
  ];
  assert.deepEqual(commandLines(lines.join(" ")), lines);
  for (const command of [
    "docker logs --tail 100 -f db",
    "ws logs --follow -- 'api'",
  ]) {
    assert.deepEqual(commandLines(command), [command]);
  }
});
