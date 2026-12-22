import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { stages } from "#features/operations/stageName";

import {
  languageFor,
  languages,
  serverMessage,
  switchLanguage,
  t,
  translate,
} from "#i18n";
import es from "#i18n/es";
import { messages } from "#i18n/messages";
import ru from "#i18n/ru";
import { states } from "#i18n/states";
import zh from "#i18n/zh";

import { restoreActivity, serializeActivity } from "#model/activity";
import { actions, formatTitle, operationOutput } from "#model/operation";
import { filters, labels } from "#model/status";
import { groups, methods } from "#model/workspace";

test("the dashboard defaults to English and supports four languages", () => {
  assert.deepEqual(Object.keys(languages), ["en", "es", "zh", "ru"]);
  for (const value of [undefined, null, "constructor", "fr"])
    assert.equal(languageFor(value), "en");
  assert.equal(translate("en", "Resources"), "Resources");
  assert.equal(translate("es", "Resources"), "Recursos");
  assert.equal(translate("zh", "Resources"), "\u8d44\u6e90");
  assert.equal(
    translate("ru", "Resources"),
    "\u0420\u0435\u0441\u0443\u0440\u0441\u044b",
  );
  assert.equal(
    translate("zh", "{count} of {total} running", { count: 2, total: 7 }),
    "\u5171 7 \u4e2a\uff0c\u8fd0\u884c\u4e2d 2 \u4e2a",
  );
  assert.equal(translate("ru", "custom output"), "custom output");
});

test("catalogs cover UI messages and preserve interpolation fields", () => {
  const fields = (value) => (value.match(/\{\w+\}/g) || []).sort();
  // ESLint checks static call sites. Include keys chosen from runtime data here.
  const keys = new Set([
    ...Object.values(states),
    ...Object.values(stages),
    ...Object.values(labels),
    ...Object.values(actions),
    ...Object.values(messages),
    ...Object.keys(filters),
    ...Object.values(groups),
    ...Object.values(methods).filter(
      (key) => !["API", "Compose"].includes(key),
    ),
    "Resources",
    "Map",
    "Environments",
    "Admin",
    "development",
    "production",
    "start denied",
    "stop denied",
    "restart denied",
    "logs denied",
    "exec denied",
    "started",
    "completed",
    "available",
    "Reopen the link from the terminal",
    "Connection lost. Reconnecting...",
    "No connection to Workstation",
    "Error details were not saved.",
    "Refreshing",
    "Updating binding",
    "Binding applied",
    "Profile settings restored",
    "Copy the token manually",
    "Copied",
    "Copy failed",
    "Wait for the command to finish",
    "TRACE",
    "DEBUG",
    "INFO",
    "NOTICE",
    "WARN",
    "WARNING",
    "ERROR",
    "FATAL",
    "PANIC",
    "Error",
    "Done",
    "In progress...",
  ]);
  const catalogs = { es, zh, ru };
  assert.deepEqual(Object.keys(languages), ["en", ...Object.keys(catalogs)]);
  for (const catalog of Object.values(catalogs)) {
    for (const key of Object.keys(catalog)) keys.add(key);
  }
  // These words also have the same spelling in Spanish.
  const sharedSpanish = new Set([
    "Control",
    "Error",
    "Local",
    "Manual",
    "Variable",
  ]);
  for (const key of keys) {
    assert.ok(key.trim(), "Blank English source key");
    for (const [language, catalog] of Object.entries(catalogs)) {
      const value = catalog[key];
      const location = language + " / " + key;
      assert.ok(
        Object.hasOwn(catalog, key) &&
          typeof value === "string" &&
          value.trim(),
        "Missing translation " + location,
      );
      if (language !== "es" || !sharedSpanish.has(key))
        assert.notEqual(value.trim(), key, "Untranslated key " + location);
      assert.deepEqual(
        fields(value),
        fields(key),
        "Placeholder mismatch " + location,
      );
    }
  }
});

test("all server codes have dashboard translations and matching parameters", () => {
  const source = readFileSync(
    new URL("../../src/libs/workspaces/src/dto/diagnostic.rs", import.meta.url),
    "utf8",
  );
  const codes = [...source.matchAll(/^\s+(\w+)\(([^)]*)\) => "/gm)];
  assert.deepEqual(
    codes.map(([, code]) => code).sort(),
    Object.keys(messages).sort(),
  );
  for (const [, code, args] of codes) {
    const params = Object.fromEntries(
      args
        .split(", ")
        .filter(Boolean)
        .map((name) => [name, "test_" + name]),
    );
    if (code === "operation_denied") params.operation = "start";
    const error = { code, params };
    const raw = serializeActivity([
      { id: "one", title: "test", finishedAt: 1, error, resources: new Map() },
    ]);
    assert.deepEqual(restoreActivity(raw)[0].error, error);
    for (const lang of Object.keys(languages)) {
      try {
        switchLanguage(lang);
        const result = serverMessage({ code, params });
        assert.doesNotMatch(result, /undefined|\{\w+\}/, code);
        if (code !== "operation_denied")
          for (const value of Object.values(params))
            assert.ok(result.includes(value), code + " " + result);
      } finally {
        switchLanguage("en");
      }
    }
  }
});

test("diagnostics and history retranslate from codes without parsing command output", () => {
  const cause = {
    code: "missing_workspace",
    params: { context: "i:db", path: "/tmp/demo: start denied" },
  };
  const error = { code: "stack_start_failed", params: {}, cause };
  const job = {
    summary: [
      { resource: "i:db", message: { code: "outcome_started", params: {} } },
      { resource: "task", output: "started" },
    ],
  };
  try {
    for (const lang of ["es", "zh", "ru", "en"]) {
      switchLanguage(lang);
      assert.equal(
        serverMessage(error),
        t("Failed to start the new stack") +
          ": i:db: " +
          t("missing workspace {path}", cause.params),
      );
      assert.equal(
        serverMessage({ code: "constructor", params: {} }),
        t("Execution failed"),
      );
      assert.equal(
        serverMessage("worker: start denied"),
        "worker: start denied",
      );
      assert.equal(
        serverMessage({
          code: "command_failed",
          params: { context: "worker", command: "sh", exit_code: 17 },
        }),
        "worker: " +
          t("{command} failed ({reason})", {
            command: "sh",
            reason: t("exit status") + ": 17",
          }),
      );
      assert.equal(
        formatTitle({ key: "Starting", target: "i:db" }),
        t("Starting") + " - i:db",
      );
      assert.equal(formatTitle("Start - i:db"), "Start - i:db");
      assert.equal(
        operationOutput(job),
        "i:db - " + t("Started") + "\ntask - started",
      );
      assert.equal(
        operationOutput({ output: "i:db - started" }),
        "i:db - started",
      );
    }
  } finally {
    switchLanguage("en");
  }
});
