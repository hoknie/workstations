import { expect } from "playwright/test";

import { openTab, test } from "./stack.mjs";

const all = {
  scope: "All environments",
  status: "All",
  query: "",
  rows: ["exporter", "reader", "writer", "i:archive", "i:inbox"],
};
const initial = [
  {
    tag: "jobs",
    scope: "East",
    status: "Running",
    query: "writ",
    rows: ["writer"],
  },
  {
    tag: "queues",
    scope: "West",
    status: "All",
    query: "inb",
    rows: ["i:inbox"],
  },
];
const changed = [
  {
    tag: "storage",
    scope: "West",
    status: "All",
    query: "arch",
    rows: ["i:archive"],
  },
  {
    tag: "jobs",
    scope: "East",
    status: "Stopped",
    query: "exp",
    rows: ["exporter"],
  },
];
const empty = [
  { ...changed[0], status: "Problems", rows: [] },
  { ...changed[1], status: "Running", rows: [] },
];

function button(page, selector, label) {
  return page
    .locator(selector)
    .filter({ hasText: new RegExp("^" + label + "\\s*\\d*$") });
}
const category = "nav .sub button";
const environment = ".navbody .pickerTrigger";
const status = ".filters button";

async function select(page, filters) {
  const option = button(page, category, filters.tag);
  if (!(await option.isVisible()))
    await page
      .locator("nav details")
      .filter({ has: page.getByText(filters.tag, { exact: true }) })
      .locator("summary")
      .click();
  await option.click();
  await page.locator(environment).click();
  await page
    .locator(".navbody [role=option]")
    .getByText(filters.scope, { exact: true })
    .click();
  await button(page, status, filters.status).click();
  await page.getByRole("searchbox").fill(filters.query);
}

async function verify(page, filters) {
  await expect(page.getByRole("searchbox")).toHaveValue(filters.query);
  if (filters.tag)
    await expect(button(page, category, filters.tag)).toHaveAttribute(
      "aria-pressed",
      "true",
    );
  else
    await expect(page.locator(category + "[aria-pressed=true]")).toHaveCount(0);
  await expect(page.locator(environment)).toContainText(filters.scope);
  await expect(button(page, status, filters.status)).toHaveAttribute(
    "aria-pressed",
    "true",
  );
  await expect
    .poll(() =>
      page
        .locator("[data-resource]")
        .evaluateAll((rows) => rows.map((row) => row.dataset.resource)),
    )
    .toEqual(filters.rows);
  await expect(page.locator("main .empty")).toHaveCount(
    filters.rows.length ? 0 : 1,
  );
}

async function savedFilters(page) {
  return page.evaluate(() =>
    Object.entries(globalThis.sessionStorage)
      .filter(([key]) => key.startsWith("ws.filters."))
      .map(([, value]) => JSON.parse(value)),
  );
}

async function apply(page, action, i) {
  if (action === "keep") return initial[i];
  if (action !== "reset") await select(page, changed[i]);
  if (action === "edit") return changed[i];
  await page
    .getByRole("button", { name: "Reset filters", exact: true })
    .click();
  if (action === "reset") return all;
  await select(page, empty[i]);
  return empty[i];
}

const actions = ["keep", "edit", "reset"];
const pairs = actions.flatMap((a) => actions.map((b) => [a, b]));
pairs.push(["edit-reset-edit", "edit-reset-edit"]);

for (const pair of pairs) {
  for (const [mask, label] of [
    "neither",
    "first",
    "second",
    "both",
  ].entries()) {
    test(`${pair.join(" / ")} - reload ${label}`, async ({
      context,
      dashboard,
    }) => {
      const tabs = await Promise.all(
        pair.map(() => openTab(context, dashboard)),
      );
      const each = (fn) => Promise.all(tabs.map(fn));
      await each(async ({ page }, i) => {
        await select(page, initial[i]);
        await verify(page, initial[i]);
      });
      await each((tab) => tab.interrupt());
      const expected = await each(({ page }, i) => apply(page, pair[i], i));
      const saved = await each(async ({ page }, i) => {
        await verify(page, expected[i]);
        const values = await savedFilters(page);
        if (expected[i] === all) expect(values).toEqual([]);
        else
          expect(values).toMatchObject([
            {
              query: expected[i].query,
              filter: expected[i].status,
              picks: expect.arrayContaining([
                expect.stringMatching(new RegExp(":" + expected[i].tag + "$")),
              ]),
            },
          ]);
        return values;
      });
      await each((tab, i) => (mask & (1 << i) ? tab.reload() : undefined));
      // Both connections stay blocked until every requested reload completes.
      await each(async ({ page }, i) => {
        expect(await savedFilters(page)).toEqual(saved[i]);
      });
      await each((tab, i) => tab.restore(Boolean(mask & (1 << i))));
      await each(async ({ page }, i) => {
        await verify(page, expected[i]);
        expect(await savedFilters(page)).toEqual(saved[i]);
      });
    });
  }
}

test("a shared URL opens in a clean tab and browser navigation restores its filters", async ({
  context,
  dashboard,
}) => {
  const { page } = await openTab(context, dashboard);
  await select(page, initial[0]);
  await expect(page).toHaveURL(/q=writ/);
  const url = new URL(page.url());
  url.hash = new URL(dashboard).hash;
  const next = await context.newPage();
  await next.goto(url.href);
  await verify(next, initial[0]);
  await next.getByRole("button", { name: "Map", exact: true }).click();
  await next.getByRole("button", { name: "Reset filters" }).click();
  await next.goBack();
  await verify(next, initial[0]);
  await next.getByRole("button", { name: "Reset filters" }).click();
  await expect(next).toHaveURL(new URL("/", url).href);
});

test("status filters stay in place with and without matches", async ({
  context,
  dashboard,
}) => {
  const { page } = await openTab(context, dashboard);
  await page.setViewportSize({ width: 652, height: 854 });
  const running = button(page, status, "Running");
  await expect(running).toBeVisible();
  await running.evaluate((el) => el.ownerDocument.fonts.ready);
  const positions = () =>
    page.locator(status).evaluateAll((items) =>
      items.map((el) => {
        const { x, y, width, height } = el.getBoundingClientRect();
        return [x, y, width, height];
      }),
    );
  const before = await positions();
  const search = page.getByRole("searchbox", { name: "Find resource" });
  await search.fill("no-such-resource");
  expect(await positions()).toEqual(before);
  await search.clear();
  const toggle = page.locator("nav .mobile");
  await toggle.click();
  await expect(page.locator(".navbody")).toBeVisible();
  expect(await positions()).toEqual(before);
  await page.keyboard.press("Escape");
  await expect(toggle).toBeFocused();
  await expect(page.locator(".navbody")).toBeHidden();
  const reset = page.getByRole("button", {
    name: "Reset filters",
    exact: true,
  });
  await expect(reset).toBeVisible();
  await expect(reset).toBeDisabled();
  const position = await reset.boundingBox();
  for (const label of ["Running", "Stopped", "Problems", "All"]) {
    const item = button(page, status, label);
    await item.click();
    await expect(item).toHaveAttribute("aria-pressed", "true");
    expect(await positions()).toEqual(before);
    await expect(reset).toBeEnabled({ enabled: label !== "All" });
    expect(await reset.boundingBox()).toEqual(position);
  }
});

test("wide header keeps navigation and actions in one row", async ({
  context,
  dashboard,
}) => {
  const { page } = await openTab(context, dashboard);
  const tools = page.locator(".headerTools");
  await expect(tools).toBeVisible();
  await tools.evaluate((el) => el.ownerDocument.fonts.ready);
  for (const width of [1201, 1280, 1321, 1440]) {
    await page.setViewportSize({ width, height: 854 });
    const a = await tools.boundingBox();
    const b = await page.locator(".pageMenu").boundingBox();
    expect(Math.abs(a.y + a.height / 2 - b.y - b.height / 2)).toBeLessThan(1);
    expect(a.x + a.width).toBeLessThanOrEqual(width);
  }
});
