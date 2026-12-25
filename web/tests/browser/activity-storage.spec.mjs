import { readdirSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "playwright/test";

import { details, run } from "./action-stack.mjs";
import { dialog, finish, phase } from "./processes.mjs";
import { withStack } from "./stack.mjs";

const config = `
version: 1
ui: {require_key: false}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  worker:
    control:
      local:
        read_only: false
        run: 'exec sleep 90'
        actions:
          report:
            name: Report
            command: |
              i=1
              while [ "$i" -le 425 ]; do echo action-line-$i; i=$((i+1)); done
`;

test("private operation archive survives a server restart and tolerates corruption", async ({
  page,
  browser,
}) => {
  await withStack(config, null, async ({ address, cwd, ws }) => {
    await page.goto(address);
    await details(page);
    await run(page, "Report");
    await phase(page, "Done");
    const lines = dialog(page).locator(".logRow");
    const before = await lines.allTextContents();
    expect(before.length).toBeGreaterThan(425);
    await finish(page);
    const dir = join(cwd, ".ws-ui");
    const archive = join(
      dir,
      readdirSync(dir).find((name) => name.endsWith(".activity.json")),
    );
    expect(statSync(archive).mode & 0o777).toBe(0o600);
    const [[summary, events]] = JSON.parse(readFileSync(archive, "utf8"));
    expect(
      events.every(
        (event) => event.id === summary.id && event.type === "progress",
      ),
    ).toBe(true);
    const reopen = async () => {
      ws("ui", "--port", new URL(address).port, "restart");
      await page.reload();
      await page.locator(".activityButton").click();
    };
    await reopen();
    await dialog(page).locator(".activityRow").click();
    await expect(lines).toHaveCount(before.length);
    expect(await lines.allTextContents()).toEqual(before);
    const independent = await browser.newPage();
    try {
      await independent.goto(address);
      await independent.locator(".activityButton").click();
      await dialog(independent).locator(".activityRow").click();
      const restored = dialog(independent).locator(".logRow");
      await expect(restored).toHaveCount(before.length);
      expect(await restored.allTextContents()).toEqual(before);
    } finally {
      await independent.close();
    }
    expect(JSON.stringify(summary)).not.toContain("action-line-");
    writeFileSync(archive, JSON.stringify([[summary.id, events]]));
    await reopen();
    await dialog(page).locator(".activityRow").click();
    await expect(lines).toHaveCount(before.length);
    expect(await lines.allTextContents()).toEqual(before);
    writeFileSync(archive, "{");
    await reopen();
    await expect(dialog(page)).toContainText("No completed actions yet");
    await expect(lines).toHaveCount(0);
  });
});
