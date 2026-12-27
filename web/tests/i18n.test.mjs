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
  wireKeys,
} from "#i18n";
import en from "#i18n/en";
import es from "#i18n/es";
import { messages } from "#i18n/messages";
import ru from "#i18n/ru";
import { states } from "#i18n/states";
import zh from "#i18n/zh";

import { activityItems } from "#model/activity";
import { actions, formatTitle, operationOutput } from "#model/operation";
import { filters, labels } from "#model/status";
import { groups, methods } from "#model/workspace";

test("the dashboard defaults to English and supports four languages", () => {
  assert.deepEqual(Object.keys(languages), ["en", "es", "zh", "ru"]);
  for (const value of [undefined, null, "constructor", "fr"])
    assert.equal(languageFor(value), "en");
  assert.equal(translate("en", "common.resources"), "Resources");
  assert.equal(translate("es", "common.resources"), "Recursos");
  assert.equal(translate("zh", "common.resources"), "资源");
  assert.equal(translate("ru", "common.resources"), "Ресурсы");
  assert.equal(
    translate("zh", "resources.countOfTotalRunning", { count: 2, total: 7 }),
    "共 7 个，运行中 2 个",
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
    ...Object.keys(filters).map((key) => wireKeys[key]),
    ...Object.values(wireKeys),
    ...Object.values(groups),
    ...Object.values(methods).filter(
      (key) => !["API", "Compose"].includes(key),
    ),
    ...Object.keys(en),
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
    assert.match(key, /^[a-z][a-zA-Z0-9]*(\.[a-z][a-zA-Z0-9]*)+$/);
    assert.ok(en[key]?.trim(), "Missing English translation " + key);
    for (const [language, catalog] of Object.entries(catalogs)) {
      const value = catalog[key];
      const location = language + " / " + key;
      assert.ok(
        Object.hasOwn(catalog, key) &&
          typeof value === "string" &&
          value.trim(),
        "Missing translation " + location,
      );
      if (language !== "es" || !sharedSpanish.has(en[key]))
        assert.notEqual(value.trim(), en[key], "Untranslated key " + location);
      assert.deepEqual(
        fields(value),
        fields(en[key]),
        "Placeholder mismatch " + location,
      );
    }
  }
});

test("all server codes have dashboard translations and matching parameters", () => {
  const source = readFileSync(
    new URL(
      "../../src/libs/workspaces/src/transfers/diagnostic.rs",
      import.meta.url,
    ),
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
    const [item] = activityItems([{ id: "one", action: "up", error }]);
    assert.deepEqual(item.error, error);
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
        t("diagnostic.stackStartFailed") +
          ": i:db: " +
          t("diagnostic.missingWorkspace", cause.params),
      );
      assert.equal(
        serverMessage({ code: "constructor", params: {} }),
        t("diagnostic.executionFailed"),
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
          t("diagnostic.commandSignalled", {
            command: "sh",
            reason: t("common.exitStatus") + ": 17",
          }),
      );
      assert.equal(
        formatTitle({ key: "state.starting", target: "i:db" }),
        t("state.starting") + " - i:db",
      );
      assert.equal(formatTitle("Start - i:db"), "Start - i:db");
      assert.equal(
        operationOutput(job),
        "i:db - " + t("state.started") + "\ntask - started",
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
