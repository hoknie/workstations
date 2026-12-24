# Configure a workspace

Run `ws check` to see the active file and validate it offline.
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

If `ws check` warns about an outdated editor schema, run `ws init --schema`
with the same `-c PATH` or `--global` when appropriate. It adds or updates the
link for the installed release, preserving other YAML and skipping dotenv setup.
The release tag is independent of `version: 1`.

### JetBrains completion for YAML includes

Run `ws init --auto-complete=jetbrains` in the workspace directory. This also
works with `--global` or an existing `-c PATH`. It skips dotenv setup and uses
a local schema even when combined with `--schema`. Plain `ws init` stays unchanged.

The binary bundles `workspace.schema.json`, `schemas/sync_includes.rb` and
`.idea/watcherTasks.xml`. Setup works offline and refuses to overwrite differing
files. Open the workspace directory as a trusted JetBrains project with File
Watchers enabled and Ruby installed at `/usr/bin/ruby`.

The editor accepts `!include` wherever the schema allows an object, including
nested fields, map entries and array items. A new object with no required
fields starts as `{}` so the YAML loader reads an object instead of null.
For example, `tags: !include ./tags.yaml` creates an empty tags mapping.

On YAML saves, the watcher follows `!include` from the workspace file. For example,
add `api: !include ./parts/api.yaml` under `services`. The watcher creates the file
with a schema directive and starter fields. Complete the required values before
running `ws check`. It also updates included files and removes unused generated
schemas. To synchronize manually, run `ruby schemas/sync_includes.rb`.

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
trusted YAML. Run `ws check` and reload with `ws ui restart`.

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
Run `ws check`, then `ws up api`. Workstation starts the database first.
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

Use `ws -p backend status` for one command or `ws profile backend` to remember
the selection. The saved selection takes precedence over `default_profile`.
With neither set, base settings apply. Run `ws profile` to clear the selection.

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

`endpoint_vars` selects non-sensitive substitution keys for endpoints, links
and the workspace name. It defaults to `public`. Keep credentials out of
root `env.vars` and published URLs. To use a dependency on another machine,
see [snapshot sharing](sharing.md).
