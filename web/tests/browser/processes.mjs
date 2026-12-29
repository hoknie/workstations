import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { openTab, readPids, waitForStart, withStack } from "./stack.mjs";

// A hook barrier lets the test choose exactly when the server can finish.
function hook(action, id) {
  const step = action + "-" + id;
  return `
          before_${action}:
            - command: |
                echo ${step} >> trace
                if [ -f pause-${step} ]; then
                  echo checkpoint-${step}
                  while [ -f pause-${step} ] && [ ! -f release ]; do sleep 0.05; done
                  echo released-${step}
                fi
                if [ -f fail-${step} ]; then exit 1; fi`;
}
export function processTests({ resources, always = [], manual = [] }) {
  const names = Object.keys(resources);
  const workspace = `
version: 1
name: Resource tests
default_profile: test
profiles:
  test: {scope: local}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
${names
  .map(
    (id) => `
  ${id}:
    ${resources[id] ? "dependencies: [" + resources[id] + "]" : ""}
    autostart: ${!manual.includes(id)}
    control:
      local:
        read_only: false
        run: 'echo $$ >> ${id}.pids && exec sleep 120'
        hooks:${hook("start", id)}${hook("stop", id)}
`,
  )
  .join("")}
`;

  return base.extend({
    initial: [[], { option: true }],
    stack: async ({ context, initial }, use) =>
      withStack(
        workspace,
        always.length || initial.length ? [...always, ...initial] : null,
        async ({ address, cwd, ws }) => {
          const file = (name) => join(cwd, name);
          const signal = (name) => writeFileSync(file(name), "");
          const read = (name) =>
            readFileSync(file(name), "utf8").trim().split("\n").filter(Boolean);
          const release = () => signal("release");
          await Promise.all(
            [...always, ...initial].map((id) =>
              waitForStart(file(id + ".pids")),
            ),
          );
          writeFileSync(file("trace"), "");
          try {
            await use({
              open: () => openTab(context, address),
              trace: () => read("trace"),
              pids: (id) => readPids(file(id + ".pids")),
              status: () =>
                Object.fromEntries(
                  JSON.parse(ws("status", "--json")).services.map((s) => [
                    s.name,
                    s.state,
                  ]),
                ),
              advance: (step) => rmSync(file("pause-" + step)),
              pause: (step) => signal("pause-" + step),
              fail: (step) => signal("fail-" + step),
              recover: (step) => rmSync(file("fail-" + step)),
              release,
            });
          } finally {
            release();
            for (const id of names)
              for (const action of ["start", "stop"])
                rmSync(file("fail-" + action + "-" + id), { force: true });
          }
        },
      ),
  });
}
// Dependency previews also have role="dialog" but never open a modal.
const dialog = (page) => page.locator("dialog:modal");
const cancel = (page) => dialog(page).locator(".cancelJob");
const phase = (page, status) =>
  expect(dialog(page).locator(".phase")).toHaveText(status);
async function finish(page, status = "Done") {
  await phase(page, status);
  await expect(page.locator(".liveBar")).toHaveCount(0);
  await dialog(page)
    .getByRole("button", { name: "Close", exact: true })
    .click();
}
async function disrupt(tab, mode) {
  if (mode === "online") return;
  if (mode === "close") return tab.page.close();
  if (mode === "reload") return tab.page.reload();
  await tab.interrupt();
  await expect(dialog(tab.page)).toContainText("Disconnected");
  if (await cancel(tab.page).count())
    await expect(cancel(tab.page)).toBeDisabled();
  if (mode === "offline-reload") await tab.reload();
}

export { dialog, cancel, phase, finish, disrupt };
