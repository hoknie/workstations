# Workstation CLI

Run `ws` (also `ws status` or `ws ps`) to see the profile, resource IDs,
state, health, ports and controls. Use `ws ps --format=json` or `ws status --format=yaml`
for scripts.

## Initialize a workspace

Run `ws init` in your project or `ws init --global` for a personal default.
[Add a service](../getting-started/first-service.md), then run `ws check`.
See [configuration](../configuration/README.md) for file selection and editor setup.

## Control the dashboard

| Command | Result |
| --- | --- |
| `ws ui` | Start in the background or recover the private URL. |
| `ws ui restart` | Reload the binary and YAML, or start the panel if stopped. |
| `ws ui stop` | Close only the dashboard. Managed services keep running. |
| `ws ui cancel` | [Cancel the active operation](dashboard.md#cancel-or-reconnect). |
| `ws ui --foreground` | Stay attached for a supervisor. |

Restart checks the configuration first and refuses to interrupt an active
operation. Repeat any launch options such as `-c PATH`, `-p PROFILE` or `--port`.
Open the full printed URL and keep it private. Restart affected services
separately to apply new launch settings.

The panel listens on loopback. `--port` overrides `ui.port` (default 7310).
Use `--port 0` for a free port. To bookmark the full URL across restarts,
set an explicit nonzero `ui.port` in YAML.

On a trusted single-user machine, run `ws ui restart --no-key` to open the
loopback URL without a key. Set `ui.require_key: false` for future launches.
**Any local user can then run commands and reveal secrets.** Restore `true`
and restart without the flag to require the private link again.

## Run and stop resources

| Command | Result |
| --- | --- |
| `ws up api` | Start dependencies first, then the API. |
| `ws logs [resource] [--tail N] [--follow] [--no-follow]` | Print 50 lines per stream and exit by default. Explicit `--tail N` prints N lines and follows until Ctrl+C. Use `--tail 0` for new lines only, `-f` to follow with 50 lines, or `--tail N --no-follow` for a snapshot. [Stream logs](dashboard.md#read-the-logs) in the browser. |
| `ws action api version` | Run the configured action. |
| `ws restart api` | Stop and start the API. |
| `ws stop api i:db` | Stop the API before its database. Other running consumers can block the stop. |
| `ws up` / `ws down` | Start eligible resources or stop the managed stack in reverse order. |

Use `i:` for infrastructure IDs. Include IDs with `stop` and `restart` to limit
their scope. Stopping Compose services keeps containers and volumes.

## Choose where things run

- `ws -p backend status` previews a profile for one command. `ws profile backend`
  saves it. `ws profile` clears the selection. Neither moves running processes.
- Stop a resource before changing its binding. `ws bind api --scope local --control local`
  replaces both overrides for this profile. `ws bind api` clears them.
- Repeat `--set KEY=VALUE` for one invocation. Keep secrets out of shell history.

## Use JSON in scripts

`--json` works with `status`, `ps`, `bind` and [`admin`](../configuration/sharing.md).
Check health explicitly. A successful query alone does not imply readiness.

```sh
ws --example -p backend status --json |
  jq -r '.services[] | select(.name == "orders") | .dependencies[]'
```
