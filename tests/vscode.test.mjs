import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";
import vm from "node:vm";

test("VS Code watches YAML changes in the trusted folder and keeps user exclusions", async () => {
  const extension = {};
  const folder = { uri: { fsPath: "/demo" } };
  const events = {};
  const on = (key) => (fn) => {
    events[key] = fn;
  };
  const settings = {};
  const calls = [];
  let timer;
  const workspace = {
    isTrusted: true,
    workspaceFolders: [folder],
    getWorkspaceFolder: () => folder,
    onDidSaveTextDocument: on("save"),
    onDidRenameFiles: on("rename"),
    createFileSystemWatcher(pattern) {
      assert.equal(pattern.pattern, "**/*.{yaml,yml}");
      return {
        onDidCreate: on("create"),
        onDidChange: on("change"),
        onDidDelete: on("delete"),
      };
    },
    getConfiguration: (section) => ({
      inspect: () => ({ workspaceValue: { private: true } }),
      get: () => ["!other"],
      update: (key, value) => {
        settings[section + "." + key] = value;
      },
    }),
  };
  const vscode = {
    workspace,
    ConfigurationTarget: { Workspace: 1, WorkspaceFolder: 2 },
    RelativePattern: class {
      constructor(_, pattern) {
        this.pattern = pattern;
      }
    },
    languages: {
      registerDefinitionProvider() {},
      registerDocumentLinkProvider() {},
    },
  };
  vm.runInNewContext(
    readFileSync(
      new URL("../assets/vscode/extension.js", import.meta.url),
      "utf8",
    ),
    {
      exports: extension,
      require: (name) =>
        name === "vscode"
          ? vscode
          : {
              execFile(cli, args, opts, done) {
                assert.equal(cli, "ws");
                assert.equal(opts.cwd, "/demo");
                assert.deepEqual([...args], ["config", "sync", "-c", "workspace.yaml"]);
                calls.push(done);
              },
            },
      clearTimeout() {
        timer = null;
      },
      setTimeout(fn) {
        timer = fn;
      },
    },
  );
  await extension.activate({ subscriptions: [] });
  for (const key of ["files.exclude", "search.exclude"]) {
    assert.deepEqual({ ...settings[key] }, { private: true, ".schemas": true });
  }
  assert.deepEqual(
    [...settings["yaml.customTags"]],
    ["!other", "!include scalar"],
  );
  const uri = { fsPath: "/demo/apps/a.yml", path: "/demo/apps/a.yml" };
  events.create(uri);
  timer();
  assert.equal(calls.length, 1);
  calls[0]();
  assert.equal(calls.length, 2);
  calls[1]();
  events.rename({ files: [{ oldUri: uri, newUri: uri }] });
  timer();
  assert.equal(calls.length, 3);
  calls[2]();
  events.delete(uri);
  timer();
  assert.equal(calls.length, 4);
});
