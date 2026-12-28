import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { join } from "node:path";

const [tag, directory] = process.argv.slice(2);
if (!/^v\d+\.\d+\.\d+$/.test(tag)) throw new Error("Expected vX.Y.Z");
const version = tag.slice(1);
const sums = readFileSync(join(directory, "SHA256SUMS"), "utf8").split(/\r?\n/);
const template = new URL("../packaging/homebrew/workstations.rb", import.meta.url);
let formula = readFileSync(template, "utf8").replaceAll("@VERSION@", version);
for (const target of ["macos-arm64", "linux-amd64", "linux-arm64"]) {
  const name = "workstation-" + version + "-" + target + ".tar.gz";
  const digest = createHash("sha256")
    .update(readFileSync(join(directory, name)))
    .digest("hex");
  if (!sums.includes(digest + "  " + name))
    throw new Error("Missing or incorrect checksum for " + name);
  const key = target.toUpperCase().replace("-", "_");
  formula = formula.replace("@" + key + "@", digest);
}
if (/@[A-Z0-9_]+@/.test(formula)) throw new Error("Incomplete formula");
process.stdout.write(formula);
