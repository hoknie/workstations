import { execFileSync } from "node:child_process";
import { renameSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";

import { openTab, withStack } from "./stack.mjs";

const services = `
services:
  worker:
    control: {local: {read_only: false, run: 'echo ready; while [ ! -f resume ]; do sleep 0.2; done; echo resumed; exec sleep 180'}}
  spare:
    control: {local: {read_only: false, run: 'exec sleep 180'}}
`;
function certificate(cwd) {
  execFileSync(
    "openssl",
    [
      "req",
      "-x509",
      "-newkey",
      "rsa:2048",
      "-nodes",
      "-days",
      "1",
      "-subj",
      "/CN=127.0.0.1",
      "-addext",
      "subjectAltName=IP:127.0.0.1",
      "-keyout",
      "key.pem",
      "-out",
      "cert.pem",
    ],
    { cwd, stdio: "pipe" },
  );
}
async function freePort() {
  const socket = createServer();
  await new Promise((resolve, reject) =>
    socket.once("error", reject).listen(0, "127.0.0.1", resolve),
  );
  const { port } = socket.address();
  await new Promise((resolve) => socket.close(resolve));
  return port;
}
function install(cwd, key) {
  const path = join(cwd, ".env");
  writeFileSync(path + ".tmp", "TEST_ACCESS_KEY=" + key + "\n", {
    mode: 0o600,
  });
  renameSync(path + ".tmp", path);
}
export async function withPeer(context, expiry, use) {
  const port = await freePort();
  const origin = "https://127.0.0.1:" + port;
  const server = `
version: 1
name: Publisher
server:
  enabled: true
  host: 127.0.0.1
  port: ${port}
  tls: {cert: cert.pem, key: key.pem}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
${services}`;
  await withStack(
    server,
    ["worker"],
    async ({ ws, address, cwd }) => {
      const { page: admin } = await openTab(context, address, "");
      await admin.getByRole("button", { name: "Admin", exact: true }).click();
      const cert = join(cwd, "cert.pem");
      const client = `
version: 1
name: Consumer
default_profile: remote
profiles:
  remote: {scope: shared, overrides: {services: {client: {scope: local}}}}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
    shared:
      type: workstation
      url: ${origin}
      api_key: \${TEST_ACCESS_KEY}
      ca_file: ${JSON.stringify(cert)}
      read_only: false
${services}
  client:
    control: {local: {read_only: false, run: 'exec sleep 180'}}`;
      const issue = (...extra) =>
        ws(
          "server",
          "token",
          "generate",
          "operator",
          "--grant",
          "worker=logs,start,stop,restart",
          "--grant",
          "spare=start",
          ...extra,
        ).trim();
      const key = expiry ? issue("--ttl-seconds", "15") : issue();
      const api = (token, action, resource = "worker") => {
        const body = action
          ? [
              "-H",
              "Content-Type: application/json",
              "--data",
              JSON.stringify({ resource, action }),
            ]
          : [];
        return execFileSync(
          "curl",
          [
            "-qsS",
            "--max-time",
            "5",
            "--cacert",
            cert,
            "-H",
            "@-",
            ...body,
            "-o",
            "/dev/null",
            "-w",
            "%{http_code}",
            origin + "/api/v1/" + (action ? "resource" : "snapshot"),
          ],
          { encoding: "utf8", input: "Authorization: Bearer " + token + "\n" },
        );
      };
      const emit = () => writeFileSync(join(cwd, "resume"), "");
      await withStack(
        client,
        ["client"],
        async ({ address, cwd }) => {
          const connections = { main: 0, logs: 0 };
          const open = (tab) =>
            openTab(context, address, "remote", (event) => {
              if (event.type === "ready") connections[tab]++;
            });
          const main = await open("main");
          const logs = await open("logs");
          await use({
            connections,
            admin,
            main,
            logs,
            ws,
            issue,
            emit,
            key,
            api,
            connect: (token) => install(cwd, token),
          });
        },
        { prepare: (dir) => install(dir, key) },
      );
    },
    { prepare: certificate },
  );
}
