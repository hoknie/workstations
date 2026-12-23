import { existsSync, renameSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test as base } from "playwright/test";

import { openTab, withStack } from "./stack.mjs";

// Each process acknowledges a batch only after writing it to stdout or stderr.
const services = ["alpha", "beta"];
const workspace = `
version: 1
name: Log tests
default_profile: test
profiles:
  test: {scope: local}
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
${services
  .map(
    (id) => `
  ${id}:
    control:
      local:
        read_only: false
        run: |
          while :; do
            if [ -f ${id}.batch ]; then
              cat ${id}.batch${id === "beta" ? " >&2" : ""}
              rm ${id}.batch
            fi
            sleep 0.05
          done
`,
  )
  .join("")}
`;

const test = base.extend({
  stack: async ({ context }, use) =>
    withStack(workspace, services, async ({ address, cwd, ws }) => {
      await use({
        open: () => openTab(context, address),
        stop: () => ws("stop", "alpha"),
        async write(lines, id = "alpha") {
          if (!lines.length) return;
          const batch = join(cwd, id + ".batch");
          writeFileSync(batch + ".tmp", lines.join("\n") + "\n");
          renameSync(batch + ".tmp", batch);
          await expect.poll(() => existsSync(batch)).toBe(false);
        },
      });
    }),
});

export { test, services };
