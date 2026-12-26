import { expect } from "playwright/test";

import {
  button,
  change,
  close,
  control,
  environment,
  manual,
  names,
  save,
  selectProfile,
  target,
  test,
  verify,
  verifyForm,
} from "./binding-stack.mjs";
import { expectCentered } from "./drawer.mjs";
import { chooseBindingScope } from "./stack.mjs";

test("binding dialog keeps the draft across desktop and narrow layouts", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await page.setViewportSize({ width: 1512, height: 854 });
  await target(page).click();
  await expectCentered(page);
  await chooseBindingScope(page, "west");
  await page.setViewportSize({ width: 900, height: 854 });
  const dialog = page.getByRole("dialog");
  await expect(dialog).toHaveCSS("height", "854px");
  await expect(environment(page)).toContainText("West");
  await page.setViewportSize({ width: 901, height: 854 });
  await expectCentered(page);
  await expect(environment(page)).toContainText("West");
  await close(page);
});

const transitions = [
  ["apply", null, manual],
  ["replace", manual, { scope: "west", control: "local" }],
  ["reset", manual, null],
];
for (const [action, from, to] of transitions) {
  for (const outage of ["online", "observer offline", "both reconnect"]) {
    for (const [mask, label] of [
      "neither",
      "editor",
      "observer",
      "both",
    ].entries()) {
      test(`${action} - ${outage} - reload ${label}`, async ({ stack }) => {
        const tabs = await Promise.all([stack.open(), stack.open()]);
        const [editor, observer] = tabs;
        const loads = [0, 0];
        tabs.forEach(({ page }, i) => page.on("load", () => loads[i]++));
        const each = (fn) => Promise.all(tabs.map(fn));
        if (from) await change(editor.page, from);
        await each(({ page }) => verify(page, from));
        await target(observer.page).click();
        await verifyForm(observer.page, from);
        if (outage === "observer offline") await observer.interrupt();
        await change(editor.page, to);
        await verify(editor.page, to);
        if (outage === "observer offline") {
          await verify(observer.page, from);
          await expect(environment(observer.page)).toBeDisabled();
        } else {
          await verifyForm(observer.page, to);
          await verify(observer.page, to);
        }
        if (outage === "both reconnect") await each((tab) => tab.interrupt());
        await each(async (tab, i) => {
          const reload = Boolean(mask & (1 << i));
          const offline =
            outage === "both reconnect" ||
            (outage === "observer offline" && i === 1);
          if (reload) {
            if (offline) await tab.reload();
            else await tab.page.reload();
          }
        });
        await each(async (tab, i) => {
          if (
            outage === "both reconnect" ||
            (outage === "observer offline" && i === 1)
          )
            await tab.restore(Boolean(mask & (1 << i)));
          await verify(tab.page, to);
          if (i === 0 || mask & 2) await target(tab.page).click();
          await verifyForm(tab.page, to);
        });
        expect(loads).toEqual([mask & 1, mask >> 1]);
        const rows = stack.status().services;
        expect(rows.find((r) => r.name === "worker").binding).toEqual(to);
        expect(
          rows
            .filter((r) => r.name !== "worker")
            .every((r) => r.binding === null),
        ).toBe(true);
      });
    }
  }
}

for (const field of ["scope", "control"]) {
  test(`inherit only ${field} and keep the other override across reloads`, async ({
    stack,
  }) => {
    const { page } = await stack.open();
    const partial = { ...manual };
    delete partial[field];
    for (const binding of [partial, manual, partial, null]) {
      await change(page, binding);
      await page.reload();
      await verify(page, binding);
      await target(page).click();
      await verifyForm(page, binding);
      await close(page);
    }
  });

  test(`a saved ${field} follows live updates without losing another draft field`, async ({
    stack,
  }) => {
    const { page: a } = await stack.open();
    const { page: b } = await stack.open();
    await target(b).click();
    const draft = field === "scope" ? control : environment;
    const live = field === "scope" ? environment : control;
    const value = field === "scope" ? manual.control : manual.scope;
    if (field === "scope") await control(b).selectOption(value);
    else await chooseBindingScope(b, value);
    await change(a, { [field]: manual[field] });
    await expect(live(b)).toHaveJSProperty("value", manual[field]);
    await expect(draft(b)).toHaveJSProperty("value", value);
    await button(b, "Apply").click();
    await verifyForm(b, manual);
    await verify(a, manual);
    await change(a, null);
    await verifyForm(b, null);
  });
}

test("a matching save resolves pending edits and later resets propagate", async ({
  stack,
}) => {
  const { page: a } = await stack.open();
  const { page: b } = await stack.open();
  await target(b).click();
  await chooseBindingScope(b, manual.scope);
  await control(b).selectOption(manual.control);
  await expect(button(b, "Apply")).toBeEnabled();
  await change(a, manual);
  await verifyForm(b, manual);
  await change(a, null);
  await verifyForm(b, null);
});

test("unsaved choices stay local and closing the drawer discards them", async ({
  stack,
}) => {
  const { page: a } = await stack.open();
  const { page: b } = await stack.open();
  await target(a).click();
  await chooseBindingScope(a, "north");
  await environment(a).click();
  await expect(a.locator(".environmentChoices [data-id=east]")).toContainText(
    "Current",
  );
  await environment(a).click();
  await verify(b, null);
  await close(a);
  await target(a).click();
  await verifyForm(a, null);
  await control(a).selectOption("command");
  await a.reload();
  await verify(a, null);
  await verify(b, null);
});

test("latest binding wins across a disconnected observer and a fresh tab", async ({
  stack,
}) => {
  const { page } = await stack.open();
  const observer = await stack.open();
  await observer.interrupt();
  await change(page, manual);
  await change(page, null);
  await change(page, { scope: "west" });
  await page.close();
  await observer.restore(false);
  await verify(observer.page, { scope: "west" });
  const fresh = await stack.open();
  await verify(fresh.page, { scope: "west" });
  await change(fresh.page, null);
  await verify(observer.page, null);
});

test("@golden saved bindings and resets are isolated across profiles and tabs", async ({
  stack,
}) => {
  const { page: a } = await stack.open();
  const { page: b } = await stack.open();
  const other = { scope: "east", control: "local" };
  await selectProfile(b, "green");
  await verify(b, null, "green");
  await change(a, manual);
  await verify(b, null, "green");
  await change(b, other);
  await verify(a, manual);
  await verify(b, other, "green");
  await b.reload();
  await verify(b, other, "green");
  await selectProfile(b, "blue");
  await verify(b, manual);
  await change(b, null);
  await verify(a, null);
  await selectProfile(a, "green");
  await verify(a, other, "green");
  await change(a, null);
  await verify(a, null, "green");
  await verify(b, null);
});

test("resource details receive live updates and can reset a list binding", async ({
  stack,
}) => {
  const { page: a } = await stack.open();
  const { page: b } = await stack.open();
  await b.locator(".name").filter({ hasText: "worker" }).click();
  const detail = b.locator(".environmentButton");
  await expect(detail).toContainText("East");
  await change(a, manual);
  await expect(detail).toContainText("North");
  await b.reload();
  await detail.click();
  await verifyForm(b, manual);
  await save(b, null);
  await verify(a, null);
});

test("inactive profile preview follows binding updates and resets", async ({
  stack,
}) => {
  const { page: a } = await stack.open();
  const { page: b } = await stack.open();
  await selectProfile(b, "green");
  await b
    .locator(".pageMenu button")
    .filter({ hasText: "Environments" })
    .click();
  await b.locator(".profileOptions button").filter({ hasText: "blue" }).click();
  const card = (id) =>
    b
      .locator(".scopeCard")
      .filter({ has: b.getByRole("heading", { name: names[id] }) })
      .locator('li[title="worker"]');
  await expect(card("east")).toContainText("Process");
  await change(a, manual);
  await expect(card("north")).toContainText("Command");
  await expect(card("north").getByLabel("Manual binding")).toBeVisible();
  await change(a, null);
  await expect(card("east")).toContainText("Process");
  await expect(card("east").getByLabel("Manual binding")).toHaveCount(0);
});

test("a draft survives reconnect and merges a saved change to the other field", async ({
  stack,
}) => {
  const { page: editor } = await stack.open();
  const observer = await stack.open();
  const { page } = observer;
  await target(page).click();
  await chooseBindingScope(page, "north");
  await observer.interrupt();
  await expect(button(page, "Apply")).toBeDisabled();
  await change(editor, { control: "command" });
  await observer.restore(false);
  await expect(control(page)).toHaveValue("command");
  await expect(environment(page)).toHaveJSProperty("value", "north");
  await button(page, "Apply").click();
  await verify(editor, manual);
});

test("Use profile clears both fields and removes the binding", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await change(page, manual);
  await target(page).click();
  await chooseBindingScope(page, "");
  await control(page).selectOption("");
  await button(page, "Apply").click();
  await verifyForm(page, null);
  await page.reload();
  await verify(page, null);
  expect(
    stack.status().services.find((r) => r.name === "worker").binding,
  ).toBeNull();
});

test("service and infrastructure bindings survive independent resets", async ({
  stack,
}) => {
  const { page: a } = await stack.open();
  const { page: b } = await stack.open();
  await change(a, manual);
  await target(b, "i:cache").click();
  await save(b, { scope: "west" });
  await close(b);
  await expect(target(a, "i:cache")).toContainText("West");
  await change(a, null);
  await b.reload();
  await verify(b, null);
  await target(b, "i:cache").click();
  await verifyForm(b, { scope: "west" });
  await save(b, null);
  await expect(target(a, "i:cache")).toContainText("East");
});

test("switching profiles after closing the drawer discards the draft and retains saved overrides", async ({
  stack,
}) => {
  const { page } = await stack.open();
  await change(page, manual);
  await target(page).click();
  await chooseBindingScope(page, "west");
  await expect(page.locator("dialog .bindingProfile")).toHaveCount(0);
  await close(page);
  await selectProfile(page, "green");
  await target(page).click();
  await verifyForm(page, null, "green");
  await close(page);
  await selectProfile(page, "blue");
  await page.reload();
  await verify(page, manual);
});
