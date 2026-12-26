# Workstation Portal

Run `ws portal` from any directory and open the **full private link** it prints.
A personal Portal opens on your machine without SSO. The link contains your
access token. Use `ws portal status` if you just need the address.

## Open your first project

1. In a project you trust, run `ws portal workspace add ./workspace.yaml --name Demo`.
   Portal only lists projects you add. It never scans your disk.
2. Open **Workspaces** and choose **Demo**. You get the project's dashboard
   inside Portal. There is no need to start `ws ui` separately.
3. Star the project to keep it in the sidebar. Opening another workspace leaves
   services running. **Switch profile** can stop and start services.

Already using a local dashboard? With Portal running, choose **Open Portal**
to register that project.

## Where do I go next?

| I want to... | Where to go |
| --- | --- |
| Find a service across projects | **Servers**. Expand a server and open the resource. |
| See what happened after a restart | **Activity**. Check the result, cancel pending work or review approvals. |
| Check the last known status offline | **Settings > Preferences**. Enable offline summaries. Check the timestamp before relying on a snapshot. |
| Join my team | **Organizations**. Add the team's HTTPS address, sign in on the team Portal and paste its one-time pairing code into your personal Portal. |

Offline workspaces are read-only. Team snapshots also need a positive
`cache_ttl` in seconds. Signing out of a team leaves local projects available.

Run `ws portal stop` to close Portal. Your services keep running.

## Set up a shared Portal

Start with [team sign-in and roles](access.md), then
[connect workspaces](workspaces.md). For HTTPS, Docker, backups and recovery,
see the [operator guide](operations.md).
