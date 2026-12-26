# Workstation roadmap

## First

- [x] **Portal** - Manage personal and team workspaces in one place. Switch between them without restarting services.
- [x] **Single sign-on (SSO)** - Use your company account for shared workspaces. Personal workspaces stay private and work without sign-in.
- [x] **Users and permissions** - Choose which services each user or group can view, restart or read logs from.
- [x] **Activity history** - See who changed what, when and whether it worked.
- [ ] **Git branches** - See the current branch, commit and local changes. Open the branch on GitHub, GitLab or Forgejo.
- [ ] **Running version** - Compare the running build with your local checkout when the build's commit is known.
- [x] **Offline mode** - View the last known status and update time for unreachable servers. Keep managing local services.

## Next

- [x] **Server inventory** - Find servers by environment, platform or availability. View their services, health and shared configuration in read-only mode.
- [ ] **Branch switching** - Run one service from another branch without touching your uncommitted work.
- [ ] **Builds** - Download a verified binary from GitHub, GitLab, Forgejo or S3, or build the selected commit locally.
- [ ] **Automatic rollback** - If the new build fails its health check, try to restore the previous version and report the outcome.
- [ ] **MCP server** - Let an assistant inspect dependencies, diagnose failures and restart services with your approval and permissions.
- [ ] **External notifications** - Choose which Portal events to send to webhooks, Telegram or Slack for each workspace.

## Later

- [ ] **Vault integration** - Resolve Portal secrets from HashiCorp Vault with scoped access and rotation.
- [ ] **Server reservations** - Enable bookings per server. Reserve a time slot, extend it or release it early.
- [ ] **Exclusive control** - During a booking, only the holder and that server's admins can manage it. Everyone else keeps their usual viewing access.
