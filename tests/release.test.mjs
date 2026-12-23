import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { test } from "node:test";

function fixture(t) {
  const cwd = mkdtempSync(join(tmpdir(), "ws-release-"));
  t.after(() => rmSync(cwd, { recursive: true, force: true }));
  const env = {
    PATH: cwd + ":" + process.env.PATH,
    HOME: cwd,
    GIT_CONFIG_NOSYSTEM: "1",
    GIT_CONFIG_GLOBAL: "/dev/null",
  };
  const run = (cmd, ...args) =>
    execFileSync(cmd, args, {
      cwd,
      env,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
    });
  const write = (file, text) =>
    writeFileSync(join(cwd, file), text, { mode: 0o755 });
  const read = (file) => readFileSync(join(cwd, file), "utf8");
  return { cwd, run, write, read, env };
}

test("changelog separates pending changes and reachable stable tags", (t) => {
  const { run, read } = fixture(t);
  const git = (...args) => run("git", ...args);
  const notes = (...args) =>
    run(
      "bash",
      resolve("scripts/changelog.sh"),
      ...(args.length ? ["section", ...args] : ["rebuild"]),
    );
  git("init", "-q");
  git("config", "user.name", "Test");
  git("config", "user.email", "test@example.invalid");
  const commit = (msg) => git("commit", "--allow-empty", "-qm", msg);
  commit("feat: First change");
  git("tag", "-a", "v0.1.0", "-m", "First release");
  commit("fix(cli): Handle spaces");
  git("tag", "v0.2.0-rc.1");
  commit("fix(cli): Handle spaces");
  commit("feat!: New format");
  git("tag", "v0.2.0");
  commit("docs: Pending");
  const one = notes("v0.1.0");
  assert.match(one, /First change/);
  assert.doesNotMatch(one, /Handle spaces/);
  const two = notes("v0.2.0");
  assert.doesNotMatch(two, /Pending|First change/);
  assert.match(two, /### Breaking changes/);
  assert.equal(two.match(/Handle spaces/g).length, 1);
  notes();
  assert.match(
    read("CHANGELOG.md"),
    /Unreleased[\s\S]*Pending[\s\S]*## v0.2.0[\s\S]*## v0.1.0/,
  );
  assert.throws(() => notes("v9.0.0"));
});

test("release reruns preserve title and manual notes and require all eight assets", (t) => {
  const { cwd, run, write, read, env } = fixture(t);
  Object.assign(env, {
    TAG: "v0.1.0",
    RELEASE_ID: "12",
    GITHUB_REPOSITORY: "test/ws",
  });
  for (const dir of ["notes", "dist"]) mkdirSync(join(cwd, dir));
  const files = [
    "workstation-0.1.0-macos-amd64.tar.gz",
    "workstation-0.1.0-macos-arm64.tar.gz",
    "workstation-0.1.0-linux-amd64.tar.gz",
    "workstation-0.1.0-linux-arm64.tar.gz",
    "workstation_0.1.0_amd64.deb",
    "workstation_0.1.0_arm64.deb",
    "workstation-0.1.0-1.x86_64.rpm",
    "workstation-0.1.0-1.aarch64.rpm",
  ];
  write("notes/changes.md", "First notes");
  write(
    "release.json",
    JSON.stringify({
      name: "My release",
      tag_name: env.TAG,
      body: "Manual intro",
    }),
  );
  write(
    "gh",
    `#!/bin/sh
set -eu
if [ "$1" = release ]; then
  test "$2" = upload
  test "$3" = v0.1.0
  shift 6
  test "$#" = 9
  for asset do test -f "$asset"; done
  exit 0
fi
test "$1" = api
test "$2" = repos/test/ws/releases/12
if [ "$#" = 2 ]; then cat release.json; else
  test "$4" = PATCH
  cat > patch.json
fi
`,
  );
  const publish = () => run(process.execPath, resolve("scripts/publish.mjs"));
  const missing = "workstation-0.1.0-linux-arm64.tar.gz";
  for (const file of files) {
    if (file !== missing) write("dist/" + file, "package");
  }
  assert.throws(publish, /linux-arm64/);
  write("dist/" + missing, "package");
  publish();
  const patch = JSON.parse(read("patch.json"));
  assert.deepEqual(Object.keys(patch), ["body"]);
  assert.match(patch.body, /Manual intro[\s\S]*First notes/);
  const sums = read("dist/SHA256SUMS").trim().split("\n");
  assert.deepEqual(
    sums.map((line) => line.split("  ")[1]),
    files,
  );
  write(
    "release.json",
    JSON.stringify({
      name: "My release",
      tag_name: env.TAG,
      body: patch.body + "\nManual footer",
    }),
  );
  write("notes/changes.md", "Updated notes");
  publish();
  const { body } = JSON.parse(read("patch.json"));
  assert.match(body, /^Manual intro[\s\S]*Updated notes[\s\S]*Manual footer$/);
  assert.doesNotMatch(body, /First notes/);
  assert.equal(body.match(/## Changelog/g).length, 1);
});
