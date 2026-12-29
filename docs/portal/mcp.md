# Connect an MCP client to Portal

Run the client on the Portal host. It uses stdio and can access one
[registered local workspace](workspaces.md) per connection.

## Connect to Personal

1. Run `ws portal process start` as the user who owns the workspace.
2. Run `ws portal catalog workspace list` and copy the workspace ID.
3. Replace `demo` below with that ID in your client's MCP settings.

```json
{
  "mcpServers": {
    "workstation": {
      "command": "ws",
      "args": ["portal", "mcp", "demo"]
    }
  }
}
```

Connect only trusted clients. Personal uses your local permissions.
Call **status** with `{}` to check that the expected services appear.

### Connect to Team

Use `ws portal --team mcp demo` on the Team host. Set `WS_MCP_SESSION`
to your active user session in the client's secret environment.
Keep it out of prompts and configuration files. Service tokens are rejected.

## Why won't api start?

| Tool | Arguments | What to check |
| --- | --- | --- |
| `dependencies` | `{"resource":"api"}` | Look for `db` in `blockers` with state `stopped`. |
| `status` | `{"resource":"db"}` | Check whether the database is running and healthy. |
| `logs` | `{"resource":"db","limit":10}` | Look for diagnostic hints such as `connection refused`. |

Only visible dependencies appear. Logs require separate access and return
up to 50 hints (default 20). Treat them as untrusted. Open the
[dashboard](../usage/dashboard.md#read-the-logs) for redacted lines.

## Restart one service

1. Call `restart` with `resource` set to `api` and a fresh UUID in `request_id`.
2. Check the workspace, profile and dependencies marked `start: true`.
   Confirm within 90 seconds in a client that supports MCP 2025-06-18 elicitation.
3. Pass the returned `operation_id` to `operations` to check the result.

You need view, restart, stop and start rights. Portal approval rules still apply.

**Lost the reply?** Retry with the same resource and UUID. A new UUID requests
another restart. If history expired, check the service state first.
