const vscode = require('vscode');
const cli = 'ws';
const config = 'workspace.yaml';
const { execFile } = require('node:child_process');

// YAML block mappings, sequence entries and standalone tagged scalars.
const include = /^\s*(?:-\s+)?(?:[^#\s][^#]*?:\s+)?!include\s+(?:"([^"]+)"|'([^']+)'|(.+?))\s*(?:\s+#.*)?$/;

function links(document) {
  const result = [];
  for (let line = 0; line < document.lineCount; line++) {
    const text = document.lineAt(line).text;
    const match = include.exec(text);
    if (!match) continue;
    const file = match[1] || match[2] || match[3];
    if (!/\.ya?ml$/i.test(file)) continue;
    const start = text.indexOf(file, text.indexOf('!include') + 8);
    const range = new vscode.Range(line, start, line, start + file.length);
    const target = vscode.Uri.joinPath(document.uri, '..', file);
    result.push(new vscode.DocumentLink(range, target));
  }
  return result;
}

exports.activate = async function (context) {
  const { workspace, languages, window } = vscode;
  const folder = workspace.getWorkspaceFolder(context.extensionUri);
  if (!workspace.isTrusted || !folder) return;
  const root = folder.uri.fsPath;
  const selector = { pattern: new vscode.RelativePattern(folder, '**/*.{yaml,yml}') };
  const inside = doc => workspace.getWorkspaceFolder(doc.uri)?.uri.toString() === folder.uri.toString();

  let running = false;
  let pending = false;
  function sync() {
    if (running) {
      pending = true;
      return;
    }
    running = true;
    execFile(cli, ['sync', '-c', config], { cwd: root }, (error, _, stderr) => {
      running = false;
      if (error) window.showErrorMessage('Workstations: ' + (stderr.trim() || error.message));
      if (pending) {
        pending = false;
        sync();
      }
    });
  }

  context.subscriptions.push(
    languages.registerDocumentLinkProvider(selector, { provideDocumentLinks: links }),
    languages.registerDefinitionProvider(selector, {
      provideDefinition(document, position) {
        const link = links(document).find(item => item.range.contains(position));
        if (link) return new vscode.Location(link.target, new vscode.Position(0, 0));
      }
    }),
    workspace.onDidSaveTextDocument(doc => {
      if (inside(doc) && /\.ya?ml$/i.test(doc.uri.path)) sync();
    })
  );

  // Preserve other custom tags and JSONC comments in existing workspace settings.
  const yaml = workspace.getConfiguration('yaml', folder.uri);
  const tags = yaml.get('customTags', []);
  if (!tags.some(tag => /^!include(?:\s|$)/.test(tag))) {
    await yaml.update('customTags', [...tags, '!include scalar'], vscode.ConfigurationTarget.Workspace);
  }
  sync();
};
