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
      echo '[{"Service":"db","State":"running","Health":"healthy"}]'
    else
      echo '[]'
    fi ;;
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
