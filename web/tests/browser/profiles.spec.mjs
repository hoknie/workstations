import { existsSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { chooseProfile } from "./stack.mjs";
import { openTab, withStack } from "./stack.mjs";

const workspace = `
version: 1
name: Switch tests
default_profile: blue
profiles:
  blue: {scope: local, env: {vars: {COLOR: blue}}}
  green: {scope: local, env: {vars: {COLOR: green}}}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  storage:
    control:
      local:
        read_only: false
        run: 'exec sleep 120'
        hooks:
          before_start:
            - command: 'echo start-$COLOR >> trace'
          before_stop:
            - command: 'echo stop-$COLOR >> trace'
  worker:
    dependencies: [storage]
    control:
      local:
        read_only: false
        run: 'exec sleep 120'
        hooks:
          before_stop:
            - command: |
                if [ -f pause ]; then
                  echo stopping-worker
                  while [ -f pause ]; do sleep 0.05; done
                fi
          before_start:
            - command: |
                if [ "$COLOR" = green ]; then
                  echo checkpoint-one
                  while [ ! -f advance ]; do sleep 0.05; done
                  echo checkpoint-two
                  touch advanced
                  while [ ! -f release ]; do sleep 0.05; done
                  echo checkpoint-three
                fi
                echo worker-$COLOR >> trace
`;

const test = base.extend({
  stack: async ({ context }, use) =>
    withStack(workspace, [], async ({ address, cwd, ws }) => {
      const signal = (name) => writeFileSync(join(cwd, name), "");
      try {
        await use({
          pause: () => signal("pause"),
          open: (id = "blue") => openTab(context, address, id),
          trace: () =>
            readFileSync(join(cwd, "trace"), "utf8").trim().split("\n"),
          status: () => JSON.parse(ws("status", "--json")),
          async advance() {
            signal("advance");
            await expect
              .poll(() => existsSync(join(cwd, "advanced")))
              .toBe(true);
          },
          release: () => signal("release"),
        });
      } finally {
        // Unblock hooks even when an assertion fails mid-switch.
        rmSync(join(cwd, "pause"), { force: true });
        signal("advance");
        signal("release");
      }
    }),
});

const profile = (page) => page.locator("nav .profileTrigger");
const dialog = (page) => page.getByRole("dialog");
const cancel = (page) => dialog(page).locator(".cancelJob");

async function begin(page, id = "green") {
  await chooseProfile(page, id);
  await dialog(page).getByRole("button", { name: "Stop and start" }).click();
}

async function logs(page, count) {
  const messages = dialog(page)
    .locator(".logMessage")
    .filter({ hasText: /checkpoint-/ });
  await expect(messages).toHaveText(
    ["checkpoint-one", "checkpoint-two", "checkpoint-three"].slice(0, count),
  );
}

async function progress(page, count) {
  await expect(dialog(page).locator("h2")).toContainText("blue -> green");
  await expect(dialog(page).locator("progress")).toHaveAttribute("max", "2");
  await expect(dialog(page).locator("progress")).toHaveAttribute("value", "1");
  await expect(
    dialog(page).locator(".step").filter({ hasText: "storage" }),
  ).toContainText("Running");
  await expect(
    dialog(page).locator(".step").filter({ hasText: "worker" }),
  ).toContainText(/Preparing|Starting/);
  await logs(page, count);
  await expect(cancel(page)).toBeEnabled();
}

async function observe(page) {
  await page.locator(".jobTitle").first().click();
  await progress(page, 1);
}

const start = ["start-blue", "worker-blue", "stop-blue", "start-green"];

async function finish(stack, pages, abort) {
  const [page] = pages;
  if (abort) await cancel(page).click();
  else stack.release();
  await verifyResult(stack, pages, abort);
}

async function verifyResult(stack, pages, abort) {
  for (const current of pages) {
    await expect(dialog(current).locator(".phase")).toHaveText(
      abort ? "Cancelled" : "Done",
    );
    await expect(current.locator(".liveBar")).toHaveCount(0);
    await logs(current, abort ? 2 : 3);
    await expect(profile(current)).toHaveJSProperty("value", "green");
    await expect(profile(current)).toBeEnabled();
  }
  const status = stack.status();
  expect(status.profile).toBe("green");
  expect(status.services.map((s) => s.state)).toEqual(
    Array(2).fill(abort ? "stopped" : "running"),
  );
  expect(stack.trace()).toEqual([
    ...start,
    abort ? "stop-green" : "worker-green",
  ]);
}

const tabModes = [
  "online",
  "reload",
  "disconnect",
  "disconnect+reload",
  "close",
];
const scenarios = tabModes.flatMap((first) => [
  [first],
  ...tabModes.map((second) => [first, second]),
]);

async function disrupt(tab, mode) {
  if (mode === "close") return tab.page.close();
  if (mode === "reload") return tab.page.reload();
  if (mode.startsWith("disconnect")) {
    await tab.interrupt();
    await expect(cancel(tab.page)).toBeDisabled();
    if (mode === "disconnect+reload") await tab.reload();
  }
}

for (const abort of [false, true]) {
  for (const modes of scenarios) {
    test(`${abort ? "cancel" : "complete"} switch - ${modes.join(" / ")}`, async ({
      stack,
    }) => {
      const tabs = await Promise.all(modes.map(() => stack.open()));
      await begin(tabs[0].page);
      await progress(tabs[0].page, 1);
      expect(stack.trace()).toEqual(start);
      if (tabs[1]) await observe(tabs[1].page);

      await Promise.all(tabs.map((tab, i) => disrupt(tab, modes[i])));
      await stack.advance();
      // The second line was emitted while these tabs could not receive it.
      for (const [i, mode] of modes.entries()) {
        if (mode === "disconnect") await logs(tabs[i].page, 1);
      }
      await Promise.all(
        tabs.map((tab, i) =>
          modes[i].startsWith("disconnect") ? tab.reconnect() : undefined,
        ),
      );

      // Use the observer for cancellation whenever it survives.
      const pages = tabs
        .map((tab) => tab.page)
        .filter((page) => !page.isClosed())
        .reverse();
      if (!pages.length) {
        const fresh = await stack.open();
        await fresh.page.locator(".jobTitle").first().click();
        pages.push(fresh.page);
      }
      for (const page of pages) await progress(page, 2);
      await finish(stack, pages, abort);
    });
  }

  test(`recover a switch ${abort ? "cancelled" : "completed"} while the initiator was disconnected`, async ({
    stack,
  }) => {
    const first = await stack.open();
    const second = await stack.open();
    await begin(first.page);
    await progress(first.page, 1);
    await observe(second.page);
    await disrupt(first, "disconnect");
    await stack.advance();
    await progress(second.page, 2);
    await finish(stack, [second.page], abort);
    await first.reconnect();
    await verifyResult(stack, [first.page], abort);
  });
}

test("dismiss or select without restarting running processes", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await chooseProfile(page, "green");
  await dialog(page).getByRole("button", { name: "Close" }).click();
  await expect(profile(page)).toHaveJSProperty("value", "blue");
  await chooseProfile(page, "green");
  await dialog(page).getByRole("button", { name: "Without restart" }).click();
  await expect(profile(page)).toHaveJSProperty("value", "green");
  expect(stack.trace()).toEqual(["start-blue", "worker-blue"]);
  expect(stack.status().services.map((s) => s.state)).toEqual([
    "running",
    "running",
  ]);
});

test("@golden switch back and remember the source profile after reload", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await begin(page);
  await progress(page, 1);
  await stack.advance();
  await progress(page, 2);
  await finish(stack, [page], false);
  await dialog(page).getByRole("button", { name: "Close" }).click();
  await begin(page, "blue");
  await expect(dialog(page).locator(".phase")).toHaveText("Done");
  await page.reload();
  await expect(profile(page)).toHaveJSProperty("value", "blue");
  expect(stack.status().profile).toBe("blue");
  expect(stack.trace()).toEqual([
    ...start,
    "worker-green",
    "stop-green",
    "start-blue",
    "worker-blue",
  ]);
});

test("cancel during shutdown before the profile changes", async ({ stack }) => {
  const tab = await stack.open();
  const { page } = tab;
  stack.pause();
  await begin(page);
  await expect(
    dialog(page).locator(".logMessage").filter({ hasText: "stopping-worker" }),
  ).toHaveCount(1);
  await disrupt(tab, "disconnect+reload");
  await tab.reconnect();
  await expect(
    dialog(page).locator(".logMessage").filter({ hasText: "stopping-worker" }),
  ).toHaveCount(1);
  await cancel(page).click();
  await expect(dialog(page).locator(".phase")).toHaveText("Cancelled");
  await expect(profile(page)).toHaveJSProperty("value", "blue");
  expect(stack.trace()).toEqual(["start-blue", "worker-blue"]);
  expect(stack.status().services.map((s) => s.state)).toEqual([
    "running",
    "running",
  ]);
});
