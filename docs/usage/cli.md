# Workstation CLI

Run `ws` for help. Use `ws status` or `ws ps` to see the profile, resource IDs,
state, health, ports and controls. Use `ws ps --format=json` or `ws status --format=yaml`
for scripts.

## Initialize a workspace

Run `ws init` in your project or `ws init --global` for a personal default.
[Add a service](../getting-started/first-service.md), then run `ws config check`.
See [configuration](../configuration/README.md) for file selection and editor setup.

If validation fails, open the reported file at the indicated line. For example,
`api.yaml:4: /services/api/links: expected array, got object` means the `links` field
under `services.api` needs a list of resource IDs. Put web addresses in
`urls`. Paths refer to the configuration after includes and local overrides
are merged. List indices start at zero. For missing includes, the location
points to the `!include` directive. For missing fields, check the parent map.

## Inspect the configuration

Run `ws config render` to print the merged YAML or `ws config render --format=json`
for scripts. This expands includes, YAML merges and local overrides. It preserves
variable references and shows all profiles. **The output can contain secrets
written directly in YAML.** Keep it out of shared logs.

After [setting up editor completion](../configuration/README.md#editor-completion-for-yaml-includes),
run `ws config sync` to update schemas after changing includes.

## Control the dashboard

| Command | Result |
| --- | --- |
| `ws ui` | Show dashboard commands. |
| `ws ui process start` | Start in the background and open the dashboard. |
| `ws ui browser pair` | Print a single-use code for another browser. |
| `ws ui process status` | Check whether the panel is running without revealing its private URL. |
| `ws ui process restart` | Reload the binary and YAML, or start the panel if stopped. |
| `ws ui process stop` | Close only the dashboard. Managed services keep running. |
| `ws ui cancel` | [Cancel the active operation](dashboard.md#cancel-or-reconnect). |
| `ws ui process start --foreground` | Stay attached for a supervisor. |

Restart checks the configuration first and refuses to interrupt an active
operation. Repeat any launch options such as `-c PATH`, `-p PROFILE` or `--port`.
Restart affected services separately to apply new launch settings.

For both `ws ui process start` and personal `ws portal process start`, set `WS_NO_OPEN=1` to skip opening
a browser. This prints a private link, as does redirecting stdout. Keep that
link secret. Opening it grants access for that session without pairing.

The panel listens on loopback. `--port` overrides `ui.port` (default 7310).
Use `--port 0` for a free port. Browser trust is specific to the workspace and
port. Keep the same port to reuse a bookmark.

On a trusted single-user machine, run `ws ui process restart --no-key` to open the
loopback URL without a key. Set `ui.require_key: false` for future launches.
**Any local user can then run commands and reveal secrets.** Restore `true`
and restart without the flag to require a trusted browser or private link again.

## Supervise a local server

Run `ws ui daemon enable` to enable crash recovery on the next start.
Use `ws ui daemon restart` to switch a running dashboard to supervision.
`ws ui daemon status` shows the manager, running state and log path.

Run `ws portal daemon enable` and then `ws portal daemon start` from any
directory. Portal can start with an empty catalog and no YAML files.
For Portal commands, `-c` selects Portal settings. Supply the workspace file
when you [register a local project](../portal/README.md).

Stopping the server keeps the setting. To return to standalone mode, stop the daemon
before disabling it.

## Run and stop resources

| Command | Result |
| --- | --- |
| `ws up api` | Start dependencies first, then the API. |
| `ws up --no-deps api worker` | Start only the listed resources in dependency order. |
| `ws logs api` | Print 50 lines per stream and exit by default. Explicit `--tail N` prints N lines and follows until Ctrl+C. Use `ws logs api --tail 0` for new lines only, `ws logs api -f` to follow with 50 lines, or `ws logs api --tail 100 --no-follow` for a snapshot. [Stream logs](dashboard.md#read-the-logs) in the browser. |
| `ws action api version` | Run the configured action. |
| `ws restart api` | Stop and start the API. |
| `ws restart --no-deps api worker` | Restart only the listed resources, skipping dependencies outside the selection. |
| `ws stop api i:db` | Stop the API before its database. Other running consumers can block the stop. |
| `ws up` / `ws down` | Start eligible resources or stop the managed stack in reverse order. |

Use `i:` for infrastructure IDs. Include IDs with `stop` and `restart` to limit
their scope. Stopping Compose services keeps containers and volumes.

## Choose where things run

Run `ws profile list` to see available profiles and `ws profile current` to
print the active selection. Use `ws -p backend status` for a one-time preview.
`ws profile use backend` remembers the selection. `ws profile reset` restores
the YAML default. Both leave running resources alone.

**`ws profile switch backend` stops the current stack** before saving the
selection and starting the destination. A failed stop leaves the previous
profile selected. A failed start leaves the destination selected for inspection.

Use `ws binding list` for manual overrides and `ws binding show api` for
effective placement. Stop the resource before changing its binding.
`ws binding set api --scope local --control local` replaces both overrides
in the selected profile. Omitted fields revert to profile settings.
`ws binding reset api` clears both overrides.

Repeat `--set KEY=VALUE` for one invocation. Keep secrets out of shell history.

## Manage remote access

Run `ws server status` to check publication and `ws server token list` to
review grants. See [sharing](../configuration/sharing.md) before enabling access.

## Use JSON in scripts

`--json` works with `status`, `ps`, `profile`, `binding`, `server` and `ui process status`.
Check health explicitly. A successful query alone does not imply readiness.

```sh
ws --example -p backend status --json |
  jq -r '.services[] | select(.name == "orders") | .dependencies[]'
```
