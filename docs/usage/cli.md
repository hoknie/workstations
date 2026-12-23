# Daily commands

Run `ws` from the workspace directory. For another directory use
`ws -c /path/to/workspace.yaml status`. Use `ws --help` or `ws ui --help`
for all options. The examples below assume a service called `api`, an
infrastructure resource called `db` and a profile called `backend`.

## Inspect before starting

| Command | Result |
| --- | --- |
| `ws check` | Validate the YAML, references, profiles and dependency graph. |
| `ws` or `ws ps` | Show state, health, ports and scope. |
| `ws -p backend status --json` | Inspect another profile for this invocation. |
| `ws --example ui --port 0` | Explore the bundled example without running probes or commands. |
| `ws init` | Create or complete the environment file using configured defaults and generated keys. |

The last column shows the scope and control. A local scope can still run
Compose on another machine. Look for `via SSH` and the optional connection
ID. Brackets list the configured Compose services in each resource, not
the number of running replicas. The dashboard also accepts these service
names and `SSH` in the resource search.

## Run and stop resources

```sh
ws up api
ws logs api
ws action api version
ws restart api
ws stop api
```

Use the configured ID, even if the panel shows a longer display name.
`ws up api` starts dependencies first. To address infrastructure explicitly,
use `ws up i:db`. A named action such as `version` must exist in the YAML.
It runs independently, without automatically starting dependencies.

Run `ws up` to start the selected stack. Run `ws down` to stop managed
resources in reverse dependency order. Compose containers and volumes are
preserved. Check the selected profile before stopping a stack.

## Choose where things run

```sh
ws profile backend
ws bind api --scope local --control local
ws status
ws bind api
ws profile
```

The first command saves a profile. The second pins one resource in that
profile. The last two commands remove the pin and restore the YAML default.
These settings do not move running processes. Stop the old stack before
changing selection if you need to switch the running services too.

## Control the dashboard

| Command | Effect |
| --- | --- |
| `ws ui` | Start the panel or recover its private URL. |
| `ws ui --foreground` | Keep the panel attached to the terminal. |
| `ws ui cancel` | Cancel an operation started in the panel. |
| `ws ui stop` | Stop the panel and leave services running. |
| `ws admin status` | Check [snapshot sharing](../configuration/sharing.md). |

If you change a YAML file, run `ws check` before restarting the dashboard.
Use the same `-c` or `--example` option when stopping it.
