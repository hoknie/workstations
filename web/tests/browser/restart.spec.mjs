import { execFileSync } from "node:child_process";
import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "playwright/test";

import { readPids, withStack } from "./stack.mjs";

const config = `
version: 1
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  api:
    dependencies: [helper, {infrastructure: db, condition: healthy}]
    control:
      local: {read_only: false, run: 'echo $$ >> api.pids && exec sleep 120'}
  helper:
    control:
      local: {read_only: false, run: 'echo $$ >> helper.pids && exec sleep 120'}
infrastructure:
  db:
    control:
      compose:
        file: compose.yaml
        services: [db]
        read_only: false
        env: {vars: {PATH: "FAKE_BIN:/usr/bin:/bin"}}
        hooks:
          before_start: [{target: host, command: 'echo before >> trace'}]
          after_start: [{target: host, command: 'echo after >> trace'}]
`;

function prepare(cwd) {
  writeFileSync(join(cwd, "workspace.yaml"), config.replace("FAKE_BIN", cwd));
  writeFileSync(
    join(cwd, "docker"),
    `#!/bin/sh
case " $* " in
  *" ps "*)
    if test -f running; then
      echo '[{"Service":"db","ID":"abcdef123456","State":"running","Health":"healthy"}]'
    else
      echo '[]'
    fi ;;
  *" inspect "*) echo '{"id":"${"abcdef123456" + "1".repeat(52)}","name":"/sample","hostname":"db","runtime":"runc","image":"example:1","status":"running","networks":{"test":{"IPAddress":"10.0.0.2"}},"ports":{"80/tcp":[{"HostIp":"127.0.0.1","HostPort":"8080"}]},"mounts":[{"Source":"/data","Destination":"/db","RW":true}],"Env":"must-not-appear"}' ;;
  *" up "*) echo up >> trace; touch running ;;
  *" stop "*) echo stop >> trace; rm -f running ;;
  *) exit 1 ;;
esac
`,
    { mode: 0o700 },
  );
}

test("start and restart reuse running dependencies and start a missing container only on request", async ({
  page,
}) => {
  await withStack(
    config,
    ["helper", "i:db"],
    async ({ address, cwd }) => {
      const pids = (name) => readPids(join(cwd, name + ".pids"));
      const trace = () =>
        readFileSync(join(cwd, "trace"), "utf8").trim().split("\n");
      const helper = pids("helper");
      const startup = ["before", "up", "after"];
      expect(helper).toHaveLength(1);
      expect(trace()).toEqual(startup);
      await page.goto(address);
      const restart = page.getByRole("button", {
        name: "Restart api",
        exact: true,
      });
      const panel = page.getByRole("dialog");
      const start = page.getByRole("button", {
        name: "Start api",
        exact: true,
      });
      for (const [index, trigger] of [start, restart].entries()) {
        await trigger.click();
        await expect(panel.getByRole("status")).toHaveText("Done");
        await expect(panel.locator(".stepFilter")).toHaveText(["api"]);
        expect(new Set(pids("api")).size).toBe(index + 1);
        expect(pids("helper")).toEqual(helper);
        expect(trace()).toEqual(startup);
        await panel.getByRole("button", { name: "Close", exact: true }).click();
      }
      rmSync(join(cwd, "running"));
      await page.reload();
      await restart.click();
      await expect(panel).toContainText("Dependencies not ready");
      expect(trace()).toEqual(startup);
      await panel
        .getByRole("button", { name: "Restart with dependencies", exact: true })
        .click();
      await expect(panel.getByRole("status")).toHaveText("Done");
      expect(new Set(pids("api")).size).toBe(3);
      expect(pids("helper")).toEqual(helper);
      expect(trace()).toEqual([...startup, ...startup]);
    },
    { prepare },
  );
});

test("process and Compose details show live facts and commands", async ({
  page,
}) => {
  await withStack(
    config,
    ["helper", "i:db"],
    async ({ address, cwd }) => {
      await page.goto(address);
      await page
        .getByRole("button", { name: "Details - helper", exact: true })
        .click();
      const panel = page.locator(".runtimePanel");
      await expect(panel).toContainText(
        String(readPids(join(cwd, "helper.pids"))[0]),
      );
      await expect(panel).toContainText("ws logs --follow");
      await expect(panel).toContainText("Subprocesses");
      await expect(
        panel
          .locator("dt")
          .filter({ hasText: /^Memory$/ })
          .locator("+ dd"),
      ).toHaveText(/^[\d,.]+ (KB|MB|GB)$/);
      await expect(
        panel
          .locator("dt")
          .filter({ hasText: /^CPU usage$/ })
          .locator("+ dd"),
      ).toHaveText(/^[\d,]+\.\d%$/);
      const group = execFileSync("id", ["-gn"], { encoding: "utf8" }).trim();
      await expect(
        panel
          .locator("dt")
          .filter({ hasText: /^User group$/ })
          .locator("+ dd"),
      ).toHaveText(group);
      await page
        .getByRole("button", { name: "Refresh runtime details" })
        .click();
      await expect(panel).toContainText("Log file");
      await expect(page.locator(".launchPanel .launchSettings")).toHaveCount(1);
      await page.goBack();
      await page
        .getByRole("button", { name: "Details - i:db", exact: true })
        .click();
      for (const value of [
        "runc",
        "example:1",
        "10.0.0.2",
        "127.0.0.1:8080",
        "/data",
        "/db",
        "docker exec -it sample sh",
        "docker logs --tail 100 -f sample",
      ])
        await expect(panel).toContainText(value);
      await expect(panel.locator(".runtimeMappings")).toHaveCount(3);
      await expect(panel.locator(".badge.green")).toHaveText("Running");
      await expect(
        panel.locator(".runtimeMappings").last().locator("td code"),
      ).toHaveText(["/data", "/db"]);
      await expect(panel.locator("dd:has(.badge) button")).toHaveCount(0);
      const path = panel
        .locator(".runtimeValue")
        .filter({ hasText: "/db" })
        .first();
      await expect(path.locator("small")).toHaveText("(rw)");
      await expect(path.locator("button")).toHaveAccessibleName("Copy - /db");
      const image = panel
        .locator(".runtimeValue")
        .filter({ hasText: "example:1" });
      for (const value of [path, image]) {
        const before = await value.boundingBox();
        await value.hover();
        const icon = value.locator("button");
        await expect(icon).toHaveCSS("opacity", "1");
        expect((await icon.boundingBox()).x).toBeCloseTo(
          before.x + before.width,
          0,
        );
        expect((await value.boundingBox()).width).toBe(before.width);
      }
      await expect(panel).not.toContainText("must-not-appear");
    },
    { prepare },
  );
});

for (const [connection, prefix] of [
  [
    "workspace: ssh://operator@example.invalid:2222/app",
    "docker -H tcp://example.invalid:2376 --tlsverify",
  ],
  ["connection: secure", "docker -H tcp://engine.invalid:4243 --tlsverify"],
  ["connection: isolated", "docker -H tcp://example.invalid:4244"],
  [
    "connection: client",
    "docker -H tcp://engine.invalid:2376 --tlsverify --tlscacert='/certs/team ca.pem' --tlscert='client.pem' --tlskey='client-key.pem'",
  ],
])
  test(
    "Remote container commands use the inspected name for " + connection,
    async ({ page }) => {
      const remote =
        config.replace(
          "file: compose.yaml",
          connection + "\n        file: compose.yaml",
        ) +
        `
connections:
  secure: {type: ssh, host: example.invalid, port: 2222, docker: {host: engine.invalid, port: 4243}}
  isolated: {type: ssh, host: example.invalid, docker: {port: 4244, tls: false}}
  client:
    type: ssh
    host: example.invalid
    docker:
      host: engine.invalid
      tls: true
      ca_file: /certs/team ca.pem
      cert_file: client.pem
      key_file: client-key.pem
`;
      const logs = prefix + " logs --tail 100 -f sample";
      const shell = prefix + " exec -it sample sh";
      await withStack(
        remote,
        null,
        async ({ address }) => {
          await page.addInitScript(() => {
            Object.defineProperty(globalThis.navigator, "clipboard", {
              value: {
                writeText: async (value) => {
                  globalThis.copied = value;
                },
              },
            });
          });
          await page.goto(address);
          const row = page.locator('[data-resource="i:db"]');
          for (const [name, command] of [
            [/Logs command/, logs],
            [/Container shell/, shell],
          ]) {
            await row.getByRole("button", { name }).click();
            const block = page
              .getByRole("dialog")
              .locator("section .copyValue");
            await expect(block.locator("code")).toHaveText(command);
            if (connection === "connection: client") {
              const lines = block.locator(".commandText > span");
              await expect(lines).toHaveCount(6);
              expect((await lines.last().boundingBox()).y).toBeGreaterThan(
                (await lines.first().boundingBox()).y,
              );
            }
            await block.getByRole("button").click();
            expect(await page.evaluate(() => globalThis.copied)).toBe(command);
            await page.keyboard.press("Escape");
          }
          await page
            .getByRole("button", { name: "Details - i:db", exact: true })
            .click();
          const panel = page.locator(".runtimePanel");
          await expect(panel).toContainText(shell);
          await expect(panel).toContainText(logs);
        },
        {
          path: (cwd) => cwd + ":" + process.env.PATH,
          prepare(cwd) {
            prepare(cwd);
            writeFileSync(
              join(cwd, "workspace.yaml"),
              remote.replace("FAKE_BIN", cwd),
            );
            writeFileSync(
              join(cwd, "ssh"),
              `#!/bin/sh
case " $* " in
 *"example.invalid sh -s "*) ;;
 *) exit 1 ;;
esac
case "$(cat)" in
 *"'ps'"*) echo '[{"Service":"db","ID":"abcdef123456","State":"running"}]' ;;
 *"'inspect'"*) echo '{"id":"${"abcdef123456" + "1".repeat(52)}","name":"/sample","status":"running"}' ;;
 *) exit 0 ;;
esac
`,
              { mode: 0o700 },
            );
          },
        },
      );
    },
  );
