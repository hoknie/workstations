# Use the dashboard

Run `ws ui` and open the full printed URL. Anyone with local access and the
link can run configured commands and reveal secrets. Keep it private.

## Trace the Orders dependencies

Run `ws --example ui --port 0` for a read-only preview without probes or commands.
In **Map**, select **Orders**. Follow its arrows to PostgreSQL and Kafka.
Open PostgreSQL and check **Used by** before planning a stop.
Close the preview with `ws --example ui stop`.

## Run Hello API

In the [sample workspace](../getting-started/first-service.md), choose
**Resources > Hello API > Start**. Wait for **Healthy** and open the endpoint.
Expect `hello`. Use **Stop** to shut down the API.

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

After reload or reconnect the panel restores up to 400 recent events for the
active operation. The last result remains available until another operation
finishes or the panel restarts. Each tab keeps 15 completed summaries across
reloads. Save needed command output separately.

## Choose where resources run

- Compare profiles in **Environments** without activating them.
- When switching, **Stop and start** replaces the running stack.
  **Without restart** changes the selection for future launches.
- To move one resource, stop it first. Select its environment, choose
  **Manual binding**, then **Apply**. **Reset binding** restores both
  [profile settings](../configuration/README.md#choose-a-profile-or-override-one-resource).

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
