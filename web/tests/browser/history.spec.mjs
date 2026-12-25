import { expect } from "playwright/test";

import {
  button,
  details,
  logs,
  observe,
  progress,
  run,
  test,
  verify,
} from "./action-stack.mjs";
import { cancel, dialog, finish, phase, processTests } from "./processes.mjs";

const rows = (page) => dialog(page).locator(".activityRow");
const summary = "Summary without command output or logs";
const close = (page) => button(page, "Close").click();
const back = (page) => button(page, "Back to resources").click();
const saved = (page) =>
  rows(page).evaluateAll((items) =>
    items.map((el) => ({
      id: el.dataset.operation,
      finishedAt: Date.parse(el.querySelector("time").dateTime),
    })),
  );
const open = (page) => page.locator(".activityButton").click();
const names = (page) => rows(page).locator("strong");

async function history(page, titles) {
  const labels = titles.map((title) => title + " - worker");
  const latest = page.locator(".activityButton");
  await expect(latest).toHaveAccessibleName("Activity history");
  await expect(latest).toHaveText("");
  await open(page);
  await expect(names(page)).toHaveText(labels);
  await expect(dialog(page).locator(".activityDetails")).toHaveCount(0);
}

async function record(page, index, status, restored = false) {
  const row = rows(page).nth(index);
  await expect(row.locator(".activityResult")).toHaveText(status);
  await expect(row).toContainText("test");
  await row.click();
  await expect(row).toHaveAttribute("aria-expanded", "true");
  await expect(dialog(page).locator(".activityDetails")).toHaveCount(1);
  await expect(dialog(page).locator(".jobResources")).toHaveJSProperty(
    "open",
    false,
  );
  await expect(dialog(page).locator("button.stepFilter")).toHaveCount(1);
  await expect(dialog(page).getByText(summary)).toHaveCount(0);
  await expect(dialog(page).locator(".stepFilter")).toHaveText("worker");
  if (restored) {
    await expect(dialog(page).locator("pre")).toHaveCount(0);
    await expect(dialog(page).locator(".logRow").first()).toBeVisible();
  }
}

async function invoke(page, name) {
  await run(page, name);
  await finish(page);
}

test.describe("history window", () => {
  test.use({
    extraActions: Array.from(
      { length: 17 },
      (_, i) =>
        "          report" +
        i +
        ": {name: Report " +
        i +
        ", command: 'echo report-" +
        i +
        " >> trace && echo action-report-" +
        i +
        "'}",
    ).join("\n"),
  });
  for (const reload of [false, true]) {
    test(
      "14, 15, 16 and 17 completions " +
        (reload ? "with reloads" : "without reloads"),
      async ({ stack }) => {
        const { page } = await stack.open();
        let previous = [];
        for (let i = 0; i < 17; i++) {
          if (i === 0 || i >= 14) await details(page);
          await invoke(page, "Report " + i);
          if (i < 13) continue;
          await back(page);
          const count = Math.min(i + 1, 15);
          const titles = Array.from(
            { length: count },
            (_, j) => "Report " + (i - j),
          );
          await history(page, titles);
          const entries = await saved(page);
          expect(entries).toHaveLength(count);
          expect(new Set(entries.map((e) => e.id)).size).toBe(count);
          if (previous.length)
            expect(entries.slice(1)).toEqual(previous.slice(0, 14));
          previous = entries;
          for (const index of [0, 7, count - 1]) {
            const restored = reload && i >= 14 && index > 0;
            await record(page, index, "Done", restored);
            const timestamp = await rows(page)
              .nth(index)
              .locator("time")
              .getAttribute("datetime");
            expect(Date.parse(timestamp)).toBe(entries[index].finishedAt);
            await logs(page, ["report-" + (i - index)]);
            if (!restored) {
              await expect(dialog(page).locator("pre")).toHaveText(
                "action-report-" + (i - index),
              );
            }
          }
          await rows(page).last().click();
          await expect(dialog(page).locator(".activityDetails")).toHaveCount(0);
          await close(page);
          if (reload) {
            await page.reload();
            await history(page, titles);
            await record(page, 0, "Done", true);
            expect(await saved(page)).toEqual(entries);
            await close(page);
          }
        }
        expect(stack.trace()).toEqual(
          Array.from({ length: 17 }, (_, i) => "report-" + i),
        );
      },
    );
  }
});

const modes = ["online", "reconnect", "reload", "late", "reload-late"];
for (const status of ["Done", "Error", "Cancelled"]) {
  for (const first of modes)
    for (const second of modes) {
      test(
        status + " history - " + first + " / " + second,
        async ({ stack }) => {
          if (status === "Error") stack.fail();
          const a = await stack.open();
          await details(a.page);
          await invoke(a.page, "Quick check");
          // A late subscriber receives the same workspace history.
          const b = await stack.open();
          await run(a.page);
          await progress(a.page, ["begin"]);
          await close(a.page);
          await back(a.page);
          const tabs = [a, b];
          const pair = [first, second];
          const prior = [["Quick check"], ["Quick check"]];
          for (const [i, tab] of tabs.entries()) {
            await history(tab.page, prior[i]);
            if (i === 0) {
              await record(tab.page, 0, "Done");
              await logs(tab.page, ["quick"]);
            }
            if (pair[i] !== "online") {
              await tab.interrupt();
              await expect(names(tab.page)).toHaveCount(prior[i].length);
              if (pair[i].startsWith("reload")) await tab.reload();
            }
          }
          // An independent controller can finish the command while both readers are offline.
          const { page: control } = await stack.open();
          await observe(control);
          stack.advance();
          const steps = ["begin", "middle"];
          await progress(control, steps);
          for (const [i, mode] of pair.entries()) {
            if (mode === "reconnect" || mode === "reload")
              await tabs[i].reconnect();
          }
          if (status === "Cancelled") await cancel(control).click();
          else {
            stack.release();
            steps.push(status === "Done" ? "end" : "failed");
          }
          await phase(control, status);
          for (const [i, tab] of tabs.entries()) {
            const { page } = tab;
            const reset = pair[i].startsWith("reload");
            if (pair[i].includes("late")) await tab.reconnect();
            const titles = ["Inspect files", ...prior[i]];
            if (reset) await history(page, titles);
            else {
              await expect(names(page)).toHaveText(
                titles.map((t) => t + " - worker"),
              );
              if (i === 0) {
                await expect(rows(page).nth(1)).toHaveAttribute(
                  "aria-expanded",
                  "true",
                );
                await logs(page, ["quick"]);
              }
            }
            await record(page, 0, status);
            await logs(page, steps);
            if (status === "Done")
              await expect(dialog(page).locator("pre")).toContainText(
                "action-end",
              );
            if (status === "Error")
              await expect(dialog(page).getByRole("alert")).toContainText("7");
            if (i === 0) await record(page, 1, "Done", reset);
            const entries = await saved(page);
            expect(entries).toHaveLength(titles.length);
            expect(
              await page.evaluate(() =>
                globalThis.sessionStorage.getItem("ws.activity"),
              ),
            ).toBeNull();
            await page.reload();
            await history(page, titles);
            await record(page, 0, status, true);
            if (status === "Error")
              await expect(dialog(page).getByRole("alert")).toContainText("7");
            expect(await saved(page)).toEqual(entries);
          }
          await verify(stack, ["quick", ...steps]);
        },
      );
    }
}

for (const reload of [false, true]) {
  test(
    "history links to live service logs " +
      (reload ? "after reload" : "before reload"),
    async ({ stack }) => {
      const tab = await stack.open();
      const { page } = tab;
      await details(page);
      await invoke(page, "Quick check");
      await back(page);
      if (reload) await page.reload();
      await history(page, ["Quick check"]);
      await record(page, 0, "Done", reload);
      const snapshot = await saved(page);
      await dialog(page).locator(".jobSummary").click();
      await dialog(page).getByRole("button", { name: "Logs worker" }).click();
      await phase(page, "Live");
      const stream = dialog(page).locator(".logMessage");
      await expect(stream).toHaveText(["worker-stream"]);
      await tab.interrupt();
      await phase(page, "Disconnected");
      await tab.reconnect();
      await phase(page, "Live");
      await expect(stream).toHaveText(["worker-stream"]);
      await close(page);
      await history(page, ["Quick check"]);
      await record(page, 0, "Done", reload);
      await logs(page, ["quick"]);
      expect(await saved(page)).toEqual(snapshot);
    },
  );

  test(
    "recover a missed completion alongside a newer active job, reload=" +
      reload,
    async ({ stack }) => {
      const [{ page: a }, b] = await Promise.all([stack.open(), stack.open()]);
      await details(a);
      const withheld = b.holdNext((event) => event.type === "finished");
      await invoke(a, "Quick check");
      await withheld;
      await expect(b.page.locator(".jobTitle")).toContainText("Quick check");
      await b.interrupt();
      if (reload) await b.reload();
      await run(a);
      await progress(a, ["begin"]);
      await b.reconnect();
      await expect(b.page.locator(".jobTitle")).toContainText("Inspect files");
      await history(b.page, ["Quick check"]);
      await record(b.page, 0, "Done");
      await logs(b.page, ["quick"]);
      await close(b.page);
      await cancel(a).click();
      await finish(a, "Cancelled");
      await history(b.page, ["Inspect files", "Quick check"]);
      await record(b.page, 0, "Cancelled");
      await logs(b.page, ["begin"]);
      await record(b.page, 1, "Done");
      await logs(b.page, ["quick"]);
      await verify(stack, ["quick", "begin"]);
    },
  );
}

test("repeated reconnects keep identical action names distinct and preserve expansion", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  await details(page);
  for (let i = 0; i < 3; i++) await invoke(page, "Quick check");
  await back(page);
  await history(page, Array(3).fill("Quick check"));
  await record(page, 1, "Done");
  const snapshot = await saved(page);
  expect(new Set(snapshot.map((item) => item.id)).size).toBe(3);
  for (let i = 0; i < 2; i++) {
    await tab.interrupt();
    await logs(page, ["quick"]);
    await tab.reconnect();
    await expect(rows(page).nth(1)).toHaveAttribute("aria-expanded", "true");
    await expect(rows(page)).toHaveCount(3);
    expect(await saved(page)).toEqual(snapshot);
  }
  await verify(stack, Array(3).fill("quick"));
});

test("empty history ignores refresh, logs, declined actions and offline reloads", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  await button(page, "Refresh").click();
  await details(page);
  await run(page, "Inspect files", false);
  await button(page, "Logs worker").click();
  await phase(page, "Live");
  await close(page);
  await back(page);
  await tab.interrupt();
  await tab.reload();
  await tab.reconnect();
  await history(page, []);
  await expect(dialog(page)).toContainText("No completed actions yet");
  expect(await saved(page)).toEqual([]);
  await verify(stack, []);
});

test("restored summaries and current output stay separate across multiple reloads", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await details(page);
  await invoke(page, "Silent check");
  await page.reload();
  await invoke(page, "Quick check");
  await back(page);
  const labels = ["Quick check", "Silent check"];
  await history(page, labels);
  await record(page, 0, "Done");
  await logs(page, ["quick"]);
  await record(page, 1, "Done", true);
  const entries = await saved(page);
  for (let i = 0; i < 2; i++) {
    await page.reload();
    await history(page, labels);
    for (const index of [0, 1]) await record(page, index, "Done", true);
    expect(await saved(page)).toEqual(entries);
  }
});

test("a newly opened tab keeps the workspace log after the original tab closes", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await details(page);
  await invoke(page, "Quick check");
  await page.close();
  const next = await stack.open();
  await history(next.page, ["Quick check"]);
  await record(next.page, 0, "Done", true);
  await logs(next.page, ["quick"]);
});

test("malformed stored history does not block the next real completion", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.evaluate(() =>
    globalThis.sessionStorage.setItem("ws.activity", "{"),
  );
  await page.reload();
  await history(page, []);
  await close(page);
  await details(page);
  await invoke(page, "Quick check");
  await back(page);
  await page.reload();
  await history(page, ["Quick check"]);
  await record(page, 0, "Done", true);
});

const group = processTests({ resources: { alpha: null, beta: "alpha" } });
for (const status of ["Done", "Cancelled", "Error"]) {
  group(
    "multi-resource " + status + " keeps stages and filters logs by resource",
    async ({ stack }) => {
      stack.pause("start-beta");
      if (status === "Error") stack.fail("start-beta");
      const { page } = await stack.open();
      await button(page, "Start stack (2)").click();
      await dialog(page).locator(".confirmation .primary").click();
      await expect(dialog(page)).toContainText("checkpoint-start-beta");
      if (status === "Cancelled") await cancel(page).click();
      else stack.release();
      await finish(page, status);
      const stages =
        status === "Cancelled"
          ? ["Cancelled", "Cancelled"]
          : ["Running", status === "Error" ? "Error" : "Running"];
      for (const restored of [false, true]) {
        if (restored) await page.reload();
        await open(page);
        await expect(rows(page)).toHaveCount(1);
        await expect(rows(page).first().locator(".activityResult")).toHaveText(
          status,
        );
        await rows(page).first().click();
        const title = rows(page).first().locator("strong");
        await expect(title).toContainText("+1");
        await expect(title).toHaveAttribute("title", /alpha, beta/);
        const steps = dialog(page).locator(".step");
        await expect(steps.locator("button.stepFilter")).toHaveCount(2);
        for (const [i, name] of ["alpha", "beta"].entries()) {
          await expect(steps.filter({ hasText: name })).toContainText(
            stages[i],
          );
        }
        const markers = dialog(page)
          .locator(".logMessage")
          .filter({ hasText: "checkpoint-start-beta" });
        await expect(markers).toHaveCount(1);
        await expect(markers).toBeVisible();
        await expect(steps.first()).toBeHidden();
        await dialog(page).locator(".jobSummary").click();
        await expect(steps.first()).toBeVisible();
        await button(dialog(page), "alpha").click();
        await expect(markers).toHaveCount(0);
        await button(dialog(page), "beta").click();
        await expect(markers).toHaveCount(1);
        await button(page, "Show all resources").click();
        if (!restored && status === "Done") {
          await expect(dialog(page).locator("pre")).toContainText("alpha");
          await expect(dialog(page).locator("pre")).toContainText("beta");
        }
      }
    },
  );
}

test("@golden reloading a disconnected operation drawer recovers its result only once", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  await details(page);
  await run(page);
  await progress(page, ["begin"]);
  await tab.interrupt();
  await tab.reload();
  const { page: observer } = await stack.open();
  await observe(observer);
  stack.advance();
  await progress(observer, ["begin", "middle"]);
  stack.release();
  await phase(observer, "Done");
  await tab.reconnect();
  await phase(page, "Done");
  await logs(page, ["begin", "middle", "end"]);
  await close(page);
  await back(page);
  await history(page, ["Inspect files"]);
  await record(page, 0, "Done");
  await page.reload();
  await history(page, ["Inspect files"]);
  await record(page, 0, "Done", true);
  await verify(stack, ["begin", "middle", "end"]);
});
