# Using Workstation

[Install or update](getting-started/install.md) | [Run your first service](getting-started/first-service.md)

A **workspace** is a YAML file describing the services and infrastructure you
use together. Each entry is a **resource**. A **control** tells Workstation how
to run it. A **scope** says where it lives. A **profile** selects settings for
several resources at once. For example, a web app can run on your laptop while
its database lives on a shared server.

## Choose a task

| Goal | Where to start |
| --- | --- |
| Try the interface without starting anything | [Built-in preview](../README.md#try-it-without-starting-services) |
| Run one service and its dependencies | [CLI commands](usage/cli.md) |
| Trace dependencies without starting the stack | [Dashboard walkthrough](usage/dashboard.md#trace-the-orders-dependencies) |
| Find a failing service, read logs or cancel a launch | [Diagnose a failed start](usage/dashboard.md#diagnose-a-failed-start) |
| Add Docker Compose to a local project | [Compose and dependencies](configuration/README.md#add-a-compose-dependency) |
| Use a different environment for one service | [Profiles and bindings](configuration/README.md#choose-a-profile-or-override-one-resource) |
| Search and copy launch values | [Launch variables](usage/dashboard.md#inspect-launch-variables) |
| Share endpoints with another developer | [Snapshot server](configuration/sharing.md) |
| Build or test the manager | [Development](development.md) |

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| `ws` is missing or reports an older version | Run `command -v ws` and compare the path with the [install directory](getting-started/install.md). |
| The dashboard shows Preview | Run `ws check` from the project root. If it reports the example, pass `-c` with your YAML path. |
| The dashboard port is busy | Try `ws ui --port 0` and open the new link. This changes only the panel port. |
| The browser asks you to reopen the link | Run `ws ui` with the same options and open the entire URL, including the fragment. |
| Start is unavailable | Check the selected scope, read-only flags, permissions and any active operation. |
| A port already responds before startup | Check which process owns it. Stop it yourself if appropriate or configure another port. |
| YAML changes are missing | Run `ws check`, then `ws ui stop` and `ws ui` in the same workspace. Restart affected services to apply changed launch settings. |
| A remote dependency is unavailable | Check [publication, authentication and reachability](configuration/sharing.md#check-a-connection). |
