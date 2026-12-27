# Operate a team Portal

## Start the server

1. Run `ws portal --team config init` to create `~/.config/workstation/portal-server.yaml`.
2. Edit the file using the [example](../../config/portal.example.yaml) and
   [schema](../../assets/portal.schema.json). Run `ws portal --team config check`.
3. Once validation passes, run `ws portal process serve` and
   [set up sign-in](access.md). The default address is local to this machine.

Personal settings use `~/.config/workstation/portal.yaml`. Use `-c` to
select another file. Includes load first, then the matching `.local.yaml`.
Changing the configuration path does not create a separate database.
YAML entries override stored registrations with the same ID. Restart after
changing transport, storage or background schedules.

## Publish safely

Set `public_url` to the exact HTTPS origin.
Provide `tls.cert` and `tls.key` or set `trusted_proxy` to a single proxy IP.
The proxy must preserve Host, replace X-Forwarded-Proto with https and support
WebSocket upgrades. Only one Portal server may manage a database.

## Run with Docker

Copy [the sample](../../deploy/portal/portal.example.yaml) to
`deploy/portal/portal.yaml`. Put the certificate and key in the adjacent
`tls/` directory, readable by UID 10001. Set `WS_VERSION` to a published
image version without the leading v. From `deploy/portal`, run

```sh
docker compose up -d
docker compose exec portal ws portal access recover
```

Open the private setup URL in the terminal. The [Compose file](../../deploy/portal/compose.yaml)
publishes only on localhost. Use outbound agents for projects outside the container.

## Control changes

Set `approval: [restart, stop]` on a workspace to require a different reviewer.
High-risk actions require a recent login and the workspace name. Bulk actions
exclude high-criticality workspaces.

Open **Notifications** to track or cancel operations and view service logs.
**Clear history** permanently deletes your notifications across all filters.

Cancelling a local batch leaves later commands on released services intact.

Portal accepts up to 128 active tickets per workspace and 1024 in total,
including tickets awaiting approval. Pending jobs expire after 15 minutes
by default. After a server restart, check unknown outcomes before retrying.

## Change settings

Use **Administration > General** for the organization name, refresh intervals,
notifications and the per-batch limit (`max_parallel_operations`, 1-32, default 8).
Other server settings belong in the configuration file.

Editing a local workspace requires `workspace_edit: true`,
configuration and reveal grants. Grant this only to trusted host operators.
Editing YAML can change executable commands. Review those commands before saving.

## Protect and restore data

SQLite and the generated master key live under
`~/.local/share/workstation/portal/organization/`. For PostgreSQL set
`database: env:WS_PORTAL_DATABASE_URL` to reference a dedicated database URL.
Set `WS_PORTAL_KEY_FILE` or `WS_PORTAL_KEY` to supply a base64-encoded
32-byte key. Keep the original key separately. Losing it makes backups unusable.

Run `ws portal --team maintenance backup` before an upgrade. Daily encrypted bundles keep
14 local copies by default. An optional `backups.s3` object uses an HTTPS
bucket URL, region and secret references for access_key and secret_key.
Uploads require curl with AWS SigV4. Back up YAML, external files, certificates
and the master key separately. Restoring replaces Portal records and signs
users out. Use the original key and a trusted bundle.

```sh
ws portal --team process stop
ws portal --team maintenance restore /secure/backup.wsb --confirm
ws portal process serve
```

## Troubleshoot

Check `/health/live` and `/health/ready`. Use an administrator bearer token for
`/metrics`. Match the response X-Request-ID to the JSON request log.
Export events with `ws portal --team maintenance audit --format csv` or add `--json`
for JSON. Default retention is seven days for output, 30 days for operations
and notifications, and 90 days for audit events and approvals.

## Explore the API

Open the [API reference](../../assets/portal.docs.html) locally to search endpoints offline.
See [OpenAPI](../../assets/portal.openapi.json) and
[WebSocket messages](../../assets/portal.ws.schema.json). Set `api_docs: true`
to browse routes at `/docs`. Browser sockets authenticate with the first frame.
An event asks the client to refetch permitted data. Agents use protocol 2
and direct peers use the existing v1 resource API.
