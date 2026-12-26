import { expect } from "playwright/test";

import { languages, translate } from "#i18n";

import {
  details,
  logs,
  progress,
  run,
  test as actionTest,
  verify,
} from "./action-stack.mjs";
import { test as logTest } from "./log-stack.mjs";
import { chooseBindingScope, openTab, test } from "./stack.mjs";

const language = (page) => page.locator("header .languageField select");
const theme = (page) => page.locator("header .themeField select");
const button = (page, name) => page.getByRole("button", { name, exact: true });
const modes = {
  system: "common.system",
  light: "common.light",
  dark: "common.dark",
};
const lang = (page, code) => language(page).selectOption(code);
const mode = (page, value) => theme(page).selectOption(value);

async function root(page, code, value) {
  const html = page.locator("html");
  await expect(html).toHaveAttribute("lang", code);
  await expect(html).toHaveAttribute("data-theme", value);
  await expect(html).toHaveCSS(
    "color-scheme",
    value === "system" ? "light dark" : value,
  );
}

async function check(page, code, value) {
  await root(page, code, value);
  await expect(language(page)).toHaveValue(code);
  await expect(theme(page)).toHaveValue(value);
  await expect(language(page)).toHaveAccessibleName(
    translate(code, "common.language"),
  );
  await expect(theme(page)).toHaveAccessibleName(
    translate(code, "common.theme"),
  );
  await expect(theme(page)).toHaveAttribute(
    "title",
    translate(code, "common.themeMode", {
      mode: translate(code, modes[value]),
    }),
  );
  await expect(page.locator(".languageField .selectValue")).toHaveText(
    languages[code],
  );
  await expect(page.locator(".intro h1")).toHaveText(
    translate(code, "common.allResources"),
  );
}

async function open(context, address) {
  let connections = 0;
  const tab = await openTab(context, address, "test", (event) => {
    if (event.type === "ready") connections++;
  });
  return { ...tab, connections: () => connections };
}

for (const code of Object.keys(languages)) {
  for (const value of Object.keys(modes)) {
    test(`persist ${code} / ${value} across reload and reopened tabs`, async ({
      context,
      dashboard,
    }) => {
      const tab = await open(context, dashboard);
      const { page } = tab;
      await check(page, "en", "system");
      await lang(page, code === "ru" ? "es" : "ru");
      await mode(page, value === "dark" ? "light" : "dark");
      await lang(page, code);
      await mode(page, value);
      await check(page, code, value);
      await expect(theme(page).locator("option")).toHaveText(
        Object.values(modes).map((key) => translate(code, key)),
      );
      await expect(language(page).locator("option")).toHaveText(
        Object.values(languages),
      );
      expect(
        await page.evaluate(() =>
          ["ws.language", "ws.theme"].map((key) =>
            globalThis.localStorage.getItem(key),
          ),
        ),
      ).toEqual([code, value]);
      expect(tab.connections()).toBe(1);
      await page.reload();
      await check(page, code, value);
      expect(tab.connections()).toBe(2);
      await page.close();
      await check((await open(context, dashboard)).page, code, value);
    });
  }
}

const edits = [
  ["language", [[0, "es"]], "es", "system"],
  ["theme", [[1, "dark"]], "en", "dark"],
  [
    "same tab",
    [
      [0, "ru"],
      [0, "light"],
    ],
    "ru",
    "light",
  ],
  [
    "split",
    [
      [0, "zh"],
      [1, "dark"],
    ],
    "zh",
    "dark",
  ],
  [
    "replace",
    [
      [1, "es"],
      [0, "dark"],
      [0, "ru"],
      [1, "light"],
    ],
    "ru",
    "light",
  ],
  [
    "reset",
    [
      [0, "zh"],
      [1, "light"],
      [1, "en"],
      [0, "system"],
    ],
    "en",
    "system",
  ],
];
const sides = ["neither", "first", "second", "both"];
for (const [label, changes, code, value] of edits) {
  for (const [offline, disconnected] of sides.entries()) {
    for (const [reload, reloaded] of sides.entries()) {
      test(`sync ${label} - disconnect ${disconnected} - reload ${reloaded}`, async ({
        context,
        dashboard,
      }) => {
        const tabs = await Promise.all([
          open(context, dashboard),
          open(context, dashboard),
        ]);
        const each = (fn) => Promise.all(tabs.map(fn));
        await each((tab, i) =>
          offline & (1 << i) ? tab.interrupt() : undefined,
        );
        let current = "en",
          scheme = "system";
        for (const [index, choice] of changes) {
          const { page } = tabs[index];
          if (Object.hasOwn(modes, choice)) {
            scheme = choice;
            await mode(page, scheme);
          } else {
            current = choice;
            await lang(page, current);
          }
          await each((tab) => root(tab.page, current, scheme));
        }
        await each(async (tab, i) => {
          const { page } = tab;
          await check(page, code, value);
          if (offline & (1 << i))
            await expect(page.locator("main [role=alert]")).toHaveText(
              translate(code, "common.connectionLostReconnecting"),
            );
          if (reload & (1 << i)) {
            if (offline & (1 << i)) {
              await tab.reload();
              await root(page, code, value);
            } else {
              await page.reload();
              await check(page, code, value);
            }
          }
        });
        await each(async (tab, i) => {
          if (offline & (1 << i)) await tab.restore(Boolean(reload & (1 << i)));
          await check(tab.page, code, value);
          await expect(tab.page.locator("main [role=alert]")).toHaveCount(0);
          expect(tab.connections()).toBe((reload | offline) & (1 << i) ? 2 : 1);
        });
      });
    }
  }
}

const background = (page) =>
  page
    .locator("html")
    .evaluate((el) => globalThis.getComputedStyle(el).backgroundColor);

test("system follows each tab's OS palette while explicit choices override both", async ({
  context,
  dashboard,
}) => {
  const tabs = await Promise.all([
    open(context, dashboard),
    open(context, dashboard),
  ]);
  const [a, b] = tabs.map((tab) => tab.page);
  await a.emulateMedia({ colorScheme: "light" });
  await b.emulateMedia({ colorScheme: "dark" });
  const light = await background(a),
    dark = await background(b);
  expect(light).not.toBe(dark);
  for (const [page, value, color] of [
    [a, "dark", dark],
    [b, "light", light],
  ]) {
    await mode(page, value);
    for (const tab of tabs) {
      await check(tab.page, "en", value);
      await expect(tab.page.locator("html")).toHaveCSS(
        "background-color",
        color,
      );
    }
  }
  await mode(a, "system");
  await expect(b.locator("html")).toHaveCSS("background-color", dark);
  await b.emulateMedia({ colorScheme: "light" });
  await expect(b.locator("html")).toHaveCSS("background-color", light);
  expect(tabs.map((tab) => tab.connections())).toEqual([1, 1]);
});

for (const operation of ["clear", "remove", "invalid", "unrelated", "rapid"]) {
  test("storage events - " + operation, async ({ context, dashboard }) => {
    const a = await open(context, dashboard);
    const b = await open(context, dashboard);
    await lang(a.page, "ru");
    await mode(a.page, "dark");
    await check(b.page, "ru", "dark");
    await a.page.evaluate((operation) => {
      const storage = globalThis.localStorage;
      if (operation === "clear") storage.clear();
      if (operation === "remove") {
        storage.removeItem("ws.language");
        storage.removeItem("ws.theme");
      }
      if (operation === "invalid") {
        storage.setItem("ws.language", "constructor");
        storage.setItem("ws.theme", "night");
      }
      if (operation === "unrelated") storage.setItem("other", "es");
      if (operation === "rapid") {
        for (const code of ["en", "ru", "es", "zh"])
          storage.setItem("ws.language", code);
        for (const value of ["light", "dark", "system", "light"])
          storage.setItem("ws.theme", value);
      }
    }, operation);
    const [code, value] =
      operation === "unrelated"
        ? ["ru", "dark"]
        : operation === "rapid"
          ? ["zh", "light"]
          : ["en", "system"];
    await check(b.page, code, value);
    await a.page.reload();
    await check(a.page, code, value);
    expect(b.connections()).toBe(1);
  });
}

test("blocked local storage falls back to tab language and an in-memory theme", async ({
  context,
  dashboard,
}) => {
  await context.addInitScript(() => {
    Object.defineProperty(globalThis, "localStorage", {
      get() {
        throw new Error("Storage unavailable");
      },
    });
  });
  const { page } = await open(context, dashboard);
  await check(page, "en", "system");
  await lang(page, "es");
  await mode(page, "dark");
  await check(page, "es", "dark");
  await page.reload();
  await check(page, "es", "system");
  await check((await open(context, dashboard)).page, "en", "system");
});

test("a different browser context keeps its own settings", async ({
  browser,
  context,
  dashboard,
}) => {
  const separate = await browser.newContext();
  try {
    const a = await open(context, dashboard);
    const b = await open(separate, dashboard);
    await lang(a.page, "ru");
    await mode(a.page, "light");
    await check(b.page, "en", "system");
    await lang(b.page, "es");
    await mode(b.page, "dark");
    await Promise.all([a.page.reload(), b.page.reload()]);
    await check(a.page, "ru", "light");
    await check(b.page, "es", "dark");
  } finally {
    await separate.close();
  }
});

test("preferences update on the loading screen before a disconnected reload recovers", async ({
  context,
  dashboard,
}) => {
  const observer = await open(context, dashboard);
  const { page } = await open(context, dashboard);
  await observer.interrupt();
  await observer.reload();
  await lang(page, "zh");
  await mode(page, "dark");
  await root(observer.page, "zh", "dark");
  await expect(observer.page.locator("main.loading")).toContainText(
    translate("zh", "common.connectionLostReconnecting"),
  );
  await observer.restore(true);
  await check(observer.page, "zh", "dark");
});

test("two tabs keep different searches and selections across shared preferences", async ({
  context,
  dashboard,
}) => {
  const tabs = await Promise.all([
    open(context, dashboard),
    open(context, dashboard),
  ]);
  const ids = ["writer", "reader"];
  for (const [i, { page }] of tabs.entries()) {
    await page.getByRole("searchbox", { name: "Find resource" }).fill(ids[i]);
    const checkbox = page.getByRole("checkbox", {
      name: "Select " + ids[i],
      exact: true,
    });
    if (i === 0) await checkbox.check();
    else await expect(checkbox).toBeDisabled();
  }
  await lang(tabs[0].page, "ru");
  await mode(tabs[1].page, "dark");
  for (const [i, tab] of tabs.entries()) {
    const { page } = tab;
    await root(page, "ru", "dark");
    await expect(
      page.getByRole("searchbox", {
        name: translate("ru", "resources.findResource"),
      }),
    ).toHaveValue(ids[i]);
    await expect(page.locator("[data-resource]")).toHaveAttribute(
      "data-resource",
      ids[i],
    );
    const checkbox = page.locator(".row:not(.head) input[type=checkbox]");
    if (i === 0) await expect(checkbox).toBeChecked();
    else {
      await expect(checkbox).toBeDisabled();
      await page.getByRole("searchbox").clear();
      await expect(
        page.getByRole("checkbox", {
          name: translate("ru", "resources.select") + " writer",
          exact: true,
        }),
      ).not.toBeChecked();
    }
    expect(tab.connections()).toBe(1);
  }
});

for (const [view, key, suffix = ""] of [
  ["Map", "map.dependencyMap"],
  ["Environments", "profiles.environmentsAndProfiles"],
  ["Admin", "portal.accessToken"],
  ["Details - writer", "common.dependencies", " (0)"],
]) {
  test(
    "retranslate existing view - " + view,
    async ({ context, dashboard }) => {
      const observer = await open(context, dashboard);
      const { page } = observer;
      await button(page, view).click();
      await expect(
        page.getByRole("heading", {
          name: translate("en", key) + suffix,
          exact: true,
        }),
      ).toBeVisible();
      const url = page.url();
      const editor = await open(context, dashboard);
      for (const [code, value] of [
        ["es", "dark"],
        ["zh", "light"],
        ["ru", "system"],
        ["en", "dark"],
      ]) {
        await lang(editor.page, code);
        await mode(editor.page, value);
        await root(page, code, value);
        await expect(
          page.getByRole("heading", {
            name: translate(code, key) + suffix,
            exact: true,
          }),
        ).toBeVisible();
        await expect(page).toHaveURL(url);
        if (view === "Details - writer")
          await expect(page.locator(".identityTop h1")).toHaveText("writer");
        if (view === "Map")
          await expect(page.locator(".react-flow__node")).toHaveCount(5);
      }
      expect(observer.connections()).toBe(1);
    },
  );
}

test("@golden compact header supports all four languages and three modes", async ({
  context,
  dashboard,
}) => {
  const tab = await open(context, dashboard);
  const { page } = tab;
  await page.setViewportSize({ width: 390, height: 844 });
  for (const [code, value] of [
    ["ru", "dark"],
    ["zh", "light"],
    ["es", "system"],
    ["en", "dark"],
  ]) {
    await lang(page, code);
    await mode(page, value);
    await check(page, code, value);
    await expect(language(page)).toBeInViewport();
    await expect(theme(page)).toBeInViewport();
    await expect(page.locator(".sectionPicker select")).toHaveAccessibleName(
      translate(code, "common.sections"),
    );
  }
  expect(tab.connections()).toBe(1);
});

test("environment dialog keeps the draft and configured names", async ({
  context,
  dashboard,
}) => {
  const tab = await open(context, dashboard);
  const { page } = tab;
  const editor = await open(context, dashboard);
  await page
    .locator(".row")
    .filter({ has: button(page, "Details - writer") })
    .locator(".target")
    .click();
  const dialog = page.getByRole("dialog");
  const field = dialog.locator(".environmentChoices .pickerTrigger");
  await chooseBindingScope(page, "west");
  await page.emulateMedia({ colorScheme: "light" });
  const backgroundBefore = await dialog.evaluate(
    (el) => globalThis.getComputedStyle(el).backgroundColor,
  );
  await lang(editor.page, "es");
  await mode(editor.page, "dark");
  await root(page, "es", "dark");
  await expect(field).toHaveAccessibleName(
    translate("es", "common.environment") + " - West",
  );
  await expect(field).toHaveJSProperty("value", "west");
  await expect(dialog).toContainText("West");
  await expect(dialog).toContainText(translate("es", "common.manualBinding"));
  await expect(dialog).not.toHaveCSS("background-color", backgroundBefore);
  await button(page, translate("es", "common.close")).click();
  await expect(dialog).toHaveCount(0);
  expect(tab.connections()).toBe(1);
});

for (const disconnect of [false, true]) {
  logTest(
    "live log subscription and search survive preference changes - disconnect " +
      disconnect,
    async ({ stack }) => {
      const reader = await stack.open();
      const { page } = reader;
      const editor = await stack.open();
      await stack.write(["first-stream"]);
      await button(page, "Logs alpha").click();
      const dialog = page.getByRole("dialog");
      await expect(dialog.locator(".logMessage")).toHaveText(["first-stream"]);
      await dialog.getByRole("searchbox").fill("stream");
      if (disconnect) await reader.interrupt();
      await lang(editor.page, "ru");
      await mode(editor.page, "dark");
      await root(page, "ru", "dark");
      await expect(dialog.locator(".phase")).toHaveText(
        translate("ru", disconnect ? "common.disconnected" : "logs.live"),
      );
      await stack.write(["unmatched", "second-stream"]);
      if (disconnect) await reader.restore(false);
      await expect(dialog.locator(".phase")).toHaveText(
        translate("ru", "logs.live"),
      );
      await expect(dialog.getByRole("searchbox")).toHaveValue("stream");
      await stack.write(["third-stream"]);
      await expect(dialog.locator(".logMessage")).toHaveText([
        "first-stream",
        "second-stream",
        "third-stream",
      ]);
      await expect(
        button(page, translate("ru", "logs.refreshLogs")),
      ).toBeEnabled();
    },
  );
}

for (const disconnect of [false, true]) {
  actionTest(
    "action progress and output stay in place - disconnect " + disconnect,
    async ({ stack }) => {
      const editor = await stack.open();
      const reader = await stack.open();
      const { page } = reader;
      await details(page);
      await run(page);
      await progress(page, ["begin"]);
      if (disconnect) await reader.interrupt();
      await lang(editor.page, "zh");
      await mode(editor.page, "light");
      await root(page, "zh", "light");
      stack.advance();
      if (disconnect) await reader.reconnect();
      await progress(page, ["begin", "middle"]);
      stack.release();
      await logs(page, ["begin", "middle", "end"]);
      await expect(page.getByRole("dialog").locator(".phase")).toHaveText(
        translate("zh", "state.done"),
      );
      await verify(stack, ["begin", "middle", "end"]);
    },
  );
}

actionTest(
  "saved failures retranslate without losing the expanded history entry",
  async ({ stack }) => {
    const editor = await stack.open();
    const { page } = await stack.open();
    stack.fail();
    await details(page);
    await run(page);
    await progress(page, ["begin"]);
    stack.advance();
    stack.release();
    const dialog = page.getByRole("dialog");
    await expect(dialog.locator(".phase")).toHaveText("Error");
    await button(page, "Close").click();
    await button(page, "Back to resources").click();
    await expect(page.locator(".activityButton")).toHaveAttribute(
      "title",
      /Inspect files/,
    );
    await page.reload();
    await page.locator(".activityButton").click();
    const entry = dialog.locator(".activityRow");
    await entry.click();
    for (const code of ["zh", "es", "ru", "en"]) {
      await lang(editor.page, code);
      await expect(entry.locator(".activityResult")).toHaveText(
        translate(code, "state.error"),
      );
      await expect(entry).toHaveAttribute("aria-expanded", "true");
      await expect(entry).toContainText("Inspect files - worker");
      await expect(dialog).toContainText("action-failed");
      await expect(dialog.locator(".logHeader")).toContainText(
        translate(code, "logs.output"),
      );
    }
    await verify(stack, ["begin", "middle", "failed"]);
  },
);

test("two tabs converge after simultaneous edits and repeated reconnects", async ({
  context,
  dashboard,
}) => {
  const tabs = await Promise.all([
    open(context, dashboard),
    open(context, dashboard),
  ]);
  const [first, second] = tabs.map((tab) => tab.page);
  for (const choices of [
    [
      ["es", "dark"],
      ["zh", "light"],
    ],
    [
      ["ru", "system"],
      ["en", "system"],
    ],
  ]) {
    await Promise.all(tabs.map((tab) => tab.interrupt()));
    await Promise.all(
      choices.map(async ([code, value], index) => {
        await lang(tabs[index].page, code);
        await mode(tabs[index].page, value);
      }),
    );
    const [code, value] = await first.evaluate(() =>
      ["ws.language", "ws.theme"].map((key) =>
        globalThis.localStorage.getItem(key),
      ),
    );
    expect(choices.map((pair) => pair[0])).toContain(code);
    expect(choices.map((pair) => pair[1])).toContain(value);
    await check(first, code, value);
    await check(second, code, value);
    await Promise.all(tabs.map((tab) => tab.restore(false)));
    await check(first, code, value);
    await check(second, code, value);
  }
  expect(tabs.map((tab) => tab.connections())).toEqual([3, 3]);
});

test("switching modes on a dark system keeps a light override across reloads", async ({
  context,
  dashboard,
}) => {
  const { page } = await open(context, dashboard);
  await page.emulateMedia({ colorScheme: "dark" });
  await check(page, "en", "system");
  const dark = await background(page);
  await mode(page, "light");
  const light = await background(page);
  expect(light).not.toBe(dark);
  await page.reload();
  await check(page, "en", "light");
  await expect(page.locator("html")).toHaveCSS("background-color", light);
  await mode(page, "system");
  await expect(page.locator("html")).toHaveCSS("background-color", dark);
});
