import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { createReadStream, readFileSync, writeFileSync } from "node:fs";

const { TAG, RELEASE_ID, GITHUB_REPOSITORY } = process.env;
if (!/^v\d+\.\d+\.\d+$/.test(TAG) || !/^\d+$/.test(RELEASE_ID))
  throw new Error("Expected a published vX.Y.Z release");

const version = TAG.slice(1);
const assets = [
  ...["macos", "linux"].flatMap((platform) =>
    ["amd64", "arm64"].map(
      (arch) => `workstation-${version}-${platform}-${arch}.tar.gz`,
    ),
  ),
  ...["amd64", "arm64"].map(
    (arch) => "workstation_" + version + "_" + arch + ".deb",
  ),
  ...["x86_64", "aarch64"].map(
    (arch) => "workstation-" + version + "-1." + arch + ".rpm",
  ),
];

let sums = "";
for (const name of assets) {
  const hash = createHash("sha256");
  for await (const chunk of createReadStream("dist/" + name))
    hash.update(chunk);
  sums += hash.digest("hex") + "  " + name + "\n";
}
writeFileSync("dist/SHA256SUMS", sums);

const api = "repos/" + GITHUB_REPOSITORY + "/releases/" + RELEASE_ID;
function current() {
  const release = JSON.parse(
    execFileSync("gh", ["api", api], { encoding: "utf8" }),
  );
  if (release.tag_name !== TAG || release.draft || release.immutable)
    throw new Error("Unexpected or locked release");
  return release.body ?? "";
}

function update(body, notes) {
  const start = "<!-- workstation:changes -->";
  const end = "<!-- /workstation:changes -->";
  const block = start + "\n## Changelog\n\n" + notes.trim() + "\n" + end;
  if (!body.includes(start) && !body.includes(end))
    return body ? body + "\n\n" + block : block;
  const before = body.indexOf(start);
  const after = body.indexOf(end);
  if (
    before < 0 ||
    after < before ||
    body.lastIndexOf(start) !== before ||
    body.lastIndexOf(end) !== after
  )
    throw new Error("Invalid changelog markers in release description");
  return body.slice(0, before) + block + body.slice(after + end.length);
}

const notes = readFileSync("notes/changes.md", "utf8");
if (!notes.trim()) throw new Error("Missing release notes");
update(current(), notes);
execFileSync(
  "gh",
  [
    "release",
    "upload",
    TAG,
    "--repo",
    GITHUB_REPOSITORY,
    "--clobber",
    ...assets.map((name) => "dist/" + name),
    "dist/SHA256SUMS",
  ],
  { stdio: "inherit" },
);
// Re-read after uploading to retain manual edits. Never send name or tag_name.
const body = update(current(), notes);
execFileSync(
  "gh",
  ["api", api, "--method", "PATCH", "--input", "-", "--silent"],
  {
    input: JSON.stringify({ body }),
  },
);
