import assert from "node:assert/strict";
import { execFile } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:https";
import { promisify } from "node:util";

// Local object-store fixture. No provider credentials or external network.
const [bin, home] = process.argv.slice(2);
const key = readFileSync(home + "/key.pem");
const cert = readFileSync(home + "/cert.pem");
let uploaded;
const server = createServer({ key, cert }, async (req, res) => {
  assert.equal(req.method, "PUT");
  assert.match(req.url, /^\/bucket\/[a-z0-9-]+\.wsb$/);
  assert.match(
    req.headers.authorization,
    /^AWS4-HMAC-SHA256 Credential=fixture\//,
  );
  const chunks = [];
  for await (const part of req) chunks.push(part);
  uploaded = Buffer.concat(chunks);
  res.end();
});
server.listen(0, "127.0.0.1");
try {
  await new Promise((resolve) => server.once("listening", resolve));
  const cfg = home + "/s3.yaml";
  writeFileSync(
    cfg,
    `version: 1
backups:
  s3:
    url: https://127.0.0.1:${server.address().port}/bucket
    region: us-east-1
    access_key: env:TEST_USER
    secret_key: env:TEST_SECRET
`,
  );
  const env = {
    ...process.env,
    HOME: home,
    CURL_CA_BUNDLE: home + "/cert.pem",
    NO_PROXY: "127.0.0.1",
    TEST_USER: "fixture",
    TEST_SECRET: "test-only",
  };
  const { stdout } = await promisify(execFile)(
    bin,
    ["-c", cfg, "portal", "maintenance", "backup", "--json"],
    { env },
  );
  const file =
    home +
    "/.local/share/workstation/portal/backups/" +
    JSON.parse(stdout).id +
    ".wsb";
  assert.deepEqual(uploaded, readFileSync(file));
  console.log("Encrypted S3 upload fixture passed");
} finally {
  server.close();
}
