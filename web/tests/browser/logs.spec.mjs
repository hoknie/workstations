import { expect } from "playwright/test";

import { services, test } from "./log-stack.mjs";

const lines = (start, end, id = "alpha") =>
  Array.from(
    { length: end - start + 1 },
    (_, i) => id + "-entry-" + (start + i),
  );
const panel = (page) => page.getByRole("dialog");
const view = (page) => panel(page).getByRole("region", { name: "Log lines" });
const button = (page, name) =>
  panel(page).getByRole("button", { name, exact: true });
const earlier = (page) => button(page, "Load 100 earlier lines");
const search = (page) => panel(page).getByRole("searchbox");
const level = (page) => panel(page).getByLabel("Log level");
const phase = (page, value) =>
  expect(panel(page).locator(".phase")).toHaveText(value);
const messages = (page) => view(page).locator(".logRow > div > .logMessage");

async function openLogs(page, id = "alpha") {
  await page.getByRole("button", { name: "Logs " + id, exact: true }).click();
  await phase(page, "Live");
}

async function verify(page, expected, more = false) {
  await expect(messages(page)).toHaveText(expected);
  await expect(earlier(page)).toHaveCount(more ? 1 : 0);
}

async function disconnect(tab) {
  await tab.interrupt();
  await phase(tab.page, "Disconnected");
  await expect(button(tab.page, "Refresh logs")).toBeDisabled();
}

async function resume(tab) {
  await tab.reconnect();
  await phase(tab.page, "Live");
}

for (const count of [0, 1, 99, 100, 101, 200, 201, 257]) {
  test(`page back through ${count} lines`, async ({ stack }) => {
    const all = lines(1, count);
    await stack.write(all);
    const { page } = await stack.open();
    await openLogs(page);
    for (let size = 100; ; size += 100) {
      await verify(page, all.slice(-size), count > size);
      if (size >= count) break;
      await earlier(page).click();
    }
    if (!count) {
      await expect(view(page)).toHaveText("Log is empty");
      await stack.write(lines(1, 2));
      await verify(page, lines(1, 2));
    }
  });
}

test("parse structured fields, filter by level and copy matching raw lines", async ({
  stack,
  context,
  browserName,
}) => {
  const raw = JSON.stringify({
    time: "12:01:00",
    level: "warn",
    message: "slow response",
    fields: { code: "Marker-42" },
  });
  await stack.write([
    "INFO Marker-42",
    raw,
    "WARN later",
    "{bad json",
    "<b>plain text</b>",
    "\x1b[31mERROR red\x1b[0m",
  ]);
  const { page } = await stack.open();
  await openLogs(page);
  await verify(page, [
    "Marker-42",
    "slow response",
    "later",
    "{bad json",
    "<b>plain text</b>",
    "red",
  ]);
  const times = view(page).locator("time");
  await expect(times).toHaveCount(6);
  await expect(times.nth(1)).toHaveText("12:01:00");
  await expect(times.first()).toHaveText(/^\d\d:\d\d:\d\d\.\d{3}Z$/);
  const captured = await times.allTextContents();
  await button(page, "Refresh logs").click();
  await expect(times).toHaveText(captured);
  await view(page).getByText("Event fields").click();
  await expect(view(page).locator("details")).toContainText("Marker-42");
  await search(page).fill("marker-42");
  await level(page).selectOption("WARN");
  await verify(page, ["slow response"]);
  if (browserName === "chromium") {
    await context.grantPermissions(["clipboard-read", "clipboard-write"], {
      origin: new URL(page.url()).origin,
    });
  } else {
    // These engines cannot grant clipboard read access. Observe successful native writes.
    await page.evaluate(() => {
      const clipboard = globalThis.navigator.clipboard;
      const write = clipboard.writeText.bind(clipboard);
      clipboard.writeText = async (value) => {
        await write(value);
        globalThis.copiedLog = value;
      };
    });
  }
  await button(page, "Copy").click();
  await expect(button(page, "Copied")).toBeVisible();
  expect(
    browserName === "chromium"
      ? await page.evaluate(() => globalThis.navigator.clipboard.readText())
      : await page.evaluate(() => globalThis.copiedLog),
  ).toBe(raw);
  await search(page).fill("missing");
  await expect(view(page)).toHaveText("No matches");
  await expect(button(page, "Copy")).toBeDisabled();
  await search(page).clear();
  await level(page).selectOption("");
  await expect(messages(page)).toHaveCount(6);
});

test("preserve identical lines and truncate oversized messages", async ({
  stack,
}) => {
  const long = "x".repeat(4096);
  await stack.write(["same", "same", long + "hidden", "same"]);
  const { page } = await stack.open();
  await openLogs(page);
  await verify(page, ["same", "same", long, "same"]);
});

test("live tail rolls, loaded history grows and refresh returns to the tail", async ({
  stack,
}) => {
  await stack.write(lines(1, 225));
  const { page } = await stack.open();
  await openLogs(page);
  await stack.write(lines(226, 230));
  await verify(page, lines(131, 230), true);
  await earlier(page).click();
  await verify(page, lines(31, 230), true);
  await stack.write(lines(231, 233));
  await verify(page, lines(31, 233), true);
  await earlier(page).click();
  await verify(page, lines(1, 233));
  await button(page, "Refresh logs").click();
  await verify(page, lines(134, 233), true);
  await stack.write(lines(234, 235));
  await verify(page, lines(136, 235), true);
});

test("scroll up to prepend history without moving the reader, then follow the tail", async ({
  stack,
}) => {
  await stack.write(lines(1, 240));
  const { page } = await stack.open();
  await openLogs(page);
  const viewport = view(page);
  const bottom = () =>
    viewport.evaluate(
      (el) => Math.abs(el.scrollHeight - el.clientHeight - el.scrollTop) < 2,
    );
  await expect.poll(bottom).toBe(true);
  await viewport.evaluate((el) => {
    el.scrollTop = 0;
  });
  await verify(page, lines(41, 240), true);
  const offset = () => viewport.evaluate((el) => el.scrollTop);
  await expect.poll(offset).toBeGreaterThan(0);
  const position = await offset();
  await stack.write(lines(241, 242));
  await verify(page, lines(41, 242), true);
  expect(await offset()).toBe(position);
  await viewport.evaluate((el) => {
    el.scrollTop = el.scrollHeight;
  });
  await stack.write(lines(243, 244));
  await verify(page, lines(41, 244), true);
  await expect.poll(bottom).toBe(true);
});

for (const loaded of [false, true]) {
  for (const gap of [0, 1, 99, 100, 135]) {
    test(`reconnect ${loaded ? "with history" : "at tail"} after ${gap} new lines`, async ({
      stack,
    }) => {
      await stack.write(lines(1, 210));
      const tab = await stack.open();
      const { page } = tab;
      await openLogs(page);
      if (loaded) await earlier(page).click();
      const start = loaded ? 11 : 111;
      await verify(page, lines(start, 210), true);
      await disconnect(tab);
      await expect(earlier(page)).toBeDisabled();
      await stack.write(lines(211, 210 + gap));
      await verify(page, lines(start, 210), true);
      await resume(tab);
      const first = loaded && gap < 100 ? 11 : 111 + gap;
      await verify(page, lines(first, 210 + gap), true);
      await earlier(page).click();
      const from = Math.max(1, first - 100);
      await verify(page, lines(from, 210 + gap), from > 1);
      await stack.write(lines(211 + gap, 212 + gap));
      await verify(page, lines(from, 212 + gap), from > 1);
    });
  }
}

for (const id of services) {
  for (const outage of ["neither", "first", "second", "both"]) {
    test(`two tabs watching alpha and ${id}, disconnect ${outage}`, async ({
      stack,
    }) => {
      const writeBoth = (start, end) =>
        Promise.all(
          services.map((name) => stack.write(lines(start, end, name), name)),
        );
      await writeBoth(1, 150);
      const tabs = await Promise.all([stack.open(), stack.open()]);
      const [a, b] = tabs.map((tab) => tab.page);
      await Promise.all([openLogs(a), openLogs(b, id)]);
      await earlier(a).click();
      await verify(a, lines(1, 150));
      await verify(b, lines(51, 150, id), true);
      const blocked = tabs.filter(
        (_, i) => outage === "both" || outage === ["first", "second"][i],
      );
      await Promise.all(blocked.map(disconnect));
      await writeBoth(151, 153);
      const end = tabs.map((tab) => (blocked.includes(tab) ? 150 : 153));
      await verify(a, lines(1, end[0]));
      await verify(b, lines(end[1] - 99, end[1], id), true);
      await Promise.all(blocked.map(resume));
      await verify(a, lines(1, 153));
      await verify(b, lines(54, 153, id), true);
      await a.close();
      await stack.write(lines(154, 155, id), id);
      await verify(b, lines(56, 155, id), true);
      await earlier(b).click();
      await verify(b, lines(1, 155, id));
    });
  }
}

test("@golden search and level survive repeated reconnects and apply to earlier pages", async ({
  stack,
}) => {
  await stack.write(["WARN match old", ...lines(1, 100), "WARN another"]);
  const tab = await stack.open();
  const { page } = tab;
  await openLogs(page);
  await level(page).selectOption("WARN");
  await search(page).fill("match");
  await expect(view(page)).toHaveText("No matches");
  await earlier(page).click();
  const expected = ["match old"];
  await verify(page, expected);
  for (const i of [1, 2]) {
    await disconnect(tab);
    await stack.write(["INFO match", "WARN match " + i, "WARN other"]);
    await resume(tab);
    expected.push("match " + i);
    await verify(page, expected);
    await expect(level(page)).toHaveValue("WARN");
    await expect(search(page)).toHaveValue("match");
  }
});

test("close offline, reconnect, switch to stderr and reopen after reload", async ({
  stack,
}) => {
  await stack.write(["private-alpha"]);
  const tab = await stack.open();
  const { page } = tab;
  await openLogs(page);
  await verify(page, ["private-alpha"]);
  await disconnect(tab);
  await button(page, "Close").click();
  await tab.reconnect();
  await expect(panel(page)).toHaveCount(0);
  await stack.write(["private-beta"], "beta");
  await openLogs(page, "beta");
  await verify(page, ["private-beta"]);
  await stack.write(["private-alpha-new"]);
  await stack.write(["private-beta-new"], "beta");
  await verify(page, ["private-beta", "private-beta-new"]);
  expect(
    await page.evaluate(() =>
      JSON.stringify([globalThis.sessionStorage, globalThis.localStorage]),
    ),
  ).not.toContain("private-");
  await tab.interrupt();
  await tab.reload();
  await stack.write(["private-beta-gap"], "beta");
  await tab.restore(true);
  await openLogs(page, "beta");
  await verify(page, ["private-beta", "private-beta-new", "private-beta-gap"]);
  await button(page, "Back to resource").click();
  await expect(page.locator(".detailPage")).toContainText("beta");
  await openLogs(page, "beta");
  await stack.write(["private-beta-after"], "beta");
  await verify(page, [
    "private-beta",
    "private-beta-new",
    "private-beta-gap",
    "private-beta-after",
  ]);
});

test("stopped process retains its history across reconnect", async ({
  stack,
}) => {
  await stack.write(lines(1, 123));
  const tab = await stack.open();
  await openLogs(tab.page);
  await disconnect(tab);
  stack.stop();
  await resume(tab);
  await verify(tab.page, lines(24, 123), true);
  await earlier(tab.page).click();
  await verify(tab.page, lines(1, 123));
});

function holdLogs(tab, history) {
  return tab.holdNext(
    ({ type, data }) =>
      type === "result" &&
      data &&
      Object.hasOwn(data, "boundary") &&
      (data.boundary != null) === history,
  );
}

test("interrupted history request unlocks retry after reconnect", async ({
  stack,
}) => {
  await stack.write(lines(1, 120));
  const tab = await stack.open();
  const { page } = tab;
  await openLogs(page);
  const reply = holdLogs(tab, true);
  await earlier(page).click();
  await reply;
  await expect(button(page, "Loading...")).toBeDisabled();
  await disconnect(tab);
  await stack.write(lines(121, 122));
  await resume(tab);
  await verify(page, lines(23, 122), true);
  await expect(panel(page).getByRole("alert")).toHaveCount(0);
  await earlier(page).click();
  await verify(page, lines(1, 122));
});

test("disconnect again before the new watch responds keeps loaded pages", async ({
  stack,
}) => {
  await stack.write(lines(1, 120));
  const tab = await stack.open();
  const { page } = tab;
  await openLogs(page);
  await earlier(page).click();
  await verify(page, lines(1, 120));
  await disconnect(tab);
  const reply = holdLogs(tab, false);
  await tab.reconnect();
  await reply;
  await disconnect(tab);
  await verify(page, lines(1, 120));
  await stack.write(lines(121, 122));
  await resume(tab);
  await verify(page, lines(1, 122));
});

for (const loaded of [false, true]) {
  test(`delayed history reply while ${loaded ? "loaded history grows" : "the tail rolls"}`, async ({
    stack,
  }) => {
    await stack.write(lines(1, 220));
    const tab = await stack.open();
    const { page } = tab;
    await openLogs(page);
    if (loaded) await earlier(page).click();
    await verify(page, lines(loaded ? 21 : 121, 220), true);
    const reply = holdLogs(tab, true);
    await earlier(page).click();
    const release = await reply;
    await stack.write(lines(221, 223));
    await expect(messages(page)).toHaveText(lines(loaded ? 21 : 124, 223));
    release();
    const alert = panel(page).getByRole("alert");
    if (!loaded) {
      await expect(alert).toHaveText("Logs changed. Try again.");
      const output = panel(page).locator(".logView");
      const top = (await output.boundingBox()).y;
      await alert.getByRole("button", { name: "Dismiss error" }).click();
      await expect(alert).toHaveCount(0);
      expect((await output.boundingBox()).y).toBe(top);
      await earlier(page).click();
      await verify(page, lines(24, 223), true);
      await earlier(page).click();
    }
    await verify(page, lines(1, 223));
    await expect(alert).toHaveCount(0);
  });
}

test("late history from a previous resource cannot replace the current stream", async ({
  stack,
}) => {
  await stack.write(lines(1, 130));
  const tab = await stack.open();
  const { page } = tab;
  await openLogs(page);
  const reply = holdLogs(tab, true);
  await earlier(page).click();
  const release = await reply;
  await button(page, "Close").click();
  await openLogs(page, "beta");
  release();
  await stack.write(lines(1, 2, "beta"), "beta");
  await verify(page, lines(1, 2, "beta"));
  await expect(panel(page).getByRole("alert")).toHaveCount(0);
});

test("first subscription interrupted before any lines arrive retries automatically", async ({
  stack,
}) => {
  const tab = await stack.open();
  const { page } = tab;
  const reply = holdLogs(tab, false);
  await page.getByRole("button", { name: "Logs alpha", exact: true }).click();
  await reply;
  await tab.interrupt();
  await stack.write(lines(1, 3));
  await resume(tab);
  await verify(page, lines(1, 3));
  await stack.write(lines(4, 5));
  await verify(page, lines(1, 5));
});

test("reopen after all tabs close and recover output emitted without subscribers", async ({
  stack,
}) => {
  await stack.write(lines(1, 140));
  const first = await stack.open();
  await openLogs(first.page);
  await earlier(first.page).click();
  await verify(first.page, lines(1, 140));
  await first.page.close();
  await stack.write(lines(141, 245));
  const { page } = await stack.open();
  await openLogs(page);
  await verify(page, lines(146, 245), true);
  await earlier(page).click();
  await verify(page, lines(46, 245), true);
  await earlier(page).click();
  await verify(page, lines(1, 245));
  await stack.write(lines(246, 247));
  await verify(page, lines(1, 247));
});

test("split terminal warnings and live messages", async ({ stack }) => {
  await stack.write([" WARN ", "", "WARN", "  ", "Check packages"]);
  const { page } = await stack.open();
  await openLogs(page);
  await expect(
    panel(page).getByText("New lines arrive automatically via WebSocket"),
  ).toBeVisible();
  await verify(page, ["Check packages"]);
  await expect(view(page).locator('[data-level="WARN"]')).toHaveCount(1);
  await stack.write(["new output"]);
  await verify(page, ["Check packages", "new output"]);
});
