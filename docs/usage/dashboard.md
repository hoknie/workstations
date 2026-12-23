# Use the dashboard

| I want to... | Start here |
| --- | --- |
| Explore the interface without running anything | [Trace the Orders dependencies](#trace-the-orders-dependencies) |
| Start a service and verify the result | [Run Hello API](#run-hello-api) |
| Find out why startup failed | [Diagnose a failed start](#diagnose-a-failed-start) |
| Compare profiles or move one service | [Choose where resources run](#choose-where-resources-run) |
| Check the values a restart would use | [Inspect launch variables](#inspect-launch-variables) |
| Recover the link or reload changed YAML | [Manage the panel](#manage-the-panel) |

Open the **full URL** printed by the CLI. Anyone with access to the local
dashboard and this URL can run configured commands and reveal masked values.
Keep the link out of tickets, chat and screenshots.

## Trace the Orders dependencies

Run the bundled example from any directory. It uses a free panel port and
does not start services, probe endpoints or contact the example SSH hosts.

```sh
ws --example ui --port 0
```

1. In **Resources**, search for `Orders`. Hover over **Links** or focus it
   with the keyboard. Orders depends on PostgreSQL and Kafka.
2. Open **Map** and choose **Orders** in the resource selector. Follow each
   arrow from the service to its dependency. Use **Fit map** to see the
   whole graph again.
3. Open the PostgreSQL node. **Used by** shows which resources depend on
   it. Use this list before deciding which services a database stop could
   affect.
4. Open **Environments**. Compare **Backend development** with **Frontend
   development**. Look for Catalog and compare its environment and control.
   The **Active profile** marker stays in place while you browse.

The **Preview** badge explains why launch controls are unavailable. Run
`ws --example ui stop` when finished. For a writable workspace, use the
next example.

## Run Hello API

Create the [sample workspace](../getting-started/first-service.md#1-create-a-workspace)
in an empty directory. From that directory run the following commands.

```sh
ws check
ws ui --port 0
```

1. Confirm that the CLI found `workspace.yaml` and one resource. Open
   **Resources**, select **Hello API**, then choose **Start**. Use **Start
   stack** only when you intend to launch the whole profile.
2. Follow the startup dialog. Closing it leaves the operation running.
   Select the current operation to reopen it.
3. Wait for **Healthy**. Open the HTTP link under **Endpoints**. The browser
   should display `hello`. In **Logs**, look for `Ready`.
4. Under **Actions**, run **Node.js version**. The output should contain
   the installed Node.js version. A named command can run independently of
   the service.
5. Choose **Stop** on Hello API. Check for **Stopped**, then run
   `ws ui stop` to close the panel. Stopping the panel alone leaves the
   service running.

## Diagnose a failed start

Open **Activity history** and expand the failed operation. Read the error
above the resource list. During a live operation, select a resource name
to filter the timeline. **Show all resources** restores the full sequence.

| What you see | What to do |
| --- | --- |
| A service was skipped | Check **Dependencies** for a failed prerequisite. Open its logs first. |
| Running but unhealthy | Check the configured health check and port against the address the process reports in its logs. |
| Missing variable | Check the variable name in the error against the profile, control and environment file. A failure during preparation can occur before any logs exist. |
| A port responds before startup | Identify the existing listener. Stop it only if you own it, or change the configured port and matching health check. |
| A remote resource is unavailable | Check its environment and [test the snapshot connection](../configuration/sharing.md#check-a-connection). |
| Start is missing or disabled | Check **Preview**, **Read only**, control permissions, the connection indicator and any active operation. |

**Resources** has a **Problems** filter for unhealthy, unknown or restarting
resources. A stopped service can still have a failed launch in history.
Use **Reset filters** if a resource is missing. Each profile retains its
own search and filters in this tab. On small screens, open **Filters**.

### Read the logs

Open **Logs** for the affected resource. The first page contains the last
100 lines from the process or each Compose container. Scroll up to load
earlier lines in batches of 100. Search checks loaded text and JSON fields.
Choose a log level to narrow the results. Clear the search and select
**All levels** to see everything loaded. **Copy** copies the filtered
lines. Review them before sharing.

### Cancel or reconnect

**Cancel** interrupts the current command and stops newly launched resources
in reverse order when their controls support it. Previously running
dependencies stay up. Workstation skips automatic shutdown of a Compose
group that already had running containers. Completed migrations and data
changes remain in place. Check remote SSH processes separately.

After a disconnect the dashboard reconnects automatically. Reloading can
restore the active operation and up to 400 recent events. If an operation
finished while disconnected, its result is available until the next
operation finishes or the dashboard server restarts.

**Activity history** keeps the last 15 completed operations seen in this
tab. Summaries, timestamps, stages and structured errors survive a reload.
Copy any command output you need before reloading. Logs, command output
and free-form error text stay out of browser storage.

If you reload during a connection outage, the tab keeps the ID of the
operation it was following. On reconnect it can recover that operation's
result and recent events while it is still the server's most recent
completed operation. Actions completed entirely outside this tab's
connection are not imported into its history.

## Choose where resources run

| Goal | Control | Effect |
| --- | --- | --- |
| Compare placements | **Environments** > select a profile | Shows the effective controls and bindings without probing that profile or changing the running stack. |
| Change the whole stack | **Profile** > **Stop and start** | Stops the current stack, selects the new profile and starts it. |
| Change the selection only | **Profile** > **Without restart** | Leaves existing processes running with their old settings. |
| Override one resource | Select its environment > **Manual binding** | Overrides the environment or control for this resource in the selected profile. |

To move a running service, check **Used by** and stop it under its original
binding first. Select its environment, choose the new environment and
control, then click **Apply**. Check **Current** before starting it again.
**Workspace profile** in this dialog affects the entire stack.

Choose **Use profile** for one field to inherit its setting. **Reset binding**
clears both overrides. See [profiles and bindings](../configuration/README.md#choose-a-profile-or-override-one-resource)
for the YAML and CLI equivalents.

## Inspect launch variables

Open the resource and expand **Launch variables**. Search by variable name
or visible value. Check the source before editing a file. A command-line
override can take precedence over a value in YAML. These inputs apply to
the next launch. A running process may still have older values. Compose
decides which inputs reach its containers.

**Copy .env** copies matching unmasked entries as `KEY=value` lines. Clear
the search to include all unmasked entries. **Show** reveals one masked
value for 30 seconds or until you close the section. It remains excluded
from bulk copies. Use its own copy button if needed. Hiding it does not
clear your clipboard. See [visibility rules](../configuration/README.md#control-which-values-appear).

## Manage the panel

The dashboard listens on `127.0.0.1` in the background. The default port
is 7310. Set `ui.port` in YAML or override it with `--port`. Use `0` for
an available port. For a reusable bookmark, explicitly configure a fixed
nonzero port and save the full terminal URL including the fragment after
`#`. The browser hides the fragment after sign-in.

| Task | Command |
| --- | --- |
| Start the panel or recover its URL | `ws ui` with the same options |
| Run under a supervisor | `ws ui --foreground` |
| Cancel an operation started in the dashboard | `ws ui cancel` |
| Stop only the panel | `ws ui stop` |
| Stop managed resources in the selected profile | `ws down` |

Run control commands in the same workspace or pass the same `-c PATH`.
After editing YAML, run `ws check`, wait for active operations to finish,
then run `ws ui stop` and `ws ui`. Restart affected services to apply new
launch settings. CLI commands run independently of dashboard operations.

To revoke a fixed-port link, stop the panel and remove only the matching
`*.<port>.token` file for this configuration in `~/.ws-ui/` before restarting.
[Admin and sharing](../configuration/sharing.md) manages separate credentials
for read-only snapshots.

### Language and theme

Use the header to choose **Light**, **Dark** or **System** and to switch
between English, Spanish, Simplified Chinese and Russian. The browser
remembers your preferences for this origin. Switching language keeps open
dialogs, filters, selections and operations in place. Saved errors also
change language. Configured names, command output and log lines keep their
original text. The CLI stays in English.
