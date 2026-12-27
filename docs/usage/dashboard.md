# Use the dashboard

Run `ws ui process start` in your project. Your default browser opens and remembers the
workspace. Bookmark the printed address to return after a restart.
Use [daemon mode](cli.md#supervise-a-local-server) for automatic crash recovery.

To connect another browser, open the address, run `ws ui browser pair` in the same
project and enter the code within two minutes. For the preview, use
`ws --example ui browser pair`. Only trust a browser you control. It can run commands
and reveal secrets. Clear site data to forget the browser.

## Trace the Orders dependencies

Run `ws --example ui process start --port 0` for a read-only preview without probes or commands.
In **Map**, select **Orders**. Follow its arrows to PostgreSQL and Kafka.
Open PostgreSQL and check **Used by** before planning a stop.
Close the preview with `ws --example ui process stop`.

## Run Hello API

In the [sample workspace](../getting-started/first-service.md), choose
**Resources > Hello API > Start**. Wait for **Healthy** and open the endpoint.
Expect `hello`. Use **Stop** to shut down the API.

**Start** and **Restart** proceed immediately when all required dependencies
are ready. Otherwise the dialog lists the dependencies that are not ready.
Choose **with dependencies** to start them in order. Restart stops only the
selected service. Both actions reuse running dependencies without repeating
their startup hooks or Compose startup. A new consumer can still need initial
database setup. Choose **without dependencies** to diagnose the service in isolation.
This skips dependency startup and readiness checks, including Compose dependency
startup. The service still runs its own hooks and health checks. Open **Logs**
to see any connection errors.

## Control the stack, a group or checked rows

**Start stack**, **Restart stack** and **Stop stack** cover the active profile
regardless of search or status filters. Start respects the resolved autostart
settings. Restart and stop include manually started resources. Command-only
resources are excluded from stack controls.

Select a group and a resource filter in either order to see their intersection.
Multiple choices within each category match any of the selected options.

Select one entry under **Groups**. The header switches from stack controls to
**Start group**, **Restart group** and **Stop group**. Search, environment and status filters only change the list
below. Use the row checkboxes to act on a subset.

All three sets of controls use the same rules. **Start** acts only on
stopped resources, including containers that have not been created yet.
**Stop** and **Restart** act only on running resources. Restart leaves stopped
dependencies untouched. Each button counts eligible resources and is disabled
when its count is zero.

Each count respects the permissions of the active profile. Remote API resources
require individual commands. Clear the group filter to return to stack controls.

Independent services run in parallel. Portal administrators can
[adjust the limit](../portal/operations.md#change-settings).

If required dependencies outside the selection are not ready, **Start** lists
them once in the confirmation dialog. **Start without dependencies** keeps the
selected resources in dependency order and skips the rest.

## Diagnose a failed start

Open **Activity history** in the header and expand the failed operation. Check the first
failed dependency before retrying a skipped service. For an unhealthy process,
compare the port in its logs with the health check. If no logs exist, check
launch variables and permissions. For [remote failures](../configuration/sharing.md#check-a-connection),
verify the snapshot connection.

### Read the logs

Open **Logs** to follow output. Scroll up for earlier lines in batches of 100.
Lines without a source timestamp use the capture time in UTC. Older lines
without either timestamp show `--:--:--`.
Search and level filters apply to loaded lines. **Copy** includes only filtered
lines. Review them for secrets before sharing.

### Cancel or reconnect

Closing a tab leaves the operation running. **Cancel** interrupts the command
and stops newly started resources in reverse order where supported. Existing
dependencies and partially running Compose groups stay up. Completed data
changes remain. Check remote SSH processes separately.

After reload or reconnect the panel restores the full event log for the
active operation. The last result remains available until another operation
finishes or the panel restarts. Open **Activity history** from any authenticated
dashboard session for this workspace. Expand an entry to fetch its full log.
The last 15 completed operations survive tab closure and dashboard restarts.
Logs can contain sensitive output. The owner-only archive lives at
`~/.ws-ui/<workspace-hash>.activity.json`. Stop the dashboard before deleting
the archive to clear it. Save separate command results if needed.

## Choose where resources run

- Compare profiles in **Environments**. Choose **Apply profile** to switch.
- When switching, **Stop and start** replaces the running stack.
  **Without restart** changes the selection for future launches.
- To move one resource, stop it first. Select its environment, choose
  **Manual binding**, then **Apply**. **Reset binding** restores both
  [profile settings](../configuration/README.md#choose-a-profile-or-override-one-resource).

## Inspect a resource

Open the resource name or its information button. **Process** shows the managed
PID, owner, memory and descendants. **Containers** lists each Compose container,
its networks, ports and mounts. Refresh the panel after external changes.
Copy the log command from the workspace directory or use **Logs** in the UI.
For a running container with shell access, copy **Shell** into a terminal.
SSH commands include the configured host and port. The image must provide sh.

## Inspect launch variables

**Launch settings** shows local paths and marks configured values and defaults.
Set `source_dir` on a resource when its repository differs from its working directory.
Expand **Launch variables** to see the next launch values and their sources.
**Show** reveals a masked value for 30 seconds. **Copy .env** skips masked
values and respects search. Hiding a value leaves the clipboard intact.
[Configure visibility](../configuration/README.md#control-which-values-appear)

## Manage the panel

Use [dashboard commands](cli.md#control-the-dashboard) to restart or recover a link.
To revoke a bookmark, stop the panel and remove only its matching
`~/.ws-ui/*.<port>.token` file. [Admin](../configuration/sharing.md) manages separate snapshot tokens.

### Language and theme

Choose English, Spanish, Simplified Chinese or Russian and **Light**, **Dark**
or **System** in the header. Tabs on the same origin sync preferences even
without WebSocket. With local storage blocked, language uses session storage
and theme lasts until reload. Logs and configured names keep their original text.
