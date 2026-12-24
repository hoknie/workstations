import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

function fixture(t) {
  const cwd = mkdtempSync(join(tmpdir(), "ws test project "));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const write = (name, data) => writeFileSync(join(cwd, name), data);
  execFileSync("git", ["init", "-q"], { cwd });
  cpSync("scripts/test-run.mjs", join(cwd, "scripts/test-run.mjs"));
  write(".gitignore", "target/\n.env\nweb/node_modules/\nweb/test-results/\n");
  write(".env", "private");
  write("source", "committed version");
  execFileSync("git", ["add", "source"], { cwd });
  write("source", "local edit");
  write("new fixture", "untracked");
  mkdirSync(join(cwd, "target"));
  write("target/ws", "other build");
  mkdirSync(join(cwd, "web/node_modules"), { recursive: true });
  write("web/node_modules/dependency", "installed");
  write(
    "justfile",
    [
      "set positional-arguments",
      "_browser-check *args:",
      "    #!/bin/sh",
      "    set -eu",
      '    mkdir -p "$CARGO_TARGET_DIR"',
      '    echo test > "$CARGO_TARGET_DIR/ws"',
      '    echo other > "$SOURCE_PROJECT/target/ws"',
      '    echo changed > "$SOURCE_PROJECT/source"',
      '    echo changed > "$SOURCE_PROJECT/web/node_modules/dependency"',
      "    test ! -e .env",
      '    test "$(cat "$CARGO_TARGET_DIR/ws")" = test',
      '    echo "$PWD"',
      '    if [ -n "$FAIL" ]; then',
      "      mkdir -p web/test-results",
      "      echo failure > web/test-results/report",
      "      exit 7",
      "    fi",
      '    test "$#" = 2 && test "$1" = --grep && test "$2" = "a b"',
      '    test "$(cat source)" = "local edit"',
      '    test "$(cat "new fixture")" = untracked',
      '    test "$(cat web/node_modules/dependency)" = installed',
    ].join("\n"),
  );
  return (fail = "") =>
    spawnSync(
      process.execPath,
      ["scripts/test-run.mjs", "browser-check", "--grep", "a b"],
      {
        cwd,
        encoding: "utf8",
        env: {
          ...process.env,
          GITHUB_ACTIONS: "false",
          SOURCE_PROJECT: cwd,
          FAIL: fail,
          CARGO_TARGET_DIR: join(cwd, "target"),
        },
      },
    );
}

test("test runs isolate working edits, dependencies and builds and clean up after failures", (t) => {
  const run = fixture(t);
  const result = run();
  assert.equal(result.status, 0, result.stderr);
  const cwd = result.stdout.trim();
  assert.ok(cwd);
  assert.equal(existsSync(cwd), false);
  const failed = run("yes");
  assert.equal(failed.status, 7, failed.stderr);
  const second = failed.stdout.trim();
  assert.notEqual(second, cwd);
  assert.equal(existsSync(second), false);
  const report = failed.stderr.match(/Playwright results: (.+)/)[1];
  assert.equal(readFileSync(join(report, "report"), "utf8").trim(), "failure");
});
