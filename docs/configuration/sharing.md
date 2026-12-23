# Share a read-only snapshot

Use the Admin tab or `ws admin` to manage access to `GET /api/v1/snapshot`. Run `ws ui` on the server. The dashboard and controls stay on 127.0.0.1. A dedicated API port publishes only local resource status, health checks and endpoints. Requests require the `Authorization: Bearer <token>` header. Publication is disabled in the example.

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
ws admin status     # Show settings and token availability
ws admin generate   # Replace any existing token immediately
ws admin enable     # Allow authenticated reads
ws admin disable    # Block access and keep the token
ws admin revoke     # Revoke the token
ws admin reset      # Restore the YAML mode and keep the token
```

Save the new token immediately. It is shown only once. For the snapshot API, `~/.ws-ui/` stores only the token hash and local mode override for this configuration. Changes made in Admin or the CLI persist across restarts until `reset`. Access remains closed when the server is enabled without a token.

For compatibility, the process environment variable `WS_PEER_KEY` overrides the generated key and blocks generation and revocation while set. It also enables publication if neither YAML nor a local override sets the mode. Use the same environment for the CLI and dashboard. Restart the dashboard after changing the variable or YAML.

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

1. Run `ws admin status` on the publishing machine. Check the URL, mode and token status.
2. Run `ws -p shared-data status --json` on the client. Look for the shared scope and the advertised database address.
3. If the address is correct but an application cannot connect, check that the service itself accepts connections from the client. The snapshot server does not proxy traffic.

To stop sharing immediately, run `ws admin disable`. To replace a lost token, run `ws admin generate` and update each client. Keep the dashboard URL private even when sharing a snapshot.
