import { expect, test as base } from "playwright/test";

import {
  change,
  close,
  defaults,
  manual,
  methods,
  names,
  save,
  selectProfile,
  target,
  test,
} from "./binding-stack.mjs";
import { openTab, withStack } from "./stack.mjs";

const options = (page) => page.locator(".profileOptions button");
const option = (page, id) => options(page).filter({ hasText: id });
const pick = (page, id) => option(page, id).click();
const details = (page, id) =>
  page.getByRole("button", { name: "Details - " + id, exact: true });
const back = (page) =>
  page.getByRole("button", { name: "Back to environments" });
const card = (page, scope) =>
  page.locator(".scopeCard").filter({
    has: page.getByRole("heading", { name: names[scope], exact: true }),
  });

async function open(page) {
  const sections = page.getByRole("combobox", { name: "Sections" });
  if (await sections.isVisible()) await sections.selectOption("environments");
  else
    await page
      .getByRole("button", { name: "Environments", exact: true })
      .click();
  await expect(page).toHaveURL(/\?view=environments$/);
}

async function overview(
  page,
  selected = "blue",
  active = "blue",
  bindings = {},
) {
  await expect(options(page)).toHaveCount(2);
  await expect(
    page.locator(".profileOptions [aria-pressed=true] code"),
  ).toHaveText(selected);
  await expect(
    page.locator(".profileOptions button:has(.activeProfile) code"),
  ).toHaveText(active);
  await expect(
    option(page, "blue").getByText("Default", { exact: true }),
  ).toBeVisible();
  await expect(page.locator(".scopeHeading h2")).toHaveText(selected);
  const { scope, control } = defaults[selected];
  await expect(page.locator(".scopeHeading small")).toContainText(names[scope]);
  await expect(
    page.getByText("Resource details open in the active profile."),
  ).toHaveCount(selected === active ? 0 : 1);
  const expected = {};
  for (const name of Object.values(names)) expected[name] = {};
  for (const id of ["worker", "sibling", "i:cache"]) {
    const binding = bindings[id];
    const groups = expected[names[binding?.scope ?? scope]];
    const group = id === "i:cache" ? "Infrastructure" : "Services";
    const rows = (groups[group] ??= {});
    rows[id] = {
      method:
        methods[binding?.control ?? (id === "worker" ? control : "command")],
      pin: Boolean(binding),
    };
  }
  // Compare a single render including counts, empty scopes and manual markers.
  await expect
    .poll(() =>
      page.locator(".scopeCard").evaluateAll((cards) =>
        Object.fromEntries(
          cards.map((section) => {
            const groups = {};
            for (const group of section.querySelectorAll(".placementGroup")) {
              const heading = group.querySelector("h3");
              const rows = group.querySelectorAll("li");
              if (
                heading.querySelector("small").textContent !==
                String(rows.length)
              )
                return ["invalid count", null];
              groups[heading.firstChild.textContent.trim()] =
                Object.fromEntries(
                  [...rows].map((row) => [
                    row.title,
                    {
                      method: row.querySelector("small").textContent,
                      pin: Boolean(
                        row.querySelector('[aria-label="Manual binding"]'),
                      ),
                    },
                  ]),
                );
            }
            if (
              !Object.keys(groups).length &&
              !section.textContent.includes("No resources in this profile")
            )
              return ["missing empty state", null];
            return [section.querySelector("h2").textContent, groups];
          }),
        ),
      ),
    )
    .toEqual(expected);
  await expect(page.locator(".placementGroup li button")).toHaveCount(3);
}

for (const selected of ["blue", "green"]) {
  for (const id of ["worker", "sibling", "i:cache"]) {
    for (const mode of ["back link", "history", "reload", "mobile offline"]) {
      test(`${selected} - ${id} - ${mode}`, async ({ stack }) => {
        const tab = await stack.open();
        const { page } = tab;
        if (mode === "mobile offline")
          await page.setViewportSize({ width: 390, height: 844 });
        await open(page);
        await pick(page, selected);
        await overview(page, selected);
        if (mode === "mobile offline") await tab.interrupt();
        await details(page, id).press("Enter");
        const detail = async () => {
          await expect(page).toHaveURL(
            (url) =>
              url.searchParams.get("view") === "environments" &&
              url.searchParams.get("resource") === id,
          );
          await expect(page.locator(".identityTop small")).toContainText(
            " - " + id,
          );
          await expect(
            page.locator(".detailPage select[aria-label=Profile]"),
          ).toHaveValue("blue");
          await expect(page.locator(".facts .environmentButton")).toContainText(
            "East",
          );
        };
        await detail();
        if (mode === "history") {
          await page.goBack();
          await overview(page, selected);
          await page.goForward();
          await detail();
        } else if (mode === "reload") {
          await page.reload();
          await detail();
        }
        await back(page).click();
        if (mode === "mobile offline") await tab.reconnect();
        await overview(page, selected);
      });
    }
  }
}

for (const selected of ["blue", "green"]) {
  const other = selected === "green" ? "blue" : "green";
  const alternate = defaults[other];
  for (const mode of ["live", "reload", "reconnect", "offline reload"]) {
    for (const [label, first] of [
      ["scope", { scope: "north" }],
      ["control", { control: alternate.control }],
      ["both", { scope: "north", control: alternate.control }],
      ["infrastructure", { scope: alternate.scope }],
    ]) {
      test(`${selected} bindings - ${label} - ${mode}`, async ({ stack }) => {
        const { page: editor } = await stack.open();
        const tab = await stack.open();
        const { page } = tab;
        if (selected === "green") await selectProfile(editor, selected);
        await open(page);
        await pick(page, selected);
        await overview(page, selected, "blue");
        // Reconnecting reads the profile saved by the last bind. Live tabs keep their own selection.
        const active = mode === "live" ? "blue" : selected;
        const infra = label === "infrastructure";
        const id = infra ? "i:cache" : "worker";
        for (const binding of [
          first,
          infra
            ? { scope: "north" }
            : { scope: alternate.scope, control: defaults[selected].control },
          null,
        ]) {
          const offline = mode === "reconnect" || mode === "offline reload";
          if (offline) await tab.interrupt();
          await target(editor, id).click();
          await save(editor, binding);
          await close(editor);
          if (mode === "offline reload") await tab.reload();
          if (mode === "reload") await page.reload();
          if (offline) await tab.reconnect();
          await overview(page, selected, active, { [id]: binding });
          await pick(page, other);
          await overview(page, other, active);
          await pick(page, selected);
          await overview(page, selected, active, { [id]: binding });
        }
      });
    }
  }
}

const selections = [
  ["active", "blue", "blue"],
  ["preview", "green", "green"],
  ["choose", "blue", "green"],
  ["reset", "green", "blue"],
];
for (const first of selections) {
  for (const second of selections) {
    for (const [mask, label] of [
      "neither",
      "first",
      "second",
      "both",
    ].entries()) {
      test(`offline previews - ${first[0]} / ${second[0]} - reload ${label}`, async ({
        stack,
      }) => {
        const tabs = await Promise.all([stack.open(), stack.open()]);
        const each = (fn) => Promise.all(tabs.map(fn));
        const loads = [0, 0];
        await each(async (tab, i) => {
          const { page } = tab;
          page.on("load", () => loads[i]++);
          const [, from, to] = [first, second][i];
          await open(page);
          await pick(page, from);
          await overview(page, from);
          await tab.interrupt();
          await overview(page, from);
          if (from !== to) await pick(page, to);
          await expect(option(page, to)).toHaveAttribute(
            "aria-pressed",
            "true",
          );
        });
        await each((tab, i) => (mask & (1 << i) ? tab.reload() : undefined));
        await each(async (tab, i) => {
          await tab.reconnect();
          await overview(tab.page, [first, second][i][2]);
          await expect(
            tab.page.locator(".scopeList [role=status]"),
          ).toHaveCount(0);
        });
        expect(loads).toEqual([mask & 1, mask >> 1]);
      });
    }
  }
}

const placement = (event) =>
  event.type === "result" && Array.isArray(event.data?.resources);

for (const mode of ["change choice", "new binding", "disconnect"]) {
  test("pending placement - " + mode, async ({ stack }) => {
    const { page: editor } = await stack.open();
    const tab = await stack.open();
    const { page } = tab;
    await selectProfile(editor, "green");
    await open(page);
    await overview(page);
    const pending = tab.holdNext(placement);
    await pick(page, "green");
    const release = await pending;
    await expect(page.locator(".scopeList [role=status]")).toHaveText(
      "Loading...",
    );
    if (mode === "disconnect") await tab.interrupt();
    if (mode === "change choice") await pick(page, "blue");
    await change(editor, manual);
    if (mode === "disconnect") await tab.reconnect();
    const selected = mode === "change choice" ? "blue" : "green";
    const active = mode === "disconnect" ? "green" : "blue";
    const bindings = selected === "green" ? { worker: manual } : {};
    await overview(page, selected, active, bindings);
    if (mode !== "disconnect") {
      release();
      await page.evaluate(
        () =>
          new Promise((resolve) =>
            globalThis.requestAnimationFrame(() =>
              globalThis.requestAnimationFrame(() => resolve()),
            ),
          ),
      );
      await overview(page, selected, active, bindings);
    }
    await pick(page, "green");
    await overview(page, "green", active, { worker: manual });
  });
}

test("@golden detail edits reach another overview and survive closing the editor", async ({
  stack,
}) => {
  const { page } = await stack.open();
  const { page: other } = await stack.open();
  await Promise.all([open(page), open(other)]);
  await details(page, "worker").click();
  await page.locator(".facts .environmentButton").click();
  await save(page, manual);
  await close(page);
  await overview(other, "blue", "blue", { worker: manual });
  await back(page).click();
  await overview(page, "blue", "blue", { worker: manual });
  await page.close();
  await other.reload();
  await overview(other, "blue", "blue", { worker: manual });
});

test("deep link returns to active placements without an overview history entry", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.goto(
    new URL("/?view=environments&resource=i%3Acache", page.url()).href,
  );
  await back(page).click();
  await overview(page);
});

base(
  "base settings, named preview, read-only scope and related details",
  async ({ context }) => {
    await withStack(
      `
version: 1
name: Placement tests
scopes:
  default: east
  registry:
    east: {type: local, name: East, read_only: false}
    west: {type: local, name: West, read_only: true}
profiles:
  green: {name: Alternate, scope: west}
services:
  client:
    dependencies: [server]
    control: {command: 'true'}
  server:
    control: {local: {read_only: false, run: 'exec sleep 120'}}
`,
      null,
      async ({ address }) => {
        const { page } = await openTab(context, address, "");
        await open(page);
        await expect(
          option(page, "Base settings").locator(".activeProfile"),
        ).toBeVisible();
        await expect(card(page, "west")).toContainText("Read only");
        await pick(page, "Alternate");
        await expect(card(page, "west").locator("li")).toHaveCount(2);
        await details(page, "client").click();
        await page.locator(".relatedResource[title=server]").click();
        await expect(page.locator(".identityTop small")).toContainText(
          " - server",
        );
        await back(page).click();
        await expect(option(page, "Alternate")).toHaveAttribute(
          "aria-pressed",
          "true",
        );
        await expect(card(page, "west").locator("li")).toHaveCount(2);
        await pick(page, "Base settings");
        await expect(card(page, "east").locator("li")).toHaveCount(2);
      },
    );
  },
);

for (const reload of [false, true]) {
  test(
    "inactive preview resyncs after several missed bindings - reload " + reload,
    async ({ stack }) => {
      const { page: editor } = await stack.open();
      const tab = await stack.open();
      const { page } = tab;
      await open(page);
      await pick(page, "green");
      await overview(page, "green");
      await tab.interrupt();
      await selectProfile(editor, "green");
      await change(editor, { scope: "east" });
      await change(editor, { scope: "north", control: "local" });
      await selectProfile(editor, "blue");
      await change(editor, manual);
      await overview(page, "green");
      if (reload) await tab.reload();
      await tab.reconnect();
      await overview(page, "green", "blue", {
        worker: { scope: "north", control: "local" },
      });
      await pick(page, "blue");
      await overview(page, "blue", "blue", { worker: manual });
    },
  );
}

for (const mode of ["live", "disconnected", "offline reload"]) {
  for (const preview of [false, true]) {
    base(
      `stack switch while viewing ${preview ? "destination" : "current profile"} - ${mode}`,
      async ({ context }) => {
        await withStack(
          `
version: 1
name: Switch placement tests
scopes:
  default: east
  registry:
    east: {type: local, name: East, read_only: false}
    west: {type: local, name: West, read_only: false}
default_profile: blue
profiles:
  blue: {scope: east}
  green: {scope: west}
services:
  worker:
    control: {local: {read_only: false, run: 'exec sleep 120'}}
`,
          [],
          async ({ address }) => {
            const { page: editor } = await openTab(context, address, "blue");
            const tab = await openTab(context, address, "blue");
            const { page } = tab;
            await open(page);
            if (preview) await pick(page, "green");
            await expect(
              card(page, preview ? "west" : "east").locator("li"),
            ).toHaveCount(1);
            if (mode !== "live") await tab.interrupt();
            await editor.locator("nav .profile select").selectOption("green");
            await editor
              .getByRole("button", { name: "Stop and start" })
              .click();
            await expect(
              editor.getByRole("dialog").locator(".phase"),
            ).toHaveText("Done");
            if (mode === "offline reload") await tab.reload();
            if (mode !== "live") await tab.reconnect();
            await expect(
              option(page, "green").locator(".activeProfile"),
            ).toBeVisible();
            await expect(option(page, "green")).toHaveAttribute(
              "aria-pressed",
              "true",
            );
            await expect(
              card(page, "west").locator("li[title=worker]"),
            ).toContainText("Process");
            await expect(card(page, "east")).toContainText(
              "No resources in this profile",
            );
            await expect(option(page, "blue")).toContainText("Default");
          },
        );
      },
    );
  }
}

test("apply a preview without leaving environments", async ({ stack }) => {
  const { page } = await stack.open();
  await open(page);
  await pick(page, "green");
  await page.getByRole("button", { name: "Apply profile" }).click();
  await page.getByRole("button", { name: "Without restart" }).click();
  await overview(page, "green", "green");
  await expect(page).toHaveURL(/view=environments/);
});
