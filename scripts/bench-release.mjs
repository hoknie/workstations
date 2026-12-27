import { execFileSync } from "node:child_process";
import { statSync } from "node:fs";
import { resolve } from "node:path";

const levels = process.argv.slice(2);
if (!levels.length) levels.push("3", "2", "s");
if (
  levels.some((x) => !["3", "2", "s"].includes(x)) ||
  new Set(levels).size !== levels.length
) {
  throw new Error("Choose distinct opt-levels from 3, 2 and s");
}

function build(level, args) {
  const log = execFileSync(
    "cargo",
    [
      ...args,
      "--locked",
      "--release",
      "--message-format=json-render-diagnostics",
    ],
    {
      env: {
        ...process.env,
        CARGO_PROFILE_RELEASE_OPT_LEVEL: level,
        CARGO_TARGET_DIR: resolve(
          process.env.WS_BENCH_TARGET_DIR || "target/bench-release",
        ),
      },
      encoding: "utf8",
      stdio: ["ignore", "pipe", "inherit"],
      maxBuffer: 16 * 1024 * 1024,
    },
  );
  const artifacts = log
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line))
    .filter((x) => x.executable);
  if (artifacts.length !== 1) throw new Error("Expected one executable");
  return artifacts[0].executable;
}

console.log(execFileSync("rustc", ["-Vv"], { encoding: "utf8" }).trim());
const builds = levels.map((level) => {
  console.error("Building opt-level=" + level);
  const exe = build(level, ["test", "--lib", "--no-run"]);
  const ws = build(level, ["build", "--bin", "ws"]);
  return { level, exe, bytes: statSync(ws).size, times: new Map() };
});
if (new Set(builds.map((x) => x.exe)).size !== builds.length) {
  throw new Error("Cargo reused a benchmark path across profiles");
}

// Rotate the starting profile so that every build runs first equally often.
for (let round = 0; round < 6; round++) {
  for (let i = 0; i < builds.length; i++) {
    const { exe, level, times } = builds[(round + i) % builds.length];
    const output = execFileSync(
      exe,
      ["performance::release_workloads", "--ignored", "--exact", "--nocapture"],
      { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] },
    );
    const rows = output.split("\n").filter((line) => line.startsWith("BENCH "));
    if (rows.length !== 5) throw new Error(output);
    for (const row of rows) {
      const [, name, median] = row.split(" ");
      if (!times.has(name)) times.set(name, []);
      times.get(name).push(Number(median));
      console.log(level, round + 1, row);
    }
  }
}
console.log("opt-level ws-bytes workload median-ns min-ns max-ns");
for (const { level, bytes, times } of builds) {
  for (const [name, samples] of times) {
    samples.sort((a, b) => a - b);
    const median = (samples[2] + samples[3]) / 2;
    console.log(level, bytes, name, median.toFixed(2), samples[0], samples[5]);
  }
}
