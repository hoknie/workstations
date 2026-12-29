# Workstation Portal

Run `ws portal` to list commands. Run `ws portal process start` to open your
personal Portal in the default browser. Bookmark [the local address](http://127.0.0.1:7320/) to return
after a restart. No SSO is needed.

To use another browser, open the address from `ws portal process status`, run
`ws portal browser pair` and enter the code within two minutes. Only pair a browser
you control. Sign out to forget this browser. Team portals still use SSO.

## Find a command

Run a group without arguments to see its commands.

| Group | Task |
| --- | --- |
| `ws portal daemon` | [Supervise Portal and inspect logs](../usage/cli.md#supervise-a-local-server) |
| `ws portal process` | Start, stop or inspect Portal |
| `ws portal browser` | Pair a browser |
| `ws portal config` | Create or check settings |
| `ws portal catalog` | Register workspaces, agents and organizations |
| `ws portal access` | Manage users, roles, invitations and tokens |
| `ws portal maintenance` | Export audit events, back up or restore data |

## Open your first project

1. In a project you trust, run `ws portal catalog workspace add ./workspace.yaml --name Demo`.
   Portal only lists projects you add. It never scans your disk.
2. Open **Workspaces** and choose **Demo**. You get the project's dashboard
   inside Portal. There is no need to run `ws ui process start` separately.
3. Star the project to keep it in the sidebar. Opening another workspace leaves
   services running. **Switch profile** can stop and start services.

Already using a local dashboard? With Portal running, choose **Open Portal**
to register that project.

## Where do I go next?

| I want to... | Where to go |
| --- | --- |
| Diagnose a dependency with an assistant | [Connect an MCP client](mcp.md) |
| Find a service across projects | **Servers**. Expand a server and open the resource. |
| See what happened after a restart | **Activity**. Check the result, cancel pending work or review approvals. |
| Check the last known status offline | **Settings > Preferences**. Enable offline summaries. Check the timestamp before relying on a snapshot. |
| Join my team | In **Settings > Organization connections**, enter the team Portal HTTPS address and a code from its **Settings > Profile** page. Codes expire in two minutes. |

Enable offline viewing while connected over HTTPS or localhost. After the first
sync, reload the tab without a connection to see the Offline banner and
read-only summaries. A paired Personal browser can also open a new tab offline. Portal retries automatically. **Clear offline data**
removes the saved summaries and interface files. Team snapshots need a positive
`cache_ttl` in seconds. Signing out of a team leaves local projects available.

Run `ws portal process stop` to close Portal. Your services keep running.

## Set up a shared Portal

Start with [team sign-in and roles](access.md), then
[connect workspaces](workspaces.md). For HTTPS, Docker, backups and recovery,
see the [operator guide](operations.md).
