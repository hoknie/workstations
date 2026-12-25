import { expect } from "playwright/test";

import {
  button,
  checkResult,
  details,
  logs,
  observe,
  progress,
  run,
  test,
  verify,
} from "./action-stack.mjs";
import { cancel, dialog, disrupt, finish, phase } from "./processes.mjs";

const modes = [
  "online",
  "offline",
  "reload",
  "offline-reload",
  "close",
  "late",
];
for (const status of ["Done", "Error", "Cancelled"]) {
  for (const origin of modes)
    for (const observer of modes) {
      test(status + " - " + origin + " / " + observer, async ({ stack }) => {
        if (status === "Error") stack.fail();
        const tabs = await Promise.all([stack.open(), stack.open()]);
        const [a, b] = tabs.map((tab) => tab.page);
        await Promise.all([details(a), details(b)]);
        await run(a);
        await progress(a, ["begin"]);
        await expect(button(b, "Quick check")).toBeDisabled();
        await expect(button(b, "Restart worker")).toBeDisabled();
        await observe(b);
        await progress(b, ["begin"]);
        const pair = [origin, observer];
        await Promise.all(tabs.map((tab, i) => disrupt(tab, pair[i])));
        stack.advance();
        const steps = ["begin", "middle"];
        await expect.poll(stack.trace).toEqual(steps);
        for (const [i, mode] of pair.entries())
          if (["offline", "late"].includes(mode))
            await logs(tabs[i].page, ["begin"]);
        await Promise.all(
          tabs.map((tab, i) =>
            pair[i].startsWith("offline") ? tab.reconnect() : undefined,
          ),
        );
        const pages = tabs
          .filter((_, i) => !["late", "close"].includes(pair[i]))
          .map((t) => t.page);
        if (!pages.length) {
          const fresh = await stack.open();
          await observe(fresh.page);
          pages.push(fresh.page);
        }
        for (const page of pages) await progress(page, steps);
        expect(stack.alive()).toBe(true);
        if (status === "Cancelled") await cancel(pages.at(-1)).click();
        else {
          stack.release();
          steps.push(status === "Done" ? "end" : "failed");
        }
        await phase(pages[0], status);
        for (const [i, mode] of pair.entries())
          if (mode === "late") {
            await tabs[i].reconnect();
            pages.push(tabs[i].page);
          }
        for (const page of pages) await checkResult(page, status, steps);
        await verify(stack, steps);
        for (const page of [a, b])
          if (!page.isClosed())
            await expect(button(page, "Quick check")).toBeEnabled();
      });
    }
}

test("decline the prompt without dispatching or adding history", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await details(page);
  await run(page, "Inspect files", false);
  await expect(dialog(page)).toHaveCount(0);
  await button(page, "Back to resources").click();
  await page.locator(".activityButton").click();
  await expect(dialog(page)).toContainText("No completed actions yet");
  await verify(stack, []);
});

test("exec permission hides commands but allows a permitted built-in action", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await details(page, "limited");
  await expect(button(page, "Inspect files")).toHaveCount(0);
  await expect(button(page, "Launch limited")).toBeEnabled();
  await verify(stack, []);
});

test("named built-ins change the actual process and refresh both tabs", async ({
  stack,
}) => {
  const [{ page: a }, { page: b }] = await Promise.all([
    stack.open(),
    stack.open(),
  ]);
  await details(a);
  for (const [action, on] of [
    ["Halt worker", false],
    ["Launch worker", true],
    ["Recycle worker", true],
  ]) {
    await run(a, action);
    await finish(a);
    for (const page of [a, b])
      await expect(
        button(page, on ? "Stop worker" : "Start worker"),
      ).toBeEnabled();
    expect(stack.running()).toEqual(on ? ["worker"] : []);
  }
  await expect.poll(() => new Set(stack.starts()).size).toBe(3);
});

test("silent and fast actions do not reuse each other's output", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await details(page);
  for (const name of ["Quick check", "Silent check", "Quick check"]) {
    await run(page, name);
    await phase(page, "Done");
    const silent = name === "Silent check";
    await logs(page, silent ? [] : ["quick"]);
    await expect(dialog(page).locator("pre")).toHaveCount(silent ? 0 : 1);
    await finish(page);
  }
  await verify(stack, ["quick", "silent", "quick"]);
});

test("@golden cancel from the live bar kills the child process and leaves the service running", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await details(page);
  await run(page, "Wait for child");
  await logs(page, ["child"]);
  expect(stack.alive()).toBe(true);
  await button(page, "Close").click();
  await page.locator(".cancelJob").click();
  await expect(page.locator(".liveBar")).toHaveCount(0);
  await verify(stack, []);
});

test("reload keeps a background operation in history without the page banner", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.setViewportSize({ width: 652, height: 854 });
  await details(page);
  await run(page, "Wait for child");
  await logs(page, ["child"]);
  await button(page, "Close").click();
  await expect(page.locator(".liveBar")).toBeVisible();
  await page.reload();
  await expect(button(page, "Restart worker")).toBeDisabled();
  await expect(page.locator(".liveBar")).toHaveCount(0);
  await page.locator(".activityButton").click();
  await dialog(page).locator(".jobTitle").click();
  await logs(page, ["child"]);
  await cancel(page).click();
  await finish(page, "Cancelled");
  await verify(stack, []);
});

test("reconnect twice without losing or duplicating long operation output", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  await details(page);
  await run(page, "Long report");
  const lines = Array.from({ length: 425 }, (_, i) => "line-" + (i + 1));
  await logs(page, lines);
  for (let i = 0; i < 2; i++) {
    await disrupt(tab, "offline");
    await tab.reconnect();
    await logs(page, lines);
    await expect(cancel(page)).toBeEnabled();
  }
  stack.release();
  await phase(page, "Done");
  await logs(page, lines);
  const fullLog = await dialog(page).locator(".logRow").allTextContents();
  await expect(dialog(page).locator("pre")).toHaveText(
    Array.from({ length: 425 }, (_, i) => "action-line-" + (i + 1)).join("\n"),
  );
  await finish(page);
  await page.reload();
  await page.locator(".activityButton").click();
  await dialog(page).locator(".activityRow").click();
  await logs(page, lines);
  expect(await dialog(page).locator(".logRow").allTextContents()).toEqual(
    fullLog,
  );
});

for (const status of ["Done", "Error", "Cancelled"]) {
  test(
    status + " - history retains a single summary without persisting raw logs",
    async ({ stack }) => {
      const [{ page: a }, { page: b }] = await Promise.all([
        stack.open(),
        stack.open(),
      ]);
      if (status === "Error") stack.fail();
      await details(a);
      await run(a);
      await progress(a, ["begin"]);
      await observe(b);
      stack.advance();
      const steps = ["begin", "middle"];
      await progress(b, steps);
      if (status === "Cancelled") await cancel(b).click();
      else {
        stack.release();
        steps.push(status === "Done" ? "end" : "failed");
      }
      for (const page of [a, b]) {
        await checkResult(page, status, steps);
        if (page === a) await button(a, "Back to resources").click();
        for (const restored of [false, true]) {
          if (restored) await page.reload();
          await page.locator(".activityButton").click();
          const item = dialog(page).locator(".activityRow");
          await expect(item).toHaveCount(1);
          await expect(item).toContainText("Inspect files - worker");
          await expect(item).toContainText(status);
          await item.click();
          await logs(page, steps);
          expect(
            await page.evaluate(() =>
              JSON.stringify([
                globalThis.sessionStorage,
                globalThis.localStorage,
              ]),
            ),
          ).not.toContain("action-begin");
        }
      }
      await verify(stack, steps);
    },
  );

  test(
    status +
      " - switch to service logs during an action and recover the timeline",
    async ({ stack }) => {
      const tab = await stack.open();
      const { page } = tab;
      if (status === "Error") stack.fail();
      await details(page);
      await run(page);
      await progress(page, ["begin"]);
      await expect(dialog(page).locator(".jobResources")).toHaveJSProperty(
        "open",
        false,
      );
      await dialog(page).locator(".jobSummary").click();
      await dialog(page).locator(".stepFilter").click();
      await button(page, "Show all resources").click();
      await dialog(page).getByRole("button", { name: "Logs worker" }).click();
      await phase(page, "Live");
      await expect(dialog(page).locator(".logMessage")).toHaveText([
        "worker-stream",
      ]);
      await tab.interrupt();
      await phase(page, "Disconnected");
      stack.advance();
      const steps = ["begin", "middle"];
      await expect.poll(stack.trace).toEqual(steps);
      await tab.reconnect();
      await phase(page, "Live");
      await expect(dialog(page).locator(".logMessage")).toHaveText([
        "worker-stream",
      ]);
      await button(page, "Close").click();
      await observe(page);
      await progress(page, steps);
      if (status === "Cancelled") await cancel(page).click();
      else {
        stack.release();
        steps.push(status === "Done" ? "end" : "failed");
      }
      await checkResult(page, status, steps);
      await run(page, "Quick check");
      await finish(page);
      await verify(stack, [...steps, "quick"]);
    },
  );
}
