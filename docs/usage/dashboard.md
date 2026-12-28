# Use the dashboard

Run `ws ui process start` in your project. To connect another browser, open the
dashboard address and enter the code from `ws ui browser pair` within two minutes.
Only pair browsers you trust. They can run commands and reveal secrets.

## Start and stop resources

In **Resources**, select **Start** beside a service. Wait for **Healthy**, then
open its endpoint. See the [Hello API walkthrough](../getting-started/first-service.md).

| To control | Select |
| --- | --- |
| The active profile | **Start stack**, **Restart stack** or **Stop stack** |
| One group | Its name under **Groups**, then a group action |
| Specific resources | Their row checkboxes, then an action |

Search and status filters do not narrow stack or group actions. Check the
count on each button before proceeding. If dependencies are missing, start
them with the service. Skip them only to diagnose the service in isolation.

## Choose where resources run

In **Environments**, choose a profile and **Apply profile**. **Stop and start**
replaces the running stack. **Without restart** affects future launches.

To move one resource, stop it and choose **Manual binding** in its environment
menu. **Reset binding** restores the [profile settings](../configuration/README.md#choose-a-profile-or-override-one-resource).

## Inspect a resource

Select a node in **Map** to check dependencies and **Used by** before stopping
a service. Open the information button for process or container details.

Use **Logs command** or **Container shell** to copy a terminal command.
Remote Docker commands use the [connection settings](../../config/config.example.yaml).
An unprotected Docker API can give others control of the host. Keep TLS enabled
unless the network is isolated.

## Diagnose a failed start

Open **Activity history**, expand the operation and check the first failed
dependency. Compare the port in its logs with the health check. For remote
failures, [check the connection](../configuration/sharing.md#check-a-connection).

### Read the logs

Open **Logs** for live output. Scroll up to load earlier lines. Search, filters
and **Copy** apply to loaded lines. Check copied logs for secrets before sharing.

### Cancel or reconnect

Closing the tab leaves the operation running. Reopen the dashboard to follow
progress. **Cancel** stops newly started resources where possible. Completed
data changes remain. Check remote SSH processes separately.

## Inspect launch variables

Open **Launch variables** to see values and sources for the next launch.
**Show** reveals a masked value for 30 seconds. **Copy .env** skips masked
values. Hiding a value leaves the clipboard intact.
[Configure visibility](../configuration/README.md#control-which-values-appear)

## Manage the panel

Use [dashboard commands](cli.md#control-the-dashboard) to restart or stop the
panel. To revoke a bookmark, stop the panel and remove only its matching
`~/.ws-ui/*.<port>.token` file.
