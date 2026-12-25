import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { createElement } from "react";
import { renderToStaticMarkup } from "react-dom/server";
import { build } from "esbuild";

async function bundlePages() {
  const { outputFiles } = await build({
    stdin: {
      contents: `
        export { PageMenu } from "#app/PageMenu";
        export { Bindings } from "#features/resources/Bindings";
        export { Drawer } from "#ui/Drawer";
        export { ThemeProvider } from "#ui/ThemeProvider";
        export { ThemeSelector } from "#ui/ThemeSelector";
        export { Select } from "#ui/Select";
        export { Timeline } from "#features/operations/Timeline";
        export { ActivityList } from "#features/activity/ActivityList";
        export { ResourceBadge } from "#features/resources/ResourceBadge";
        export { Environments } from "#pages/Environments";
        export { ResourceDetail } from "#pages/resources/ResourceDetail";
        export { ResourceList } from "#pages/resources/ResourceList";

        export { useFilters } from "#hooks/useFilters";

        export { locale, switchLanguage, subscribeLanguage } from "#i18n";
        export { formatTitle, operation } from "#model/operation";
        export { activityItems } from "#model/activity";
      `,
      resolveDir: fileURLToPath(new URL(".", import.meta.url)),
    },
    bundle: true,
    loader: { ".css": "empty" },
    platform: "node",
    external: ["react", "react-dom", "lucide-react"],
    write: false,
  });
  const load = new Function(
    "require",
    "module",
    "window",
    "navigator",
    outputFiles[0].text,
  );
  return (browser) => {
    const mod = {};
    load(createRequire(import.meta.url), mod, browser, browser?.navigator);
    return mod.exports;
  };
}

const pages = await bundlePages();

test("resource pages default to English even in a Russian browser", () => {
  const empty = { getItem: () => null };
  const { ResourceList, ResourceDetail, useFilters, locale } = pages({
    navigator: { language: "ru-RU" },
    localStorage: empty,
    sessionStorage: empty,
  });
  assert.equal(locale, "en");
  const selected = {
    name: "worker",
    kind: "app",
    state: "running",
    allowed: ["stop"],
    ports: [],
    dependencies: ["storage"],
    variables: {
      PORT: { value: "8021", source: "control" },
      TOKEN: { value: null, source: "inherited" },
    },
    tags: ["local"],
    scope: "test",
  };
  const workspace = {
    data: {
      services: [
        selected,
        {
          ...selected,
          name: "storage",
          title: "Data store",
          state: "stopped",
          dependencies: [],
          allowed: [],
        },
      ],
      profiles: [],
      target: "test",
    },
    scopeName: (id) => id,
  };
  function List({ state = workspace }) {
    return createElement(ResourceList, {
      workspace: state,
      selection: useFilters(),
    });
  }
  const list = renderToStaticMarkup(createElement(List));
  assert.match(list, /aria-label="Stop worker"/);
  assert.match(list, /Running/);
  assert.doesNotMatch(list, /class="tagFilter"/);
  const busy = renderToStaticMarkup(
    createElement(List, {
      state: {
        ...workspace,
        activeJob: true,
        result: { title: "Logs - worker", phase: "Done" },
        job: { resources: new Map([["worker", { stage: "starting" }]]) },
      },
    }),
  );
  assert.match(busy, />Starting</);
  assert.doesNotMatch(busy, /activityButton|Logs - worker|class="last"/);
  const detail = renderToStaticMarkup(
    createElement(ResourceDetail, {
      workspace,
      selected,
      route: { view: "list" },
    }),
  );
  assert.match(detail, /relatedResource.*Data store.*badge .*Stopped/);
  assert.match(detail, /Launch variables.*PORT.*8021.*TOKEN.*Hidden/);
  assert.match(detail, /aria-label="Search by name or visible value"/);
  assert.match(detail, /aria-label="Copy PORT"/);
  assert.doesNotMatch(detail, /aria-label="Copy TOKEN"/);
  assert.match(detail, /Back to resources/);
});

test("the dashboard respects a saved language and defaults to English without storage", () => {
  const blocked = {
    getItem() {
      throw new Error("Storage blocked");
    },
  };
  const saved = { getItem: (key) => (key === "ws.language" ? "es" : null) };
  assert.equal(pages().locale, "en");
  assert.equal(pages({ localStorage: saved }).locale, "es");
  assert.equal(
    pages({ localStorage: blocked, sessionStorage: saved }).locale,
    "es",
  );
  assert.equal(
    pages({ localStorage: blocked, sessionStorage: blocked }).locale,
    "en",
  );
});

test("language changes update existing views and summaries without navigation", () => {
  const writes = [];
  const ui = pages({
    localStorage: { setItem: (...args) => writes.push(args) },
  });
  const changes = [];
  const unsubscribe = ui.subscribeLanguage(() => changes.push(ui.locale));
  const job = ui.operation({
    id: "1",
    action: "up",
    names: ["worker"],
    finishedAt: 42,
  });
  const [summary] = ui.activityItems([
    { ...job, events: job.events.filter((e) => e.stage !== "log") },
  ]);
  const selected = {
    name: "worker",
    kind: "app",
    state: "running",
    allowed: ["stop"],
    ports: [],
    dependencies: [],
    tags: [],
    scope: "test",
  };
  const detail = createElement(ui.ResourceDetail, {
    workspace: {
      data: { services: [selected], profiles: [] },
      scopeName: (id) => id,
    },
    selected,
    route: { view: "list" },
  });
  assert.doesNotMatch(renderToStaticMarkup(detail), /Launch variables/);
  assert.match(renderToStaticMarkup(detail), /Stop worker/);
  ui.switchLanguage("es");
  ui.switchLanguage("es");
  const translated = renderToStaticMarkup(detail);
  assert.match(translated, /Detener worker/);
  assert.match(translated, /En ejecuci\u00f3n/);
  assert.equal(ui.formatTitle(summary.title), "Iniciando - worker");
  assert.equal(
    ui.formatTitle({ name: "Start", target: "worker" }),
    "Start - worker",
  );
  assert.deepEqual(writes, [["ws.language", "es"]]);
  unsubscribe();
  ui.switchLanguage("en");
  assert.deepEqual(changes, ["es"]);
  assert.equal(ui.formatTitle(job.title), "Starting - worker");
  assert.match(renderToStaticMarkup(detail), /Stop worker/);
});

test("language changes still work when both stores reject writes", () => {
  const blocked = {
    setItem() {
      throw new Error("blocked");
    },
  };
  const ui = pages({ localStorage: blocked, sessionStorage: blocked });
  ui.switchLanguage("zh");
  assert.equal(ui.locale, "zh");
  ui.switchLanguage("invalid");
  assert.equal(ui.locale, "en");
});

test("status hints, history and expanded progress translate at render time", () => {
  const ui = pages();
  const job = ui.operation({
    id: "op",
    action: "up",
    names: ["api"],
    finishedAt: 42,
    complete: true,
    error: { code: "process_stopped", params: { context: "api" } },
    events: [
      {
        resource: "api",
        stage: "waiting",
        message: {
          code: "readiness_check",
          params: {
            attempt: 1,
            total: 3,
            state: "running",
            health: "unhealthy",
          },
        },
      },
      {
        resource: "api",
        stage: "log",
        message: "custom output: process stopped, check logs",
      },
      {
        resource: "api",
        stage: "failed",
        message: {
          code: "operation_denied",
          params: { operation: "start", context: "api" },
        },
      },
    ],
  });
  const badge = createElement(ui.ResourceBadge, {
    s: {
      state: "unknown",
      detail: {
        code: "missing_variable",
        params: { variable: "PORT", context: "api" },
      },
    },
  });
  const timeline = createElement(ui.Timeline, { job, canRead: () => true });
  const items = ui.activityItems([
    { ...job, events: job.events.filter((e) => e.stage !== "log") },
  ]);
  const history = createElement(ui.ActivityList, { items });
  const restored = createElement(ui.Timeline, {
    job: items[0],
    canRead: () => false,
  });
  ui.switchLanguage("es");
  assert.match(
    renderToStaticMarkup(badge),
    /title="api: Falta la variable PORT"/,
  );
  const progress = renderToStaticMarkup(timeline);
  assert.match(progress, /api: Inicio denegado/);
  assert.match(progress, /El proceso se detuvo/);
  assert.match(progress, /title="Filtrar por recurso"/);
  assert.match(progress, /custom output: process stopped, check logs/);
  assert.doesNotMatch(progress, /running unhealthy|Readiness check/);
  assert.match(renderToStaticMarkup(history), /Iniciando - api/);
  const saved = renderToStaticMarkup(restored);
  assert.match(saved, /El proceso se detuvo/);
  assert.match(saved, /api: Inicio denegado/);
  assert.doesNotMatch(saved, /custom output/);
  ui.switchLanguage("en");
  assert.match(renderToStaticMarkup(badge), /api: missing variable PORT/);
  assert.match(
    renderToStaticMarkup(timeline),
    /Readiness check 1\/3 - running unhealthy/,
  );
  assert.match(renderToStaticMarkup(history), /Starting - api/);
  assert.match(
    renderToStaticMarkup(restored),
    /api: process stopped, check logs/,
  );
  assert.match(renderToStaticMarkup(restored), /api: start denied/);
});

test("resource environments and launch variables follow the selected language", () => {
  const ui = pages();
  const selected = {
    name: "worker",
    kind: "app",
    scope: "dev",
    state: "running",
    ports: [],
    dependencies: [],
    tags: [],
    allowed: [],
    variables: {
      PORT: { source: "workspace", value: "3000" },
      SECRET: { source: "cli", value: null },
      EMPTY: { source: "inherited", value: "" },
    },
  };
  const detail = createElement(ui.ResourceDetail, {
    workspace: {
      data: { services: [selected], profiles: [] },
      scopeName: (id) => id,
    },
    selected,
    route: { view: "list" },
  });
  for (const [lang, environment, heading, hidden, source] of [
    ["en", "Environment", "Launch variables", "Hidden", "Command line"],
    [
      "es",
      "Entorno",
      "Variables de inicio",
      "Oculto",
      "L\u00ednea de comandos",
    ],
    [
      "zh",
      "\u73af\u5883",
      "\u542f\u52a8\u53d8\u91cf",
      "\u5df2\u9690\u85cf",
      "\u547d\u4ee4\u884c",
    ],
    [
      "ru",
      "\u041e\u043a\u0440\u0443\u0436\u0435\u043d\u0438\u0435",
      "\u041f\u0435\u0440\u0435\u043c\u0435\u043d\u043d\u044b\u0435 \u0437\u0430\u043f\u0443\u0441\u043a\u0430",
      "\u0421\u043a\u0440\u044b\u0442\u043e",
      "\u041a\u043e\u043c\u0430\u043d\u0434\u043d\u0430\u044f \u0441\u0442\u0440\u043e\u043a\u0430",
    ],
  ]) {
    ui.switchLanguage(lang);
    const html = renderToStaticMarkup(detail);
    for (const label of [
      environment,
      heading,
      hidden,
      source,
      "PORT",
      "3000",
      "SECRET",
      "EMPTY",
      "&quot;&quot;",
    ])
      assert.ok(html.includes(label), lang + " " + label);
  }
});

test("environment overview groups the current profile and includes unused scopes", () => {
  const { Environments } = pages();
  const data = {
    profile: "one",
    default_profile: "two",
    profiles: [
      { id: "one", name: "First" },
      { id: "two", name: "Second" },
    ],
    target: "local",
    scopes: [
      { id: "local", type: "local" },
      { id: "shared", type: "workstation" },
    ],
    services: [
      { name: "worker", kind: "app", scope: "local", control: "local" },
    ],
  };
  const html = renderToStaticMarkup(
    createElement(Environments, {
      workspace: { data, online: true, scopeName: (id) => id },
    }),
  );
  for (const text of [
    "First",
    "Second",
    "Active profile",
    "Default",
    "worker",
    "Process",
    "shared",
    "No resources in this profile",
  ])
    assert.ok(html.includes(text), text);
});

test("shared select keeps the full selected label and excludes other options", () => {
  const { Select } = pages();
  const html = renderToStaticMarkup(
    createElement(
      Select,
      { value: "shared", onChange: () => {} },
      createElement("option", { value: "" }, "Default"),
      createElement(
        "option",
        { value: "shared" },
        "Shared",
        " - ",
        "Read only",
      ),
    ),
  );
  assert.match(html, /title="Shared - Read only"/);
  assert.match(
    html,
    /class="selectValue" aria-hidden="true">Shared - Read only<\/span>/,
  );
});

test("the theme selector follows the system unless a valid override was saved", () => {
  for (const [stored, expected] of [
    [null, "system"],
    ["system", "system"],
    ["unexpected", "system"],
    ["dark", "dark"],
    ["light", "light"],
    [new Error("blocked"), "system"],
  ]) {
    const ui = pages({
      localStorage: {
        getItem(key) {
          if (stored instanceof Error) throw stored;
          return key === "ws.theme" ? stored : null;
        },
      },
    });
    const render = () =>
      renderToStaticMarkup(
        createElement(ui.ThemeProvider, null, createElement(ui.ThemeSelector)),
      );
    const html = render();
    assert.match(html, /aria-label="Theme"/);
    assert.match(html, new RegExp('value="' + expected + '" selected=""'));
    assert.equal((html.match(/<option /g) || []).length, 3);
    ui.switchLanguage("ru");
    assert.match(render(), /aria-label="\u0422\u0435\u043c\u0430"/);
  }
});

test("resource list and detail pin only manually bound values", () => {
  const { ResourceList, ResourceDetail, useFilters } = pages();
  const selected = {
    name: "worker",
    kind: "app",
    state: "running",
    ports: [],
    dependencies: [],
    tags: [],
    scope: "local",
    control: "local",
    profile_scope: "east",
    profile_control: "compose",
  };
  const workspace = {
    data: {
      services: [selected],
      profiles: [],
      scopes: [{ id: "local", name: "Local", type: "local" }],
      target: "local",
    },
    scopeName: (id) => (id === "east" ? "East cluster" : "Local"),
  };
  function List() {
    return createElement(ResourceList, {
      workspace,
      selection: useFilters(),
    });
  }
  for (const binding of [
    null,
    { scope: "local" },
    { control: "local" },
    { scope: "local", control: "local" },
  ]) {
    selected.binding = binding;
    for (const page of [
      createElement(List),
      createElement(ResourceDetail, {
        workspace,
        selected,
        route: { view: "list" },
      }),
    ]) {
      const html = renderToStaticMarkup(page);
      assert.equal(
        html.includes(
          'title="Environment - Manual binding\nFrom profile - East cluster"',
        ),
        Boolean(binding?.scope),
      );
      assert.equal(
        html.includes(
          'title="Control - Manual binding\nFrom profile - Compose"',
        ),
        Boolean(binding?.control),
      );
      assert.equal(
        html.includes('aria-label="Environment - Manual binding"'),
        Boolean(binding?.scope),
      );
      assert.equal(
        html.includes('aria-label="Control - Manual binding"'),
        Boolean(binding?.control),
      );
    }
  }
});

test("the environment form separates the saved scope, current scope and profile default", () => {
  const { Bindings, Drawer } = pages();
  const data = {
    scopes: [
      { id: "local", name: "Local", type: "local" },
      { id: "shared", name: "Shared", type: "workstation", read_only: true },
    ],
  };
  const render = (row) =>
    renderToStaticMarkup(
      createElement(
        Drawer,
        { title: "Service" },
        createElement(Bindings, {
          data,
          row: { profile_scope: "local", profile_control: "local", ...row },
        }),
      ),
    );
  const html = render({ scope: "local", controls: ["local"] });
  assert.doesNotMatch(html, /aria-label="(Language|Theme)"/);
  assert.match(html, /aria-label="Environment"/);
  assert.doesNotMatch(html, /type="radio"/);
  assert.match(
    html,
    /<option value="" selected="">Use profile - Local<\/option>/,
  );
  assert.match(
    html,
    /<option value="" selected="">Use profile - Process<\/option>/,
  );
  const manual = render({
    scope: "shared",
    binding: { scope: "shared", control: "compose" },
    controls: ["compose"],
  });
  assert.match(manual, />Use profile - Local<\/option>/);
  assert.match(manual, />Use profile - API<\/option>/);
  assert.match(
    html,
    />Local - Current<\/option>.*>Shared - Read only<\/option>/,
  );
  assert.match(html, /aria-label="Control"/);
  assert.match(
    render({ scope: "shared", binding: { scope: "shared" } }),
    /value="shared" selected="">Shared - Read only - Current/,
  );
});

test("the compact section picker allows returning to the current section from a detail", () => {
  const { PageMenu } = pages();
  const html = renderToStaticMarkup(
    createElement(PageMenu, { view: "map", resource: "api" }),
  );
  assert.match(html, /aria-label="Sections"/);
  assert.match(html, /selected="">Sections<\/option>/);
  for (const id of ["list", "map", "environments", "admin"])
    assert.ok(html.includes('value="' + id + '"'));
});
