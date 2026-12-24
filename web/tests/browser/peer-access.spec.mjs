import { expect, test } from "playwright/test";

import { withPeer } from "./peer-stack.mjs";

const button = (page, name) => page.getByRole("button", { name, exact: true });
const timeout = 15000;
const row = (admin) => admin.locator(".tokenEdit", { hasText: "operator" });

async function checkResources(page, state) {
  const active = state === "active",
    denied = state === "denied";
  await expect(page.getByText("Unknown", { exact: true })).toHaveCount(
    denied ? 2 : 0,
    { timeout },
  );
  await expect(button(page, "Stop client")).toBeEnabled();
  for (const name of [
    "Logs worker",
    "Restart worker",
    "Stop worker",
    "Start spare",
  ]) {
    if (active || (!denied && name === "Start spare"))
      await expect(button(page, name)).toBeEnabled({ timeout });
    else await expect(button(page, name)).toHaveCount(0, { timeout });
  }
}

async function checkLogs(logs, state, reopened) {
  const active = state === "active";
  // Reload closes the drawer. Only reopen it after the server grants access.
  if (reopened) {
    await checkResources(logs.page, state);
    await expect(logs.page.locator(".logRow")).toHaveCount(0);
    const open = button(logs.page, "Logs worker");
    if (!active) {
      await expect(open).toHaveCount(0, { timeout });
      return;
    }
    await open.click({ timeout });
  }
  await expect(logs.page.locator("aside .phase")).toHaveText(
    active ? "Live" : "Error",
    { timeout },
  );
  const messages = logs.page.locator(".logRow");
  if (active)
    await expect(messages.first()).toContainText("ready", { timeout });
  else await expect(messages).toHaveCount(0);
}

async function permissions(admin, enabled) {
  await row(admin).click();
  for (const op of ["Logs", "Start", "Stop", "Restart"])
    await admin
      .getByLabel(op + " - worker", { exact: true })
      .setChecked(enabled);
  await button(admin, "Save permissions").click();
  await expect(admin.getByRole("dialog")).toHaveCount(0);
}

async function disconnect(peer, outage, expectedPhase) {
  await Promise.all(outage.offline.map((tab) => peer[tab].interrupt()));
  if (expectedPhase && outage.offline.includes("logs"))
    await expect(peer.logs.page.locator("aside .phase")).toHaveText(
      expectedPhase,
    );
}

// Verify the connected tab before allowing the other socket to reconnect.
async function checkConnected(peer, outage, state, counts) {
  if (!outage.offline.includes("main"))
    await checkResources(peer.main.page, state);
  if (!outage.offline.includes("logs"))
    await checkLogs(peer.logs, state, counts.logs > 0);
}

async function reloadTabs(peer, { offline, reload }, counts) {
  await Promise.all(
    reload.map(async (tab) => {
      counts[tab]++;
      if (offline.includes(tab)) {
        await peer[tab].reload();
      } else {
        // The other socket stays blocked while this document starts a fresh session.
        const previous = peer.connections[tab];
        await peer[tab].page.reload();
        await expect
          .poll(() => peer.connections[tab], { timeout })
          .toBe(previous + 1);
        await peer[tab].restore(counts[tab]);
        await expect(peer[tab].page.locator("nav .profile select")).toHaveValue(
          "remote",
        );
      }
      await expect(peer[tab].page.locator(".logRow")).toHaveCount(0);
    }),
  );
}

async function reconnect({ main, logs }, counts) {
  await Promise.all([main.restore(counts.main), logs.restore(counts.logs)]);
  for (const { page } of [main, logs])
    await expect(page.locator("nav .profile select")).toHaveValue("remote");
}

// Keep the second socket gated until the first tab renders the current policy.
async function restoreFirst(peer, outage, counts, state) {
  if (!outage?.first) return;
  const first = outage.first;
  const second = first === "main" ? "logs" : "main";
  const sessions = peer.connections[second];
  await peer[first].restore(counts[first]);
  await expect(peer[first].page.locator("nav .profile select")).toHaveValue(
    "remote",
  );
  if (first === "main") await checkResources(peer.main.page, state);
  else await checkLogs(peer.logs, state, counts.logs > 0);
  expect(peer.connections[second]).toBe(sessions);
  const page = peer[second].page;
  if (outage.reload.includes(second))
    await expect(page.locator("main.loading")).toBeVisible();
  else await expect(page.locator("nav .profile select")).toBeDisabled();
}

async function restrict({ admin, api, key }, scenario) {
  let next = key;
  const partial = scenario === "permissions";
  if (partial) await permissions(admin, false);
  if (scenario === "revocation") {
    await button(admin, "Revoke token - operator").click();
    await button(admin, "Revoke token").click();
    await expect(row(admin)).toHaveCount(0);
  }
  if (scenario === "expiry") {
    await expect(row(admin)).toContainText("Active");
    await expect(row(admin)).toContainText("Expired", { timeout: 22000 });
  }
  if (scenario === "rotation") {
    await row(admin).click();
    await admin.locator("dialog .tokenFields select").selectOption("");
    await button(admin, "Rotate key").click();
    const modal = admin.getByRole("dialog", {
      name: /stop working for all clients/,
    });
    await button(modal, "Rotate key").click();
    next = (await admin.locator(".tokenBox code").innerText()).trim();
  }
  await expect.poll(() => api(key)).toBe(partial ? "200" : "403");
  for (const action of ["logs", "start", "stop", "restart"])
    expect(api(key, action)).toBe("403");
  if (!partial) expect(api(key, "start", "spare")).toBe("403");

  return next;
}

const both = ["main", "logs"];
const label = (tabs) => tabs.join("+") || "none";
const outages = [{ name: "online" }];
for (const mode of ["both", "single", "sequential"]) {
  const variants = (mode === "single" ? [["main"], ["logs"]] : [both]).flatMap(
    (offline) =>
      [[], ["main"], ["logs"], both].map((reload) => ({
        offline,
        reload,
        name:
          label(offline) +
          " offline reload " +
          label(reload) +
          (reload.some((tab) => !offline.includes(tab))
            ? " (online reload)"
            : ""),
      })),
  );
  const cuts =
    mode === "sequential"
      ? variants.flatMap((cut) =>
          both.map((first) => ({
            ...cut,
            first,
            name: cut.name + " restore " + first + " first",
          })),
        )
      : variants;
  for (const loss of cuts) {
    outages.push(
      { name: "loss " + loss.name, loss },
      { name: "recovery " + loss.name, recovery: loss },
      { name: "continuous " + loss.name, loss, continuous: true },
    );
    for (const recovery of cuts)
      outages.push({
        name: "loss " + loss.name + " then recovery " + recovery.name,
        loss,
        recovery,
      });
  }
}

for (const scenario of ["permissions", "revocation", "expiry", "rotation"]) {
  for (const outage of outages) {
    test(
      "remote access - " + scenario + " - " + outage.name,
      async ({ context }) => {
        test.setTimeout(90000);
        await withPeer(context, scenario === "expiry", async (peer) => {
          const { admin, logs, key, api, connect, issue } = peer;
          await button(logs.page, "Logs worker").click();
          await checkResources(peer.main.page, "active");
          await checkLogs(logs, "active", false);
          expect(api(key, "logs")).toBe("200");

          const counts = { main: 0, logs: 0 };
          if (outage.loss) await disconnect(peer, outage.loss, "Disconnected");
          let next = await restrict(peer, scenario);
          const partial = scenario === "permissions";
          const state = partial ? "restricted" : "denied";
          if (outage.loss) {
            await reloadTabs(peer, outage.loss, counts);
            await checkConnected(peer, outage.loss, state, counts);
          }
          if (!outage.continuous) {
            await restoreFirst(peer, outage.loss, counts, state);
            if (outage.loss) await reconnect(peer, counts);
            await checkResources(peer.main.page, state);
            await checkLogs(logs, state, counts.logs > 0);
            if (outage.recovery)
              await disconnect(
                peer,
                outage.recovery,
                counts.logs ? null : "Error",
              );
          }

          if (partial) await permissions(admin, true);
          else {
            if (scenario !== "rotation") next = issue();
            expect(next !== key).toBe(true);
            connect(next);
            expect(api(key)).toBe("403");
          }
          expect(api(next)).toBe("200");
          await expect.poll(() => api(next, "logs")).toBe("200");
          if (outage.recovery) await reloadTabs(peer, outage.recovery, counts);
          const pending = outage.continuous ? outage.loss : outage.recovery;
          if (pending) await checkConnected(peer, pending, "active", counts);
          await restoreFirst(peer, pending, counts, "active");
          await reconnect(peer, counts);
          await checkResources(peer.main.page, "active");
          const logsAlreadyOpen =
            pending &&
            (pending.first === "logs" || !pending.offline.includes("logs"));
          await checkLogs(logs, "active", counts.logs > 0 && !logsAlreadyOpen);
          peer.emit();
          await expect(logs.page.locator(".logMessage")).toHaveText(
            ["ready", "resumed"],
            { timeout },
          );
          await reconnect(peer, counts);
          for (const tab of both) {
            const sessions = [outage.loss, outage.recovery].filter(
              (cut) => cut?.offline.includes(tab) || cut?.reload.includes(tab),
            );
            expect(peer.connections[tab]).toBe(1 + sessions.length);
          }
        });
      },
    );
  }
}
