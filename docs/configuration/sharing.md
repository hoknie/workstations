# Share resources

Use the Admin tab or `ws server` to manage access to `GET /api/v1/snapshot`. Run `ws ui` on the server. The dashboard stays on 127.0.0.1. All valid tokens can read local status, health and endpoints. Only named tokens can grant additional operations. Requests require the `Authorization: Bearer <token>` header. Publication is disabled in the example.

For a development server at 10.20.0.5, adapt the interface and certificate settings below.

```yaml
server:
  enabled: true
  host: 10.20.0.5
  port: 7311
  public_host: dev.example.org
  tls:
    cert: tls/fullchain.pem
    key: tls/server.key
```

Clients must resolve `public_host` and trust a certificate matching that name. It sets the expected Host header. You can omit it when clients connect directly to `host`. It is required for wildcard addresses (`0.0.0.0` or `::`). TLS is required outside loopback. PEM paths are relative to the YAML directory. Limit access to your team network or VPN.

With only a port configured, the host defaults to 127.0.0.1. With only a host, the port defaults to 7311. Legacy configurations without network fields serve the API on the dashboard port. Restart the dashboard after changing the address or certificate. Local enable and disable commands take effect within a second.

```sh
ws server status     # Show settings and token availability
ws server token generate   # Rotate the legacy status-only key
ws server enable     # Enable authenticated access
ws server disable    # Block access and keep the token
ws server token revoke     # Revoke the legacy key
ws server reset      # Restore the YAML mode and keep the token
```

Save the new token immediately. It is shown only once. `~/.ws-ui/` stores token hashes, grants and the local mode override. Changes made in Admin or the CLI persist across restarts until `reset`. Access remains closed when the server is enabled without a token.

For compatibility, the process environment variable `WS_PEER_KEY` overrides the legacy key and blocks its rotation and revocation while set. It also enables publication if neither YAML nor a local override sets the mode. Use the same environment for the CLI and dashboard. Restart the dashboard after changing the variable or YAML.

## Grant resource access

In **Admin > Resource permissions**, choose **New token**, name it and select actions. Existing named tokens are read-only in Admin. Select one to review its grants and expiration. Use the CLI below to update, rotate or revoke it.
Admin defaults to 30 days. Choose a lifetime at issuance or rotation (up to 365 days or no expiration). Existing keys and CLI keys without a TTL remain valid until revoked. Permission edits preserve expiry. Copy the secret once. Save changes to permissions without changing the key.
The CLI equivalent uses full IDs and replaces the entire grant list on update.

```sh
ws server token generate developer --ttl-seconds 604800 --grant i:db=logs,restart --grant api=logs
ws server token update developer --grant i:db=logs
ws server token update developer --status-only
ws server token list
ws server token revoke developer
```

Alternatively define a policy under `server` and issue it with
`ws server token generate operator`. Keep secrets out of YAML.

```yaml
server:
  enabled: true
  tokens:
    operator:
      "i:db": [logs, start, stop, restart]
```

Run `ws ui restart` after editing YAML. Removing a policy disables its key.
Revoke it permanently before reusing the name. Local restrictions still apply.
Grant controls only to trusted operators. They run configured hooks and affect
all users of the resource. Logs may contain sensitive data.

Set `read_only: false` on the client scope for changes. Use individual resource
buttons or `ws restart i:db`. Stack operations skip API resources. Dependencies
must already be running. Each HTTPS request to `POST /api/v1/resource` accepts
one JSON object such as `{"resource":"i:db","action":"logs","log_offset":0}`.
Use the same bearer header as for snapshots. Browser updates use the dashboard
WebSocket. Revocation blocks subsequent requests, including log refreshes.

## Connect a second workstation

For each resource on the server, you can publish a separate address for clients. This example configures PostgreSQL.

```yaml
endpoints:
  postgres:
    url: postgresql://127.0.0.1:5432
    public_url: postgresql://db.example.org:5432
```

The following fragment assumes a local scope, an existing database called `db` and a broker called `kafka`. Merge these entries into the client workspace. On the developer machine, add a scope to `scopes.registry` and put the token in the local environment file. Match resource and endpoint IDs to the server. Assign the shared scope to dependencies in the profile while keeping applications local.

```yaml
scopes:
  registry:
    shared:
      type: workstation
      url: https://dev.example.org:7311
      api_key: ${SHARED_WS_KEY}
      # ca_file: ../tls/ca.pem  # Optional private CA for this API only
      read_only: true
profiles:
  shared-data:
    scope: local
    overrides:
      infrastructure:
        db: {scope: shared}
        kafka: {scope: shared}
```

Check the result with `ws -p shared-data status --json`. The API returns `public_url` when present and falls back to `url`. Clients connect directly to the database and Kafka. Configure network access, permissions and credentials separately for each service. For Kafka, set client-reachable broker addresses in [advertised.listeners](https://kafka.apache.org/41/configuration/broker-configs/). For PostgreSQL, check [listen_addresses](https://www.postgresql.org/docs/current/runtime-config-connection.html).

## Check a connection

1. Run `ws server status` on the publishing machine. Check the URL, mode and token status.
2. Run `ws -p shared-data status --json` on the client. Look for the shared scope and the advertised database address.
3. If the address is correct but an application cannot connect, check that the service itself accepts connections from the client. The snapshot server does not proxy traffic.

To stop sharing immediately, run `ws server disable`. Rotate a lost key in Admin and update each client. Keep the dashboard URL private even when sharing a snapshot.
