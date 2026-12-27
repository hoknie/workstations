# Team access

Run `ws portal process serve` on the team host. On the first interactive start with
an empty user directory, copy the private setup link from the terminal.
For a background server, run `ws portal access recover` on that host.

**Open the link within ten minutes.** Whoever completes sign-in with it
becomes an owner. Keep the link and server logs private.

## Connect your identity provider

1. Register a client for the authorization code flow with PKCE (S256). Use the
   exact callback URL shown during setup, for example
   `https://portal.example.org/api/portal/callback`.
2. Enter the HTTPS issuer, client ID and optional client secret. Portal checks
   discovery and saves these settings encrypted on the host. You can also set
   `oidc` in [portal.yaml](../../config/portal.example.yaml). YAML takes precedence.
   Keep secrets in environment variables or protected files.
   For local development only, HTTP is accepted on `127.0.0.1` and `[::1]`.
   Each HTTP endpoint must use the issuer's exact origin, including its port.
3. Sign in with the intended owner account. The provider must sign ID tokens
   with RS256, PS256 or ES256. Confidential clients use HTTP Basic authentication.

If the link expires, run `ws portal access recover` on the same host with the same
configuration. This replaces the previous link. Completing recovery grants the
signing account the owner role. To change a YAML-managed owner, edit YAML.

## Give someone access

Invite a teammate by email and share the one-time link privately. It expires
after seven days by default. The provider must confirm the exact email address.
For a preconfigured user, use the provider's stable subject (`sub`) as the user ID.

By default only invited or registered users can enter. With `auto_join: true`,
any user of the configured issuer can join and immediately inherit matching
group permissions. Check external group mappings before enabling this option.

## Which role should I choose?

| Role | Typical use |
| --- | --- |
| `viewer` | Check status, servers and resource placement. |
| `developer` | Investigate a problem using logs, runtime details and history. |
| `operator` | Start, stop or restart services, run tasks and switch profiles. |
| `auditor` | Review activity and the audit log. |
| `admin` | Manage access, approvals and backups. Editing workspace configuration and revealing secrets need separate grants. |
| `owner` | Manage everything, including sensitive configuration. |

For a narrower role, specify exactly which resources it covers.
This example lets engineering members inspect
and restart the sandbox API. They can see the database but cannot restart it or
read its logs, even if another role allows those actions.

```yaml
groups:
  - id: backend
    external: [engineering]
    roles: [sandbox-api]
roles:
  - id: sandbox-api
    grants:
      - {workspace: sandbox, profile: dev, resource: api, allow: [view, logs, restart]}
      - {workspace: sandbox, profile: dev, resource: "i:db", allow: [view], deny: [logs, restart]}
```

Omitted selectors match everything. Permissions from the user, groups and roles
combine. A matching deny always wins. Everything else needs an explicit allow.
For a named task use `action:build`. YAML entries override stored entries by ID
and can only be changed in YAML.

## Revoke access or rotate credentials

- Disable a user to end their sessions. Portal checks policy on each request.
  Provider group claims refresh on sign-in, so revoke active sessions after
  removing someone from an external group.
- A session normally lasts 24 hours, with a two-hour idle timeout. Access changes
  require a sign-in within the last 15 minutes. A personal Portal pairing code
  lasts two minutes. Revoking the original session also blocks the paired one.
- For automation, issue a scoped service token and copy it once into a secret
  store. Send it as an HTTP Bearer credential. Tokens expire after 30 days by
  default. Rotation immediately invalidates the previous value. To avoid downtime
  an owner can issue another token for the same account before revoking the old one.
