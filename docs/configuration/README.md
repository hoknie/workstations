# Configure a workspace

Run `ws config check` to see the active file and validate it offline.
Start with [one service](../getting-started/first-service.md). See the
[annotated example](../../config/config.example.yaml) and
[schema](../../assets/workspace.schema.json) for fields.

## Find the active file

Workstation uses `-c PATH`, then `./workspace.yaml`, then
`~/.config/workstation/workspace.yaml`. An explicit path must exist.
An invalid file stops discovery. `--example` and `config.example.yaml` select read-only preview.

`ws init` creates a local file even if a home default exists. `ws init --global`
targets the home file. Both preserve existing YAML and can fill missing values
from `env.template`. For a custom file use `ws -c PATH init`.

If `ws config check` warns about an outdated editor schema, run `ws init --schema`
with the same `-c PATH` or `--global` when appropriate. It adds or updates the
link for the installed release, preserving other YAML and skipping dotenv setup.
The release tag is independent of `version: 1`.

### Editor completion for YAML includes

Choose one or both integrations in the directory containing the workspace:

- `ws init --auto-complete=jetbrains` adds **Workstations schema watch** to
  **Settings > Tools > Startup Tasks**. Enable the Shell Script plugin and
  reopen the trusted project. The task runs `ws config sync --watch` until stopped
  or the project closes. The optional File Watchers save hook still works.
- `ws init --auto-complete=vscode` bundles the local **Workstations YAML Includes**
  extension under `.vscode/extensions`. Open this folder in VS Code 1.89 or newer,
  trust it and install **YAML** by Red Hat and **Workstations YAML Includes** from
  Extensions > Workspace Recommendations. Use Ctrl+click
  (Cmd+click on macOS) or F12 on the include path to open the target file.

Installation supports `--global` and an existing `-c PATH`. Both integrations use
the same local `.schemas/workspace.schema.json`. Adding, renaming or deleting
a YAML file under a wildcard updates the schema links automatically. Deleting
the last match removes unused schemas. An empty wildcard still fails `ws config check`.

Both installers add `/.schemas/` to `.gitignore`. JetBrains excludes the folder
from project indexing. VS Code hides it from Explorer and search. These rules
leave schema links readable and do not untrack previously committed files.

The CLI
skips dotenv setup and prefers the local schema even with `--schema`. Plain
`ws init` stays unchanged. Installed files with conflicting content are preserved.
VS Code keeps existing settings and recommendations. On activation the local
extension adds missing exclusions and the `!include` scalar tag to workspace settings.

In JetBrains projects the watcher adds an empty YAML merge (`<<: {}`) to
included mappings that would otherwise look like Docker Compose, such as a
tags file containing only `services`. Workstations expands the merge without
adding a field. Standard Compose filenames and global IDE settings are untouched.

The editor accepts `!include` wherever the schema allows an object or array, including
nested fields, map entries and array items. A new object with no required
fields starts as `{}` so the YAML loader reads an object instead of null.
For example, `tags: !include ./tags.yaml` creates an empty tags mapping.

On YAML saves, the watcher follows `!include` from the workspace file. For example,
add `api: !include ./parts/api.yaml` under `services`. The watcher creates the file
with a schema directive and starter fields. Complete the required values before
running `ws config check`. It also updates included files and removes unused generated
schemas. Schema names follow the YAML key path, so the example uses
`services.api.schema.json` regardless of the included filename. Re-run
`ws init` with the same `--auto-complete` option to upgrade the previous generator.
It migrates active include directives and keeps old schemas still referenced
by detached YAML files. To synchronize manually, run `ws config sync`.

Relative paths start at the YAML directory. A control's `workspace` sets its
working directory. Machine overrides in `workspace.local.yaml` merge maps
and replace lists. Keep overrides, dotenv files and `var/ws/` out of Git.

## Split a workspace

Use `scopes: !include ./parts/scopes.yaml` in `workspace.yaml`. Inside
`parts/scopes.yaml`, write the value of `scopes` directly:

```yaml
default: local
registry: !include ./registry.yaml
```

This loads `parts/registry.yaml`. Only include paths follow the containing
file. Runtime paths still use the main workspace directory. Both workspace
files expand independently before overrides and validation. Include only
trusted YAML. Run `ws config check` and reload with `ws ui process restart`.

To load one resource per file, replace the individual entries in the main file:

```yaml
services: !include ./config/conf.d/services/*.yaml
infrastructure: !include ./config/conf.d/infrastructure/*.yaml
```

Each file contains one resource directly. For example, `api.v2.yaml` becomes
the key `api.v2`. The loader reads regular files in key order, skips symlinks
and subdirectories, and reports an error if nothing matches. Use `*.yml` for
the shorter extension. Keep shared fragments outside these directories.
Run `ws config sync` to generate editor schemas for matching files and `ws config check`
to validate the expanded workspace, including fields inherited via `<<`.

## Groups and links

Declare shared groups under `tags.groups` and assign their keys in the
`tags` array of any service or infrastructure resource. Shared definitions
take precedence over `tags.services` and `tags.infrastructure` for the same key.
A group without matching resources appears disabled with a count of zero.
Assign the group key (for example, `billing` or `billing:api`) to enable it.
Quote colors so YAML reads the hex value as a string.

```yaml
tags:
  groups:
    billing: {name: Billing, color: "#7C3AED"}
```

Selecting multiple groups or tags shows their union. Search,
status and environment narrow the result. Expand Services or Infrastructure
to select the entire section or filter by its tags.

Use `dependencies: ["i:db"]` for launch requirements. The dashboard warns
before stopping a dependency in use. Force stop leaves its consumers running.
Use `links: ["i:queue", api]` for informational connections. They appear
as dashed lines and have no effect on startup or shutdown.

For a web link use `urls: https://example.org`. To migrate an old labeled
`links` mapping, move its URL values into a list under `urls` in display order.

```yaml
urls:
  - https://example.org/docs
  - https://example.org/monitoring
```

## Add a Compose dependency

Suppose your `compose.yaml` already defines a service called `postgres`.
Add the following top-level section to the first-service workspace.

```yaml
infrastructure:
  db:
    name: PostgreSQL
    tags: [database]
    control:
      compose:
        file: compose.yaml
        services: [postgres]
        read_only: false
```

Add `dependencies: [i:db]` under `services.api`, alongside `control`.
Run `ws config check`, then `ws up api`. Workstation starts the database first.
Use `ws logs i:db` to inspect it. Starting a container does not guarantee
database readiness. Configure a health check and `wait_healthy: true` on
its control when the application needs a ready database.

- Compose uses `--no-deps` by default. Set `include_dependencies: true` on
  the Compose control for dependencies managed by Compose itself.
- `read_only` defaults to true. Allow changes on both the scope and control.
  A restriction at either level wins. A permissions map denies omitted operations.
- `autostart: false` excludes a resource from bulk startup. You can still start
  it explicitly. Use `when_env` to make a dependency conditional.
- `hooks.before_start` prepares the resource. With `wait_healthy: true`,
  `after_start` runs after readiness. Review all hooks and actions as shell code.

## Choose a profile or override one resource

For example, add these top-level settings to run the same app with a
different log level.

```yaml
default_profile: backend
profiles:
  backend:
    scope: local
    env:
      vars: {LOG_LEVEL: debug}
```

Use `ws -p backend status` for one command or `ws profile use backend` to remember
the selection. The saved selection takes precedence over `default_profile`.
With neither set, base settings apply. Run `ws profile reset` to clear the selection.

A manual binding takes priority over profile overrides, the profile scope
and workspace defaults. Click the environment on a resource to change it,
or use [the CLI](../usage/cli.md#choose-where-things-run). Bindings are saved
per profile. In the dashboard, **Stop and start** switches the running stack.
**Without restart** changes the selection and leaves existing processes alone.

## Control which values appear

Add an `env` section at the top level. This example assumes an existing
`.env.example` file beside the YAML.

```yaml
env:
  file: .env
  template: .env.example
  generate: [DB_PASSWORD]
  public: [HTTP_PORT, LOG_LEVEL]
  private: [DB_PASSWORD]
  endpoint_vars: [HTTP_PORT]
```

For this local workspace, `ws init` fills missing or empty generated keys
and keeps existing secrets. Use `ws init --global` for the home workspace.
Use `env.inherit` on a control to pass named dotenv values to the child
process. Use `env.vars` for explicit settings. In descending priority,
overrides come from `--set KEY=VALUE`, root variables, profile variables,
control variables, root dotenv, control dotenv and the manager environment.

| Local panel setting | Values displayed when you expand Launch variables |
| --- | --- |
| Neither list | All declared launch values |
| Only `private` | Everything except those names |
| Only `public` | Listed names only |
| Both lists | Names in `public` except those in `private` |
| `public: []` | All values masked |

Use exact names. Include aliases and URLs that contain credentials.
Anyone with the local dashboard session can reveal a masked value for
30 seconds. [Copy .env](../usage/dashboard.md#inspect-launch-variables)
always skips masked entries. Peer snapshots exclude launch variables.

`endpoint_vars` selects non-sensitive substitution keys for endpoints, URLs
and the workspace name. It defaults to `public`. Keep credentials out of
root `env.vars` and published URLs. To use a dependency on another machine,
see [snapshot sharing](sharing.md).
