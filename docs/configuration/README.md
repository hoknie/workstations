# Configure a workspace

Start with the [working HTTP service](../getting-started/first-service.md).
The [annotated example](../../config/config.example.yaml) shows all control
types, permissions, hooks and remote scopes. The [JSON Schema](../../assets/workspace.schema.json)
lists valid fields. Run `ws check` after each configuration change.

For editor completion, the YAML files in `config/` use the following first line.

```yaml
# yaml-language-server: $schema=../assets/workspace.schema.json
```

The path is relative to the YAML file. Adjust it if you copy the configuration
elsewhere. The CLI validates against the schema embedded in the binary.

## Find the active file

An explicit `-c PATH` takes priority. Otherwise Workstation checks the current
directory in this order.

1. `workspace.yaml`
2. `config/config.yaml`
3. `config/workspace.yaml`

If nothing matches, the read-only example opens. The name
`config.example.yaml` also selects preview mode. Use `workspace.yaml` for
your editable configuration. Paths start at the YAML directory. A control's
`workspace` sets its working directory for relative files and commands.

Keep team defaults in YAML. A sibling such as `workspace.local.yaml` overrides
them for one machine. Maps merge recursively and lists are replaced as a
whole. Each file can use YAML anchors and `<<`. Exclude local overrides,
dotenv files and the generated `var/ws/` directory from version control.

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

`ws init` fills missing or empty generated keys and keeps existing secrets.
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
