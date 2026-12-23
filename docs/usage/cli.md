# Workstation CLI

| I want to... | Start here |
| --- | --- |
| Try commands without starting services | [Explore the built-in example](#explore-the-built-in-example) |
| Check which YAML file and profile are active | [Inspect before starting](#inspect-before-starting) |
| Start an API, check its response and read logs | [Run and stop resources](#run-and-stop-resources) |
| Start an app with a database | [Work with dependencies](#work-with-dependencies) |
| Change a port for one run | [Override a launch value](#override-a-launch-value) |
| Use a profile or pin a single resource | [Choose where things run](#choose-where-things-run) |
| Check readiness from a script | [Use JSON in scripts](#use-json-in-scripts) |
| Recover a dashboard link or cancel a launch | [Control the dashboard](#control-the-dashboard) |

Examples use the [installed](../getting-started/install.md) `ws` command.
In a [development checkout](../development.md#first-build), use `./ws`
from the repository root. Run `ws --help` to list commands or
`ws bind --help` for the options of one command.

## Explore the built-in example

These commands work from any directory. The example resolves the resource
graph without starting processes, probing endpoints or connecting to SSH hosts.

```sh
ws --example check
ws --example -p backend ps
ws --example -p frontend ps
```

Compare the `catalog` row. In `backend` it uses `local / local`. In
`frontend` it uses `workstation / api`, so another workstation supplies its
status. The `preview` state means the CLI has not checked the actual service.

Read **SCOPE / CONTROL** from left to right. The scope selects the environment.
The control tells you how Workstation manages the resource. For example,
`i:kafka` in the backend profile uses Compose **via SSH** even though the scope
is local. The names in brackets are Compose services. Use the resource ID
`i:kafka` in CLI commands.

## Inspect before starting

Run these commands in a trusted workspace. YAML hooks and actions can execute
shell commands with your permissions.

```sh
ws check
ws status
```

Check the path in the first line of `ws check`. If it reports
`config/config.example.yaml`, you are in preview mode. Check the
[file discovery order](../configuration/README.md#find-the-active-file)
or pass the path explicitly on every command.

```sh
ws -c ./config/config.yaml check
ws -c ./config/config.yaml status
```

`ws check` validates the configuration and dependencies. `ws status` inspects
resources and shows the selected scope and profile above the table. Both
`ws` and `ws ps` are shortcuts for `ws status`.

Use `ws --mode production check` to validate the selected controls under
production restrictions. The default mode is `development`. A mode restricts
which controls are available. It does not select a deployment target.

If the workspace defines an environment template or generated values,
run `ws init` before the first start. It fills missing values and preserves
existing secrets. Keep the resulting environment file out of Git.

## Run and stop resources

Start with the [Hello API workspace](../getting-started/first-service.md#1-create-a-workspace).
The YAML key is `api`, the display name is **Hello API**, and the HTTP server
listens on port 8090. Run the following from the directory containing
`workspace.yaml`.

```sh
ws up api
ws ps
curl -fsS http://127.0.0.1:8090
ws logs api
```

Expect `running` and `healthy` in the API row, `hello` from curl and `Ready`
in the logs. `ws logs` prints up to 100 recent lines and exits. For live
updates, open [Logs in the dashboard](dashboard.md#read-the-logs).
This example waits for the HTTP health check during startup. Other
workspaces may return from `up` before the service is ready.

```sh
ws restart api
ws stop api
ws status
ws action api version
```

After `stop`, the API should be `stopped`. The last command still prints the
Node.js version. The configured `version` action runs a standalone command
without starting the API or its dependencies. Use the action ID from the
selected control's YAML. An action mapped to a built-in operation such as
`restart` follows that operation's lifecycle instead.

### Work with dependencies

After [adding the Compose database](../configuration/README.md#add-a-compose-dependency),
use `i:db` to address the infrastructure resource. The underlying Compose
service in that example is called `postgres`.

```sh
ws check
ws up api
ws logs i:db
ws stop api
ws ps
ws stop i:db
```

Starting `api` brings up its dependencies first. Stopping only `api` leaves
the database available. If both should stop, use `ws stop api i:db` in one
command. Workstation stops consumers first and refuses to stop a dependency
still needed by another running local resource.

| Scope of the change | Command | Effect |
| --- | --- | --- |
| One dependency | `ws up i:db` | Start the database without starting its consumers. |
| Several resources | `ws up api worker` | Start both IDs and their dependencies in graph order, if both IDs exist. |
| Selected stack | `ws up` | Start eligible resources. Explicitly requested resources and required dependencies can still start with `autostart: false`. |
| Selected stack | `ws down` | Stop managed resources in reverse dependency order. Compose containers and volumes remain in place. |

Check the active profile before running a bulk command. In particular,
`ws stop` and `ws restart` without IDs can affect multiple resources.

## Override a launch value

Use the [repository sample](../../config/config.yaml) for this example.
Unlike the Hello API above, this sample uses `HTTP_PORT` in the launch
command, health check and endpoint. Run from the checkout with a free
port and the sample API stopped.

```sh
./ws -c config/config.yaml init
./ws -c config/config.yaml --set HTTP_PORT=8123 up api
./ws -c config/config.yaml --set HTTP_PORT=8123 status
curl -fsS http://127.0.0.1:8123
./ws -c config/config.yaml --set HTTP_PORT=8123 stop api
```

Expect `{"status":"ok"}`. Each `--set KEY=VALUE` applies to one invocation.
Repeat the flag when inspecting or stopping that run so the configuration
still points to the same port. To supply multiple values, repeat `--set`.
Keep secrets out of command arguments and shell history. See
[environment precedence](../configuration/README.md#control-which-values-appear).

## Choose where things run

The same repository sample has an `alternate` profile on port 8091.
Compare a one-time override with the saved selection.

```sh
./ws -c config/config.yaml -p alternate status
./ws -c config/config.yaml status
```

The first command inspects `alternate`. The second uses the saved profile
or YAML default. To run the API on the alternate port until you reset the
selection, stop the previous instance first, then run the following.

```sh
./ws -c config/config.yaml profile alternate
./ws -c config/config.yaml up api
curl -fsS http://127.0.0.1:8091
./ws -c config/config.yaml stop api
./ws -c config/config.yaml profile
```

**`ws profile` without an ID resets the selection.** Use `ws status` to
inspect it. Changing the selection leaves running processes where they
are. For a coordinated switch, use
[Stop and start in the dashboard](dashboard.md#choose-where-resources-run).

### Pin one resource

In a workspace with the [backend profile](../configuration/README.md#choose-a-profile-or-override-one-resource)
and a local API control, stop the API before changing its binding.

```sh
ws profile backend
ws bind api --scope local --control local
ws status
ws bind api
ws profile
```

The pin overrides the profile for `api` only. Each `bind` replaces the entire
pin for that resource in the selected profile. For example,
`ws bind api --scope local` lets the profile choose the control again.
**`ws bind api` clears both overrides.** Reset the pin before leaving the
profile if you do not want it to apply next time.

## Use JSON in scripts

`--json` works with `status` (including `ps`), `bind` and `admin`. The
following examples use [jq](https://jqlang.org/). Start with the read-only
example to see what Orders depends on.

```sh
ws --example -p backend status --json |
  jq -r '.services[] | select(.name == "orders") | .dependencies[]'
```

The two lines are the infrastructure IDs to use with `ws logs` in a writable workspace.

```text
i:db
i:kafka
```

In a real workspace, list the resources that need investigation. The CLI
can print a snapshot and still exit with an error if inspection failed.
Keep the exit status and print only the fields you need. Run this as a
shell script. Each matching row contains the ID, state, health and error detail.

```sh
result=0
snapshot=$(ws status --json) || result=$?
if [ -n "$snapshot" ]; then
  printf '%s\n' "$snapshot" |
    jq -r '.services[] | select(.state != "running" or .health == "unhealthy")
           | [.name, .state, .health, .detail] | @tsv' || exit 1
fi
exit "$result"
```

A successful status command alone does not prove readiness. For a script
that requires the Hello API to pass its health check, use this condition
after `ws up api`. It fails if the API is missing, stopped or unhealthy.

```sh
snapshot=$(ws status --json) || exit 1
printf '%s\n' "$snapshot" |
  jq -e 'any(.services[]; .name == "api" and .state == "running" and .health == "healthy")'
```

Use a state-only condition for a resource without a health check.
To keep the human-readable table free of color codes, run `NO_COLOR=1 ws ps`.

## Control the dashboard

```sh
ws ui --port 0
ws ui --port 0
ws ui stop
```

The first command starts the panel on a free port. The second recovers
the running instance's private URL. The last stops only the panel.
Keep the full URL out of shared logs. Use the same configuration path
or `--example` option for all three commands.

| Task | Command |
| --- | --- |
| Run under a process supervisor | `ws ui --foreground` |
| Cancel the current dashboard operation | `ws ui cancel` |
| Inspect read-only snapshot sharing | `ws admin status` |
| Check whether sharing is enabled and a token is configured | `ws admin status --json` |

Dashboard cancellation does not interrupt a separate CLI command. See
[dashboard recovery](dashboard.md#cancel-or-reconnect) and
[snapshot access](../configuration/sharing.md) for details.

## Troubleshoot a command

| Symptom | Next step |
| --- | --- |
| The wrong workspace opens | Run `ws check`, then repeat with `-c PATH` and compare the reported paths. |
| A resource ID is unknown | Run `ws ps`. Copy the resource ID, including `i:` for infrastructure. |
| Startup fails before logs appear | Check the variable name in the error, the selected profile and the control's working directory. Run `ws init` if a template is configured. |
| An old port still responds | Verify which process owns the port. Stop the managed instance using its original settings before starting a replacement. |
| A dependency cannot stop | Open **Used by** in the dashboard or check the dependency IDs in `ws status --json`. Stop the remaining consumers first. |
| The dashboard still shows old YAML | Run `ws check`, then `ws ui stop` and `ws ui` with the same configuration. |
