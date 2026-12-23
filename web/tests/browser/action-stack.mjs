import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { cancel, dialog, finish, phase } from "./processes.mjs";
import { openTab, readPids, waitForStart, withStack } from "./stack.mjs";

// Two file barriers separate command output before, during and after an outage.
const workspace = (extra) => `
version: 1
name: Action tests
default_profile: test
profiles:
  test: {scope: local}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  worker:
    control:
      local:
        read_only: false
        run: 'echo worker-stream && echo $$ >> starts && exec sleep 180'
        actions:
          inspect:
            name: Inspect files
            command: |
              echo $$ > action.pid
              echo begin >> trace
              echo INFO action-begin
              while [ ! -f advance ]; do sleep 0.05; done
              echo middle >> trace
              echo WARN action-middle >&2
              while [ ! -f release ]; do sleep 0.05; done
              if [ -f fail ]; then
                echo failed >> trace
                echo ERROR action-failed >&2
                exit 7
              fi
              echo end >> trace
              echo INFO action-end
          quick: {name: Quick check, command: 'echo quick >> trace && echo action-quick'}
          silent: {name: Silent check, command: 'echo silent >> trace'}
          burst:
            name: Long report
            command: |
              i=1
              while [ "$i" -le 425 ]; do echo action-line-$i; i=$((i+1)); done
              while [ ! -f release ]; do sleep 0.05; done
          child:
            name: Wait for child
            command: |
              sh -c 'while [ ! -f release ]; do sleep 0.05; done' &
              echo $! > action.pid
              echo action-child
              wait
          launch: {name: Launch worker, operation: start}
          halt: {name: Halt worker, operation: stop}
          recycle: {name: Recycle worker, operation: restart}
${extra}
  limited:
    control:
      local:
        read_only: false
        run: 'exec sleep 180'
        permissions: {exec: false}
        actions:
          inspect: {name: Inspect files, command: 'echo forbidden >> trace'}
          launch: {name: Launch limited, operation: start}
`;
const test = base.extend({
  extraActions: ["", { option: true }],
  stack: async ({ context, extraActions }, use) =>
    withStack(
      workspace(extraActions),
      ["worker"],
      async ({ address, cwd, ws }) => {
        const path = (name) => join(cwd, name);
        const signal = (name) => writeFileSync(path(name), "");
        const read = (name) =>
          readFileSync(path(name), "utf8").trim().split("\n").filter(Boolean);
        const trace = () => read("trace");
        const advance = () => signal("advance");
        const release = () => signal("release");
        await waitForStart(path("starts"));
        signal("trace");
        try {
          await use({
            open: () => openTab(context, address),
            trace,
            advance,
            release,
            fail: () => signal("fail"),
            starts: () => readPids(path("starts")),
            running: () =>
              JSON.parse(ws("status", "--json"))
                .services.filter((s) => s.state === "running")
                .map((s) => s.name),
            alive: () => {
              const [pid] = readPids(path("action.pid"));
              if (!pid) return false;
              try {
                process.kill(Number(pid), 0);
                return true;
              } catch (error) {
                if (error.code === "ESRCH") return false;
                throw error;
              }
            },
          });
        } finally {
          advance();
          release();
        }
      },
    ),
});
const button = (page, name) => page.getByRole("button", { name, exact: true });
const details = (page, id = "worker") =>
  button(page, "Details - " + id).click();
const title = (page, name = "Inspect files") =>
  expect(dialog(page).locator("h2")).toHaveText(name + " - worker");
const messages = (page) =>
  dialog(page)
    .locator(".logMessage")
    .filter({ hasText: /^action-/ });
const logs = (page, steps) =>
  expect(messages(page)).toHaveText(steps.map((step) => "action-" + step));
async function run(page, name = "Inspect files", accept = true) {
  const prompt = page.waitForEvent("dialog").then(async (d) => {
    const question = d.message();
    if (accept) await d.accept();
    else await d.dismiss();
    expect(question).toBe(name + " - worker?");
  });
  await Promise.all([prompt, button(page, name).click()]);
  if (accept) await title(page, name);
}
async function observe(page) {
  await page.locator(".jobTitle").first().click();
}
async function progress(page, steps) {
  await title(page);
  await expect(dialog(page).locator("progress")).toHaveAttribute("max", "1");
  await expect(dialog(page).locator(".stepFilter")).toHaveText("worker");
  await logs(page, steps);
  await expect(cancel(page)).toBeEnabled();
}
async function checkResult(page, status, steps) {
  await phase(page, status);
  await title(page);
  await logs(page, steps);
  if (status === "Done") {
    const output = dialog(page).locator("pre");
    for (const step of steps)
      await expect(output).toContainText("action-" + step);
  } else await expect(dialog(page).locator("pre")).toHaveCount(0);
  await finish(page, status);
}
async function verify(stack, trace) {
  await expect.poll(stack.alive).toBe(false);
  expect(stack.trace()).toEqual(trace);
  expect(stack.running()).toEqual(["worker"]);
  expect(stack.starts()).toHaveLength(1);
}

export {
  button,
  details,
  run,
  progress,
  logs,
  observe,
  checkResult,
  verify,
  test,
};
