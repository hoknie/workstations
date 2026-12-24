import { execFileSync, spawn } from "node:child_process";
import {
  constants,
  cpSync,
  existsSync,
  lstatSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
} from "node:fs";
import { constants as osConstants, tmpdir } from "node:os";
import { join, resolve } from "node:path";

const root = resolve(import.meta.dirname, "..");
const [suite, ...args] = process.argv.slice(2);
const env = { ...process.env };
for (const key of ["GIT_DIR", "GIT_WORK_TREE", "GIT_INDEX_FILE", "WS_TEST_BIN"])
  delete env[key];

function snapshot(dir) {
  // Copy working files, including new fixtures, without copying Git history,
  // ignored credentials, running processes' state or a previous build.
  const files = execFileSync(
    "git",
    ["ls-files", "--cached", "--others", "--exclude-standard", "-z"],
    { cwd: root, env, encoding: "utf8" },
  ).split("\0");
  for (const file of files) {
    if (!file) continue;
    const source = join(root, file);
    if (!lstatSync(source, { throwIfNoEntry: false })?.isFile()) continue;
    cpSync(source, join(dir, file), { mode: constants.COPYFILE_FICLONE });
  }
  // Documentation checks enumerate files with git ls-files --others.
  execFileSync("git", ["init", "-q"], { cwd: dir, env });
  env.CARGO_TARGET_DIR = join(dir, "target");
  env.CARGO_BUILD_BUILD_DIR = join(dir, "target");
  const modules = "web/node_modules";
  if (suite !== "installer-check" && existsSync(join(root, modules))) {
    cpSync(join(root, modules), join(dir, modules), {
      recursive: true,
      verbatimSymlinks: true,
      mode: constants.COPYFILE_FICLONE,
    });
  }
}

async function run(cwd) {
  const job = spawn("just", ["_" + suite, ...args], {
    cwd,
    env,
    stdio: "inherit",
    detached: true,
  });
  const signals = ["SIGINT", "SIGTERM", "SIGHUP"];
  // Forward cancellation to Just, Cargo, and Playwright before removing files.
  for (const signal of signals) {
    process.on(signal, () => {
      if (job.pid && job.exitCode === null) {
        try {
          process.kill(-job.pid, signal);
        } catch (error) {
          if (error.code !== "ESRCH") throw error;
        }
      }
    });
  }
  return new Promise((resolve, reject) => {
    job.once("error", reject);
    job.once("exit", (code, signal) =>
      resolve(code ?? 128 + osConstants.signals[signal]),
    );
  });
}

const local = process.env.GITHUB_ACTIONS !== "true";
const cwd = local ? mkdtempSync(join(tmpdir(), "ws-tests-")) : root;
try {
  if (local) {
    snapshot(cwd);
    console.error("Isolated test workspace:", cwd);
  }
  process.exitCode = await run(cwd);
  const results = join(cwd, "web/test-results");
  if (local && process.exitCode && existsSync(results)) {
    const reports = join(root, "web/test-results");
    mkdirSync(reports, { recursive: true });
    const dest = mkdtempSync(join(reports, "run-"));
    cpSync(results, dest, { recursive: true });
    console.error("Playwright results:", dest);
  }
} finally {
  if (local) rmSync(cwd, { recursive: true, force: true, maxRetries: 3 });
}
