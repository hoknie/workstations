import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { chooseBindingScope, chooseProfile } from "./stack.mjs";
import { openTab, readPids, waitForStart, withStack } from "./stack.mjs";

const workspace = `
version: 1
name: Binding tests
scopes:
  default: east
  registry:
    east: {type: local, name: East, read_only: false}
    west: {type: local, name: West, read_only: false}
    north: {type: local, name: North, read_only: false}
default_profile: blue
profiles:
  blue: {scope: east}
  green:
    scope: west
    overrides:
      services:
        worker: {control: command}
services:
  worker:
    control:
      default: local
      local: {read_only: false, run: 'echo $$ >> starts && exec sleep 120'}
      command: 'true'
  sibling:
    control: {command: 'true'}
infrastructure:
  cache:
    control: {command: 'true'}
`;

const test = base.extend({
  stack: async ({ context }, use) =>
    withStack(workspace, ["worker"], async ({ address, cwd, ws }) => {
      const starts = join(cwd, "starts");
      await waitForStart(starts);
      const [pid] = readPids(starts);
      try {
        await use({
          open: () => openTab(context, address, "blue"),
          status: () => JSON.parse(ws("status", "--json")),
        });
        expect(readPids(starts)).toEqual([pid]);
        process.kill(Number(pid), 0);
      } finally {
        // Restore the original process control before the harness runs down.
        ws("-p", "blue", "binding", "reset", "worker");
      }
    }),
});

const defaults = {
  blue: { scope: "east", control: "local" },
  green: { scope: "west", control: "command" },
};
const names = { east: "East", west: "West", north: "North" };
const methods = { command: "Command", local: "Process" };
const manual = { scope: "north", control: "command" };
const profile = (page) => page.locator("nav .profileTrigger");
const target = (page, id = "worker") =>
  page.locator('[data-resource="' + id + '"]').locator(".target");
const form = (page) => page.locator(".binding");
const environment = (page) =>
  form(page).locator(".environmentChoices .pickerTrigger");
const control = (page) => form(page).getByLabel("Control", { exact: true });
const button = (page, name) =>
  form(page).getByRole("button", { name, exact: true });
const close = (page) =>
  page.getByRole("button", { name: "Close", exact: true }).click();

async function verify(page, binding, id = "blue") {
  const effective = { ...defaults[id], ...binding };
  await expect(profile(page)).toHaveJSProperty("value", id);
  await expect(target(page).locator(":scope > span")).toContainText(
    names[effective.scope],
  );
  await expect(target(page).locator("small")).toContainText(
    methods[effective.control],
  );
  await expect(target(page).locator("span .bindingPin")).toHaveCount(
    binding?.scope ? 1 : 0,
  );
  await expect(target(page).locator("small .bindingPin")).toHaveCount(
    binding?.control ? 1 : 0,
  );
  await expect(target(page, "sibling")).toHaveText(
    names[defaults[id].scope] + "Command",
  );
}

async function verifyForm(page, binding, id = "blue") {
  await expect(environment(page)).toHaveJSProperty(
    "value",
    binding?.scope ?? "",
  );
  await expect(control(page)).toHaveValue(binding?.control ?? "");
  await environment(page).click();
  await expect(
    form(page)
      .locator(".environmentChoices [role=option]")
      .filter({ hasText: "Current" }),
  ).toHaveAttribute("data-id", binding?.scope ?? defaults[id].scope);
  await environment(page).click();
  await expect(button(page, "Apply")).toBeDisabled();
  await expect(button(page, "Reset binding")).toHaveCount(binding ? 1 : 0);
}

async function save(page, binding) {
  if (binding) {
    await chooseBindingScope(page, binding.scope ?? "");
    await control(page).selectOption(binding.control ?? "");
    await button(page, "Apply").click();
  } else await button(page, "Reset binding").click();
  await expect(form(page).getByRole("status")).toHaveText(
    binding ? "Binding applied" : "Profile settings restored",
  );
}
async function change(page, binding) {
  await target(page).click();
  await save(page, binding);
  await close(page);
}
async function selectProfile(page, id) {
  await chooseProfile(page, id);
  await page.getByRole("button", { name: "Without restart" }).click();
  await expect(profile(page)).toHaveJSProperty("value", id);
}

export {
  test,
  defaults,
  names,
  methods,
  manual,
  profile,
  target,
  form,
  environment,
  control,
  button,
  close,
  verify,
  verifyForm,
  save,
  change,
  selectProfile,
};
