const assert = require('node:assert/strict');
const test = require('node:test');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function host(trusted) {
  const state = { jobs: [], subscriptions: [] };
  const root = '/work/project with spaces';
  const uri = { fsPath: root, path: root, toString: () => root };
  const vscode = {
    workspace: {
      isTrusted: trusted,
      workspaceFolders: [{ uri }],
      createFileSystemWatcher: () => ({ onDidCreate() {}, onDidChange() {}, onDidDelete() {} }),
      onDidRenameFiles() {},
      getWorkspaceFolder: file => file.path.startsWith(root + '/') ? { uri } : undefined,
      onDidSaveTextDocument: save => { state.save = save; },
      getConfiguration: () => ({
        inspect: () => ({ workspaceValue: { '.schemas': true } }),
        get: () => ['!keep'],
        update: (key, tags, scope) => {
          assert.equal(key, 'customTags');
          assert.equal(scope, 'workspace');
          state.tags = [...tags];
        }
      })
    },
    window: { showErrorMessage: assert.fail },
    languages: {
      registerDocumentLinkProvider: (_, provider) => { state.links = provider.provideDocumentLinks; },
      registerDefinitionProvider: (_, provider) => { state.definition = provider.provideDefinition; }
    },
    ConfigurationTarget: { Workspace: 'workspace' },
    Uri: { joinPath: (uri, ...parts) => path.posix.join(uri.path, ...parts) },
    RelativePattern: class {},
    Position: class {},
    Location: class { constructor(target) { this.uri = target; } },
    DocumentLink: class { constructor(range, target) { Object.assign(this, { range, target }); } },
    Range: class {
      constructor(line, from, _, to) { Object.assign(this, { line, from, to }); }
      contains(pos) { return pos.line === this.line && pos.character >= this.from && pos.character <= this.to; }
    }
  };
  const api = {};
  const mocks = {
    vscode,
    'node:path': path.posix,
    'node:child_process': { execFile: (...args) => state.jobs.push(args) }
  };
  const script = fs.readFileSync(path.join(__dirname, '../assets/vscode/extension.js'), 'utf8');
  vm.runInNewContext(script, {
    setTimeout(callback) { state.flush = callback; },
    clearTimeout() { state.flush = undefined; },
    exports: api, require: name => mocks[name] });
  state.extensionUri = { path: root + '/.vscode/extensions/workstations-includes' };
  state.activate = () => api.activate(state);
  return state;
}

test('untrusted folders cannot run the synchronizer', async () => {
  const h = host(false);
  await h.activate();
  assert.equal(h.jobs.length, 0);
  assert.equal(h.subscriptions.length, 0);
});

test('relative YAML links, definitions, tag merging and serialized saves', async () => {
  const h = host(true);
  await h.activate();
  assert.deepEqual(h.tags, ['!keep', '!include scalar']);
  const lines = [
    'api: !include "./user service.yml" # service',
    "  tags: !include '../tags.yaml'",
    '# ignored: !include ./unused.yaml',
    '  - !include ./component.yaml',
    'name: "!include example.yaml"'
  ];
  const root = '/work/project with spaces';
  const doc = {
    uri: { path: root + '/parts/list.yml' },
    lineCount: lines.length, lineAt: i => ({ text: lines[i] })
  };
  const links = h.links(doc);
  assert.deepEqual(Array.from(links, link => link.target), [
    root + '/parts/user service.yml', root + '/tags.yaml', root + '/parts/component.yaml'
  ]);
  assert.equal(h.definition(doc, { line: 0, character: 20 }).uri, links[0].target);
  assert.equal(h.definition(doc, { line: 0, character: 1 }), undefined);
  h.save({ uri: { path: '/other/settings.yaml' } });
  h.save({ uri: { path: root + '/notes.txt' } });
  assert.equal(h.jobs.length, 1);
  const [bin, args, options, finish] = h.jobs[0];
  assert.equal(bin, 'ws');
  assert.equal(options.cwd, root);
  assert.deepEqual([...args], ['config', 'sync', '-c', 'workspace.yaml']);
  finish(null, '', '');
  assert.equal(h.jobs.length, 1);
  h.save(doc);
  h.save(doc);
  h.save(doc);
  h.flush();
  assert.equal(h.jobs.length, 2);
  h.save(doc);
  h.flush();
  h.jobs[1][3](null, '', '');
  assert.equal(h.jobs.length, 3);
});
