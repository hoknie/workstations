import { expect } from "playwright/test";

import {
  cancel,
  dialog,
  disrupt,
  finish,
  phase,
  processTests,
} from "./processes.mjs";

const resources = { alpha: null, beta: "alpha", gamma: "beta", manual: null };
const test = processTests({ resources, manual: ["manual"] });
const automatic = ["alpha", "beta", "gamma"];
const starts = automatic.map((id) => "start-" + id);
const stops = automatic
  .slice()
  .reverse()
  .map((id) => "stop-" + id);
const button = (page, name) => page.getByRole("button", { name, exact: true });
async function stackAction(page, action, accept = true) {
  await page
    .getByRole("button", { name: new RegExp("^" + action + " stack ") })
    .click();
  await button(dialog(page), accept ? action : "Cancel").click();
}
const start = (page) => stackAction(page, "Start");
const stop = (page, accept) => stackAction(page, "Stop", accept);
async function observe(page) {
  await page.locator(".jobTitle").first().click();
}
async function markers(page, expected) {
  await expect(
    dialog(page)
      .locator(".logMessage")
      .filter({ hasText: /^(checkpoint|released)-/ }),
  ).toHaveText(expected);
}
async function progress(page, down, events) {
  await markers(page, events);
  const bar = dialog(page).locator("progress");
  await expect(bar).toHaveAttribute("max", "3");
  if (down) await expect(cancel(page)).toHaveCount(0);
  else {
    await expect(bar).toHaveAttribute("value", events.length === 1 ? "0" : "2");
    await expect(cancel(page)).toBeEnabled();
  }
}
async function verify(stack, pages, running, trace) {
  const expected = Object.fromEntries(
    Object.keys(resources).map((id) => [
      id,
      running.includes(id) ? "running" : "stopped",
    ]),
  );
  expect(stack.status()).toEqual(expected);
  expect(stack.trace()).toEqual(trace);
  for (const page of pages) {
    const stopped = automatic.filter((id) => !running.includes(id)).length;
    for (const action of ["Start", "Restart", "Stop"]) {
      const count = action === "Start" ? stopped : running.length;
      await expect(button(page, action + " stack (" + count + ")")).toBeEnabled(
        { enabled: count > 0 },
      );
    }
    await expect(
      page.getByText(new RegExp("^" + running.length + " of 4 running")),
    ).toBeVisible();
    for (const id of Object.keys(resources)) {
      await expect(
        button(page, (running.includes(id) ? "Stop " : "Start ") + id),
      ).toBeEnabled();
    }
  }
}

// Each tab independently returns during the command, after it, or never.
const modes = [
  "online",
  "offline",
  "reload",
  "offline-reload",
  "close",
  "late",
];
for (const outcome of ["start", "cancel", "stop"]) {
  const down = outcome === "stop";
  const abort = outcome === "cancel";
  const trace = down ? stops : starts;
  const first = trace[0],
    last = trace.at(-1);
  const before = ["checkpoint-" + first];
  const during = [...before, "released-" + first, "checkpoint-" + last];
  const after = abort ? during : [...during, "released-" + last];
  test.describe(outcome + " stack", () => {
    test.use({ initial: [down ? automatic : [], { scope: "test" }] });
    for (const origin of modes)
      for (const observer of modes) {
        test(origin + " / " + observer, async ({ stack }) => {
          stack.pause(first);
          stack.pause(last);
          const tabs = await Promise.all([stack.open(), stack.open()]);
          const [a, b] = tabs.map((tab) => tab.page);
          if (down) await stop(a);
          else await start(a);
          await progress(a, down, before);
          for (const control of await b
            .locator(".intro .controls button")
            .all())
            await expect(control).toBeDisabled();
          await observe(b);
          await progress(b, down, before);
          const pair = [origin, observer];
          await Promise.all(tabs.map((tab, i) => disrupt(tab, pair[i])));
          // The middle process changes state while subscriptions are interrupted.
          stack.advance(first);
          await expect.poll(stack.trace).toEqual(trace);
          await Promise.all(
            tabs.map((tab, i) =>
              pair[i].startsWith("offline") ? tab.reconnect() : undefined,
            ),
          );
          const pages = tabs
            .filter((_, i) => !["close", "late"].includes(pair[i]))
            .map((tab) => tab.page);
          if (!pages.length) {
            const fresh = await stack.open();
            await observe(fresh.page);
            pages.push(fresh.page);
          }
          for (const page of pages) await progress(page, down, during);
          if (abort) await cancel(pages.at(-1)).click();
          else stack.release();
          const result = abort ? "Cancelled" : "Done";
          await phase(pages[0], result);
          for (const [i, mode] of pair.entries())
            if (mode === "late") {
              await tabs[i].reconnect();
              pages.push(tabs[i].page);
            }
          for (const page of pages) {
            await phase(page, result);
            await markers(page, after);
            await finish(page, result);
          }
          await verify(
            stack,
            pages,
            down || abort ? [] : automatic,
            abort ? [...starts, "stop-beta", "stop-alpha"] : trace,
          );
        });
      }
  });
}

test("@golden decline shutdown, disable empty actions and start again from the other tab", async ({
  stack,
}) => {
  const [{ page: a }, { page: b }] = await Promise.all([
    stack.open(),
    stack.open(),
  ]);
  const pages = [a, b];
  await start(a);
  await finish(a);
  await verify(stack, pages, automatic, starts);
  const original = automatic.map(stack.pids);
  await stop(a, false);
  // Reproduce the pointer landing on a dependency trigger when Cancel disappears.
  const dependencies = a.locator('[data-resource="beta"] .deps');
  await dependencies.hover();
  await expect(dependencies).toHaveAttribute("aria-expanded", "true");
  await expect(dialog(a)).toHaveCount(0);
  await verify(stack, pages, automatic, starts);
  await stop(a);
  await finish(a);
  const trace = [...starts, ...stops];
  await verify(stack, pages, [], trace);
  await start(b);
  await finish(b);
  await verify(stack, pages, automatic, [...trace, ...starts]);
  for (const [i, id] of automatic.entries()) {
    expect(original[i]).toHaveLength(1);
    await expect.poll(() => new Set(stack.pids(id)).size).toBe(2);
  }
});

test("global actions ignore filters and include manually started processes on shutdown", async ({
  stack,
}) => {
  const { page } = await stack.open();
  const query = page.getByRole("searchbox", { name: "Find resource" });
  await query.fill("manual");
  await page.getByRole("checkbox", { name: "Select manual" }).check();
  await start(page);
  await finish(page);
  await query.clear();
  await verify(stack, [page], automatic, starts);
  await button(page, "Start manual").click();
  await finish(page);
  await verify(
    stack,
    [page],
    [...automatic, "manual"],
    [...starts, "start-manual"],
  );
  await query.fill("alpha");
  await page.getByRole("checkbox", { name: "Select alpha" }).check();
  await stop(page);
  await finish(page);
  await expect(page.locator(".batch")).toHaveCount(0);
  await query.clear();
  const trace = stack.trace();
  expect(trace.filter((step) => step.endsWith("-manual"))).toEqual([
    "start-manual",
    "stop-manual",
  ]);
  expect(trace.filter((step) => !step.endsWith("-manual"))).toEqual([
    ...starts,
    ...stops,
  ]);
  await verify(stack, [page], [], trace);
});

for (const index of [0, 1, 2]) {
  test(
    "cancel during " + starts[index] + " and retry from live bar",
    async ({ stack }) => {
      const { page } = await stack.open();
      const step = starts[index];
      stack.pause(step);
      await start(page);
      await markers(page, ["checkpoint-" + step]);
      await button(page, "Close").click();
      await page.locator(".cancelJob").click();
      await expect(page.locator(".liveBar")).toHaveCount(0);
      const trace = [...starts.slice(0, index + 1), ...stops.slice(3 - index)];
      await verify(stack, [page], [], trace);
      stack.release();
      await start(page);
      await finish(page);
      await verify(stack, [page], automatic, [...trace, ...starts]);
    },
  );
}

test.describe("partly running stack", () => {
  test.use({ initial: [["alpha", "manual"], { scope: "test" }] });
  test("restart and stop skip stopped resources and include manual processes", async ({
    stack,
  }) => {
    const { page } = await stack.open();
    const active = ["alpha", "manual"];
    await button(page, "Restart stack (2)").click();
    await expect(dialog(page).locator(".confirmationTargets li")).toHaveText(
      active,
    );
    await button(dialog(page), "Restart").click();
    await finish(page);
    for (const id of active) expect(new Set(stack.pids(id)).size).toBe(2);
    const restarted = stack.trace();
    expect(restarted.slice().sort()).toEqual([
      "start-alpha",
      "start-manual",
      "stop-alpha",
      "stop-manual",
    ]);
    await verify(stack, [page], active, restarted);
    await stop(page);
    await finish(page);
    expect(stack.trace().slice(4).sort()).toEqual([
      "stop-alpha",
      "stop-manual",
    ]);
    await verify(stack, [page], [], stack.trace());
  });
  test("repeated disconnects and cancellation preserve pre-existing processes", async ({
    stack,
  }) => {
    const tab = await stack.open();
    const { page } = tab;
    const initial = ["alpha", "manual"];
    const original = initial.map(stack.pids);
    stack.pause("start-gamma");
    await start(page);
    for (let i = 0; i < 2; i++) {
      await markers(page, ["checkpoint-start-gamma"]);
      await disrupt(tab, "offline");
      await tab.reconnect();
    }
    await markers(page, ["checkpoint-start-gamma"]);
    await cancel(page).click();
    await finish(page, "Cancelled");
    await verify(stack, [page], initial, [
      "start-beta",
      "start-gamma",
      "stop-beta",
    ]);
    expect(initial.map(stack.pids)).toEqual(original);
  });
});

for (const down of [false, true]) {
  const steps = down ? stops : starts;
  const run = down ? stop : start;
  test.describe(down ? "shutdown failures" : "startup failures", () => {
    test.use({ initial: [down ? automatic : [], { scope: "test" }] });
    for (const [index, step] of steps.entries()) {
      test(
        step + " fails offline and retries only unfinished work",
        async ({ stack }) => {
          const [a, b] = await Promise.all([stack.open(), stack.open()]);
          stack.pause(step);
          stack.fail(step);
          await run(a.page);
          await markers(a.page, ["checkpoint-" + step]);
          await observe(b.page);
          await a.interrupt();
          stack.release();
          await finish(b.page, "Error");
          await a.reconnect();
          await finish(a.page, "Error");
          const trace = steps.slice(0, index + 1);
          const pages = [a.page, b.page];
          await verify(
            stack,
            pages,
            automatic.slice(0, down ? 3 - index : index),
            trace,
          );
          stack.recover(step);
          await run(b.page);
          await finish(b.page);
          await verify(stack, pages, down ? [] : automatic, [
            ...trace,
            ...steps.slice(index),
          ]);
        },
      );
    }
  });
}
