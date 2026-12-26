# Connect a workspace

For a local project, register the file from the command line on the Portal
host. To connect another machine, open **Workspaces > Add workspace**.
Choose **Remote API** if Portal can reach that machine or **Outbound connection**
if only the reverse is possible. Use the suggested environment and platform
names or type your own.

| Connection | Where the workspace runs | What Portal can do |
| --- | --- | --- |
| Local file | Portal host | Manage the workspace using the host's tools |
| Remote API | A server Portal can reach | Read status and use the token's per-resource grants |
| Outbound connection | A machine that can reach the team Portal | Manage one workspace through a running agent |

## Add a local file

Run these commands in a trusted project directory. Commands and hooks in the
YAML run as the Portal user.

```sh
ws portal catalog workspace add ./workspace.yaml --name Demo
ws portal process start
```

Open **Demo** to see the active profile and services. The CLI and Portal share
the same saved profile and bindings. Selecting a profile leaves running services
alone. Switching stops the current stack and starts the new one.

For a team workspace, run `ws portal --team catalog workspace add ./workspace.yaml --name Demo`
on the organization host. Review [access rules](access.md) before granting control.

### Moved the project?

Find the registration with `ws portal catalog workspace list`. From the new directory,
run `ws portal catalog workspace update ID --path ./workspace.yaml` with that ID.
Removing an entry only forgets the registration.

## Connect to a published API

[Enable sharing](../configuration/sharing.md) and issue a named token on the
publishing host. Make the token available as `WS_PEER_KEY` in the Portal process.

```sh
ws portal catalog workspace add --name Demo --url https://demo.example.org --token env:WS_PEER_KEY
```

Use the HTTPS origin of the snapshot server. Portal refuses redirects.
The v1 API supports logs, start, stop and restart for one resource at a time.
Both the server token and Portal permissions must allow the action. Older
servers omit profile information, so profile-specific grants alone cannot
authorize access.

## Connect from behind a firewall

1. In the team Portal, add a workspace and select **Outbound connection**.
   Copy the single-use token. It expires after ten minutes. A `join.` token
   registers an agent. For **Settings > Organizations**, use the pairing code
   from **Settings > Profile** in the team Portal.
2. In Personal, open **Workspaces > ... > Connect workspace to Team**.
   Choose the team or enter its portal URL, paste the token and confirm.
   Only trust a server that may read logs and control the selected services.

Personal reconnects when restarted. To stop sharing, use **Workspaces >
... > Team connection > Disconnect workspace**. This deletes the local key.
A team administrator can remove the offline registration in Team.

For a host without Personal, put the token in a private file and run the agent.

```sh
ws portal catalog join https://portal.example.org --workspace ./workspace.yaml --token file:/run/secrets/portal-join
```

To cancel an unused token, open **Administration > API tokens > Agent join tokens**
and click **Revoke** next to the workspace. The secret is only shown once.

After `Connected` appears, remove the ticket file. Keep the agent running.
It reconnects automatically over secure WebSocket. To restart it, repeat the
command without `--token`. The device credential lives under
`var/ws/<workspace-id>/portal-agent/`. Keep this directory private.

Remove the outbound workspace from Portal to revoke the device. A disconnect
can leave an operation's outcome unknown. Check the service state before retrying.

## Inspect a server

Open **Servers** to see the published owner, environment, platform, capabilities,
last update and visible services. Use the search box to narrow the list by
platform or capability. Choose **Environment** under **Group by** and filter
by availability. Set the same `server_id` on multiple entries for one machine
in the same organization to display their names together. An offline server
keeps its own status. Other workspaces remain available.
