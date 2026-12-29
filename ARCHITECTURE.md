# Workstation architecture

Workstation resolves a versioned YAML description into a set of resources for each workspace. The Rust binary serves the CLI, a local dashboard and a multi-workspace Portal. Every project uses the same YAML loader, resource graph, runtime and snapshot contract.

[Getting started](README.md) | [Configuration example](config/config.example.yaml) | [Workspace schema](assets/workspace.schema.json)

## 0. Reading guide

| Question | Starting point |
|---|---|
| Which workspace does the CLI open? | [Command line](src/application/cli/run.rs) |
| Which requests may change a resource? | [Axum API](src/application/kernel/router.rs) and [application cases](src/application/cases/workspaces/execution.rs) |
| How do profiles affect dependencies? | [Domain model](src/libs/workspaces/src/entities/workspace.rs) |
| Which variables reach a child process? | [Environment](src/infrastructure/src/environment/context.rs) |
| How does a service stop? | [Runtime](src/infrastructure/src/runtime/lifecycle.rs) |
| Where does a dashboard subscription start? | [WebSocket adapter](src/application/handlers/socket.rs) and [operation hub](src/application/handlers/live/hub.rs) |
| How does Portal reach a workspace? | [Portal registry](src/application/portal/records/registry.rs) and [execution engine](src/application/portal/engine/) |
| Who starts and supervises a server? | [Background lifecycle](src/application/lifecycle/background.rs) and [supervision](src/infrastructure/src/supervision/) |
| Why did a queued Portal operation fail? | [Admission](src/application/portal/operations/admission.rs) and [runner](src/application/portal/operations/runner.rs) |
| What survives a Portal disconnect? | [Offline view](web/src/portal/OfflinePortal/) and [snapshot projection](web/src/model/portal.mjs) |
| What can I test without Docker? | [CLI tests](tests/workstation/) |

## 1. Principles

1. Transports parse arguments or requests and render outcomes. One application case decides which operation to perform.
2. The domain owns resource identities, dependency traversal, profile resolution and access decisions. It operates on validated data without I/O.
3. Infrastructure provides workspace I/O and Portal storage. The application coordinates those adapters and owns the HTTP servers, browser sessions and Portal connections.
4. The server checks each target, including dependencies and named actions. UI controls reflect those decisions.
5. Configuration, runtime state and browser preferences have separate owners. The embedded example runs in read-only preview without project credentials or a running stack.

## 2. Package topology

The root [Cargo manifest](Cargo.toml) defines the Rust 2024 workspace, shared dependencies, the `workstation` library and the `ws` binary. The application links the domain crates with configuration and infrastructure adapters.

```text
src/
  application/             Root package
    main.rs, lib.rs        Tokio entry point and library facade
    cli/                   Clap commands, output and dashboard startup
    lifecycle/             Shared process, browser and supervision commands
    browser/               Local browser pairing and session routes
    kernel/                Axum router, request guards and publication
    handlers/              HTTP and WebSocket adapters, live operations
    cases/                 Workspace execution and server administration
    portal/
      cli/, transport/     Portal commands and listener setup
      mcp/
        transport/         Stdio bridge, private socket and session loop
        protocol/          JSON-RPC replies, tool schemas and elicitation
        cases/             Workspace access, queries and confirmed restart
        projections/       Public resource fields and log diagnostics
      access/              Authentication and grants
      records/             Workspace registry and history projections
      types/               Settings, lifecycle, caller and agent handles
      scheduling/          Bounded queues and workspace notifications
      operations/          Admission, approval, queue and results
      engine/              Local, direct peer and outbound agent execution
  config/src/              YAML loader, schema validation and source locations
  libs/
    workspaces/src/        Resource graph, profiles and control policy
    authorization/src/     Roles, grants and access decisions
    portal/src/            Portal operation rules and shared protocol values
  infrastructure/src/
    providers/             Workspace state and path resolution
    storage/               Selections, server settings and activity
    environment/           Launch variables and endpoint substitution
    runtime/               Process groups, Compose, health checks and logs
    progress/              Operation events and cancellation
    log_capture.rs         Child process output capture
    peer/, ssh.rs          Peer API client and SSH execution
    portal/                Encrypted Portal records and SQL migrations
    supervision/           Per-user launchd and systemd jobs
assets/                    Build script, embedded schema and starter YAML
config/                    Example workspace
web/                       React clients, frontend tooling and browser tests
tests/                     CLI, dashboard API and integration fixtures
```

Each arrow below points from a Cargo package to a direct workspace dependency. The root package links all five member crates.

```text
workstation    -> infrastructure, config, workspaces, authorization, portal-domain
infrastructure -> config, workspaces
config         -> workspaces
portal-domain  -> workspaces
```

`workspaces` and `authorization` have no dependencies on other workspace crates. The application combines authorization decisions with Portal rules. The [Portal domain](src/libs/portal/Cargo.toml) shares workspace operation types. The [infrastructure crate](src/infrastructure/Cargo.toml) uses configuration loading to assemble workspace state.

The next diagram follows a local request at runtime. The dashboard crosses a socket boundary. The CLI and local Portal engine call Rust functions directly.

```mermaid
flowchart LR
  CLI[Clap] --> Cases[Workspace cases]
  Dashboard[React dashboard] --> Axum[Axum handlers] --> Cases
  Portal[Portal engine] -->|Local workspace| Cases
  Cases --> Domain[Resource graph and policy]
  Cases --> Runtime[Runtime adapters]
  Runtime --> Process[Process groups]
  Runtime --> Compose[Compose]
  Runtime --> SSH[SSH]
```

## 3. Modules and files

### Rust

[main.rs](src/application/main.rs) routes the internal [log capture](src/infrastructure/src/log_capture.rs) invocation directly to the capture loop. Other invocations start the CLI under Tokio. [lib.rs](src/application/lib.rs) defines the application modules and exposes the library facade. Within a module, `mod.rs` declares the implementation files and re-exports the public entry points. For example, [workspace cases](src/application/cases/workspaces/mod.rs) expose `execute` and `switch_profile` while keeping preparation, permissions and report construction internal.

The kernel supplies a publication callback when constructing [dashboard state](src/application/handlers/app.rs). Handlers call this port after administrative changes. Both transports use [workspace commands](src/application/cases/workspaces/types/workspace_command.rs) for operation flags. Portal and dashboard startup share [lifecycle commands](src/application/lifecycle/).

The [workspaces crate](src/libs/workspaces/src/) separates three concerns.

| Module | Responsibility | Example |
| --- | --- | --- |
| `entities/` | Resolved resources, relationships and behavior | [Workspace](src/libs/workspaces/src/entities/workspace.rs) orders dependencies. |
| `transfers/` | Values exchanged across boundaries | [Selection](src/libs/workspaces/src/transfers/selection.rs) carries profile and binding choices. |
| `storage/` | Contracts for reading and saving domain state | [SelectionStore](src/libs/workspaces/src/storage/selection.rs) has a [local implementation](src/infrastructure/src/storage/selection.rs). |

[ApplicationState](src/infrastructure/src/providers/application_state.rs) assembles the validated document, paths, variables, mode, profile and selection store. The domain builds a typed graph from these inputs. Method-specific settings remain validated JSON until the relevant adapter consumes them.

### Dashboard

[main.jsx](web/src/main.jsx) mounts the standalone dashboard and [portal.jsx](web/src/portal.jsx) mounts Portal. Both bundles use the same UI kit. Portal also embeds workspace views through its [workspace adapter](web/src/api/portalWorkspace.mjs).

| Directory under `web/src` | Responsibility |
| --- | --- |
| `app/` | Dashboard shell, navigation and browser login |
| `pages/` | Resource list, details, map, environments and administration |
| `portal/` | Multi-workspace navigation, inventory, activity and access management |
| `features/` | Resource controls, logs, operation progress, activity history and [Portal workflows](web/src/features/portal/) |
| `ui/` | Shared controls, dialogs, navigation and layout primitives |
| `hooks/` | React state, subscriptions, storage and request orchestration |
| `model/` | Domain values, data transformations and display rules |
| `api/` | Session exchange, HTTP and WebSocket clients, request correlation and reconnection |
| `i18n/` | Language selection, message formatting and translation catalogs |

#### Components and styles

Pages compose features and shared controls. Features can use hooks and UI components without importing pages or the app shell. Hooks connect views to transport and model code. The UI kit receives labels and callbacks from its callers, so the same controls work with dashboard and Portal permissions. A component directory contains its JSX and optional local stylesheet, as in [ResourceList](web/src/pages/resources/ResourceList/). Modules without JSX use `.mjs`. Both bundles inject [global.mjs](web/src/ui/styles/global.mjs) before component styles.

#### CSS custom properties

[Tokens](web/src/ui/styles/tokens.css) on the document root provide semantic colors, typography, spacing and control dimensions. Dialogs mounted outside the React root inherit the same values. Component styles own local geometry and responsive breakpoints.

#### Dashboard theme

[ThemeProvider](web/src/ui/ThemeProvider/ThemeProvider.jsx) applies the `ws.theme` preference to the document root. System mode follows the browser's color scheme. The log viewer keeps its terminal palette across themes.

#### Language selection

The [locale store](web/src/i18n/locale.mjs) notifies React subscribers when the language changes. Views translate message keys and diagnostic parameters at render time, preserving the current connection and subscriptions.

#### Import paths

[Package imports](web/package.json) map layer aliases to files. For example, `#ui/Drawer` resolves to `web/src/ui/Drawer/Drawer.jsx` and `#model/workspace` to `web/src/model/workspace.mjs`. The [editor configuration](web/jsconfig.json) selects bundler resolution for source and tests.

#### Import order

[ESLint](web/eslint.config.mjs) groups imports by dependency and application layer. Styles load last within a component. Their relative order matters because both bundles use a global CSS cascade.

#### Automatic formatting

The [import rule](web/tooling/import-paths.mjs) normalizes module paths. [Prettier](web/.prettierrc.json) handles formatting. The [development guide](docs/development.md) describes the build and checks.

## 4. Request path

For `ws -p alternate up api`, the manager starts the selected service and its required dependencies. A dashboard start follows the same path after the transport boundary.

1. [CLI dispatch](src/application/cli/run.rs) selects the document, profile and command. For browser requests, the [router](src/application/kernel/router.rs) checks the listener and the [socket handler](src/application/handlers/socket.rs) authenticates the session before dispatch.
2. [Workspace requests](src/application/cases/workspaces/requests.rs) acquire the workspace lock for mutations. Reads can proceed independently.
3. [Execution](src/application/cases/workspaces/execution.rs) validates the operation and targets, resolves the graph and applies the caller's access rules. Local, peer and Portal calls carry distinct access contexts.
4. [Preparation](src/application/cases/workspaces/preparation.rs) and [operation execution](src/application/cases/workspaces/operations.rs) coordinate the runtime adapters. The CLI renders the result. The dashboard receives progress events and a response correlated with its request.

For example, if `api` requires a healthy remote database, the manager checks the peer snapshot before starting `api`. An unhealthy database produces `dependency_unhealthy` and prevents the start. An optional dependency does not impose that health requirement.

The dashboard authenticates in the first `/ws` frame. Status and log requests establish subscriptions. The [hub](src/application/handlers/live/hub.rs) tracks the active operation, cancellation flag and event history. Reconnecting by operation ID resumes progress without repeating or cancelling a mutation.

### Background servers

The dashboard and both Portal modes share a [background lifecycle](src/application/lifecycle/background.rs). A private Unix socket identifies the instance, reports readiness and handles shutdown. Optional [supervision](src/infrastructure/src/supervision/) runs the same foreground command under launchd or systemd. The [lifecycle tests](tests/dashboard/supervision.rs) distinguish configuration from process state. `daemon enable` configures recovery for future starts. It leaves a stopped server stopped. Start, stop and restart preserve that setting. `daemon disable` stops the daemon and removes the setting. Stopping the UI leaves workspace services running.

### Peer access

A [peer](docs/configuration/sharing.md) publishes local resources through `GET /api/v1/snapshot`. The separate network listener requires TLS and serves only snapshot and resource routes. The dashboard stays on loopback. Peers check the expected host, reject browser origins and never relay requests.

The legacy bearer key grants status access only. Named keys grant specific operations on specific resources. `POST /api/v1/resource` checks the grant again under the workspace lock. The target must be one local ID. Dependencies remain read-only. The [peer client](src/infrastructure/src/peer/) matches the configured instance, resource kind and ID before using remote endpoints.

## 5. Domain and resources

A resource belongs to services or infrastructure. A service uses its ID and infrastructure uses `i:<id>`. An unqualified lookup prefers services. Display names and exact dependency tags are separate from IDs. The UI can search a fragment of a tag. Dependency expansion requires a full match.

Manual bindings take priority over profile overrides, followed by profile scope and workspace defaults. A remote scope never falls back to a local command. A local resource can select a foreground process, a Compose service set or a one-shot command. The resolver checks references, method restrictions, cycles and container targets. A depth-first traversal produces a deduplicated order. Required edges propagate from the requested roots. An unavailable optional branch may be skipped.

[Placement](src/libs/workspaces/src/entities/placement.rs) describes where and how a resource runs. [Resource](src/libs/workspaces/src/entities/resource.rs) decides which operations that placement permits. The [workspace](src/libs/workspaces/src/entities/workspace.rs) resolves the selected graph and computes required dependencies and execution order.

## 6. Operational patterns

### 6.1. Composition and validation

The [loader](src/config/src/loader.rs) resolves each `!include` relative to its containing file, rejects cycles and applies YAML merge keys. A sibling local override merges maps recursively and replaces other values. Source locations follow fields through composition so [schema errors](src/config/src/schema_errors.rs) can identify the file, line and field in the original input.

### 6.2. Access and execution

Read-only is the default. Scope and control restrictions also apply to named actions. Restart requires both start and stop rights. Read-only dependencies are probed. The [scheduler](src/application/cases/workspaces/parallel/schedule.rs) runs independent steps in parallel. Stop reverses dependency order and checks for running consumers outside the selection.

The [runtime](src/infrastructure/src/runtime/) tracks Unix process groups by leader PID and start time and verifies identity before signaling. Compose targets explicit projects, files and services. [SSH](src/infrastructure/src/ssh.rs) runs configured scripts remotely. Only trusted workspace configuration supplies shell commands. Browser requests select configured IDs and actions.

### 6.3. Environment and secrets

The [environment adapter](src/infrastructure/src/environment/context.rs) combines system and inherited keys with workspace, profile, control and CLI values. Dependencies can expose named variables through `provide`. Endpoint substitution uses `env.endpoint_vars`, which defaults to `env.public`. Private names take precedence. The [dashboard snapshot](src/application/cases/workspaces/snapshot.rs) and [peer publication](src/application/cases/workspaces/publication.rs) select their output fields explicitly. A new YAML field stays internal until a projection exposes it. Peer publication filters out remote resources to prevent relaying.

### 6.4. Errors and concurrency

Dashboard diagnostics carry a stable code, parameters and an optional cause. The CLI formats errors in English. Logs retain raw text. Blocking work runs outside the socket loop. Cancellation stops active command groups and unwinds newly started resources in reverse dependency order. Existing Compose groups survive cancellation. Hook side effects cannot be rolled back.

## 7. Identity and state

| Scope | Identity and lifetime |
| --- | --- |
| Workspace | The canonical configuration path selects a directory under `var/ws/`. Resource IDs identify PID records and logs. |
| Selection | The local store atomically saves profile and binding changes. Preview keeps selections in memory. |
| Operation | A server-generated UUID identifies progress and results. The dashboard archives completed activity per workspace. |
| Browser | The dashboard and Personal Portal register a public key per configuration and port. The browser keeps its non-exportable private key in IndexedDB and signs a fresh challenge for a session. |

An explicit profile overrides the saved selection, which overrides the configured default. Selecting a profile leaves running processes alone. A [profile switch](src/application/cases/workspaces/requests.rs) resolves the destination before stopping anything and holds one lock across stop, selection and start. A failed stop retains the original selection. A failed start leaves the destination selected for inspection.

## 8. Configuration evolution

The manager accepts version 1. The [schema](assets/workspace.schema.json) defines the document shape. [Domain validation](src/libs/workspaces/src/entities/validation.rs) checks relationships between resources. The [starter](assets/workspace.yaml) and [read-only example](config/config.example.yaml) serve different purposes. The [editor schema module](src/config/src/editor_schema.rs) checks and updates YAML Language Server directives without reserializing the document.

## 9. Quality and delivery

[Cargo](Cargo.toml) runs [assets/build.rs](assets/build.rs) to bundle both React clients and embed their JavaScript and CSS in the binary. The binary also contains the HTML shells and example configuration.

[CLI fixtures](tests/workstation/) exercise temporary workspaces. [Dashboard tests](tests/dashboard/) cover the HTTP and WebSocket boundaries. [Browser scenarios](web/tests/browser/) exercise the embedded clients. The [standard checks](justfile) include [Rust syntax and dependency tests](src/application/architecture/suite.rs), [layout tests](web/tooling/architecture.test.mjs), library tests, documentation checks and web tests. [CI](.github/workflows/ci.yml) runs golden scenarios separately. The [nightly workflow](.github/workflows/nightly.yml) adds integration and Portal suites. The [development guide](docs/development.md) covers builds, checks and releases.

## 10. Compatibility and limits

Workspace discovery checks `-c PATH`, then `./workspace.yaml`, then `~/.config/workstation/workspace.yaml`. Only `--example` selects the embedded preview. Local process tracking requires Unix. Project-specific integrations use YAML hooks and named actions. The peer protocol and SSH controls are independent ways to reach a remote resource.

## 11. Recipes

### Add a module

Start with the owner of the decision. A new workspace rule belongs alongside the resource or graph it evaluates. A case supplies external facts and coordinates effects. For a new persistence requirement, follow `SelectionStore` from the domain contract to its infrastructure implementation and the provider that selects it. Expose the entry point through the parent module.

A separate crate makes sense when Cargo should enforce a new dependency boundary. Register it in the [workspace manifest](Cargo.toml) and give it only the dependencies it needs from the graph in section 2.

### Add a resource

A configured resource starts in [workspace YAML](docs/configuration/README.md). For a new control method, the relevant boundaries are the schema, [control method](src/libs/workspaces/src/entities/control_method.rs), placement validation and the corresponding runtime adapter.

### Add an operation

Trace an existing [operation](src/libs/workspaces/src/entities/operation.rs) through resource permissions, the workspace case and its CLI and socket callers. Portal and peers make separate access decisions before dispatch.

### Diagnose a startup failure

Follow the selected placement, required dependencies, launch environment and readiness probe in that order. [Activity and logs](docs/usage/dashboard.md#diagnose-a-failed-start) show the last completed stage and the failing resource.

## 12. Contract changes

The YAML schema, CLI arguments and socket messages have separate consumers. [Documented command tests](src/application/cli/documentation.rs) parse examples with Clap. [Portal enum tests](src/application/portal/enum_tests.rs) compare Rust wire values with the web model. The [Portal API](assets/portal.openapi.json) and [WebSocket schema](assets/portal.ws.schema.json) describe the public routes and messages.

### Environment selection and resource details

A saved binding changes placement for one resource in one profile. `bindings_changed` invalidates cached placement without sending resource data. List and map filters affect only the view.

Runtime inspection and [variable disclosure](docs/usage/dashboard.md#inspect-launch-variables) are one-shot requests for one resource in the active profile. The workspace case rejects preview and peer resources. Portal also [checks grants](src/application/portal/engine/policies/commands.rs) for the target. Revealing a named value requires recent authentication and both `variables` and `reveal` permissions. The [launch metadata case](src/application/cases/workspaces/launch.rs) separates variable names and sources from values. Revealed values stay out of activity history and peer snapshots.

## Portal

`ws portal` dispatches before workspace discovery. [Personal and Team](docs/portal/README.md) use separate listeners, identities and state directories. The [HTTP handler](src/application/portal/transport/api.rs) authenticates requests before [routing](src/application/portal/transport/routing.rs). Workspace IDs scope operations and subscriptions. [Authorization](src/libs/authorization/src/) gives explicit denials precedence. [Operation rules](src/libs/portal/src/) determine confirmation and approval.

### Local MCP clients

The [stdio bridge](src/application/portal/mcp/transport/bridge.rs) connects to
the running Portal through its private Unix socket. The [session](src/application/portal/mcp/transport/session.rs)
dispatches [tools](src/application/portal/mcp/protocol/tool.rs) to one registered
local [workspace](src/application/portal/mcp/cases/workspace.rs). Each read
checks current access before projecting [visible data](src/application/portal/mcp/projections/resources.rs).

[Restart](src/application/portal/mcp/cases/restart.rs) checks for an existing
operation before requesting confirmation through the session. The
[delegation policy](src/application/portal/engine/policies/delegation.rs)
calculates dependency permissions for the prompt and checks them again during
admission and execution. The [command policy](src/application/portal/engine/policies/commands.rs)
combines profile and target checks before building the agent command.

### Identity and execution

Personal shares the dashboard's browser pairing mechanism. Team can authenticate through [OIDC](src/application/portal/access/oidc.rs). For local development, HTTP is accepted only on `127.0.0.1` or `[::1]`. HTTP provider endpoints must match the issuer origin, including the port.

1. [Admission](src/application/portal/operations/admission.rs) resolves the caller's registry entry and validates the request. The actor, workspace and request ID identify a submission. A retry with the same payload returns the existing record. Reusing the ID with a different payload produces a conflict.
2. The [engine](src/application/portal/engine/execution/dispatch.rs) checks the selection before admission. A failed preflight records a denial. A busy workspace rejects new work unless the caller requests queuing. Accepted operations start pending or awaiting approval.
3. The [scheduler](src/application/portal/scheduling/scheduler.rs) orders active tickets by workspace. A channel signals queue changes and each ticket has an expiry deadline. The [runner](src/application/portal/operations/runner.rs) authenticates the caller again when the operation reaches its turn. It reloads the registry entry and checks its revision before dispatch. A changed entry fails the pending ticket before execution. The runner checks eligibility again under the scheduler lock before recording a start. Loss of a dispatched command result yields an unknown outcome.
4. The [local engine](src/application/portal/engine/execution/local.rs) takes the workspace lock for writes and checks the current profile and revision before calling the shared cases. A [local batch](src/application/portal/scheduling/batch.rs) allows separately authorized commands on released targets. Direct API peers enforce their own grants. A reverse connection carries structured commands to an outbound agent for one registered workspace. Personal resumes that agent only for its original path and mode.

The [progress observer](src/application/portal/scheduling/progress.rs) tracks live resource stages and waits for the [notification drawer](web/src/features/portal/Notifications/Notifications.jsx).

[Portal storage](src/infrastructure/src/portal/) uses SQLx with SQLite or PostgreSQL. Authenticated encryption binds records to their kind and ID. The [blocking adapter](src/infrastructure/src/portal/blocking.rs) bounds synchronous settings and revision work. Downloads stream encrypted backups from disk. The in-memory scheduler assumes one active server per database. Pending commands are never replayed after a restart. See [Portal operations](docs/portal/operations.md).

### Browser state and offline access

The optional offline view has two independent data sources. The [shell cache](web/src/api/portalShell.mjs) stores the public HTML, JavaScript and CSS. The [service worker](web/portal-worker.js) tries the network first and falls back to those files on network errors or server failures. API calls and requests with an Authorization header bypass the cache.

[Portal](web/src/portal/Portal/) composes the active page and [drawer](web/src/portal/PortalDrawers/). Each drawer instance owns its form and requests. [Draft guards](web/src/hooks/useDraftGuard.mjs) coordinate dismissal and navigation with the shared confirmation dialog. The [configuration editor](web/src/hooks/usePortalConfig.mjs) reloads the saved revision before allowing further edits.

[usePortal](web/src/hooks/usePortal.mjs) combines [preferences](web/src/hooks/usePortalPreferences.mjs) and [polling](web/src/hooks/usePortalPolling.mjs). [Portal feeds](web/src/api/portalFeeds.mjs) keep operations, organizations and notifications separate so a transient error can leave the last successful result visible with a retry action.

The [snapshot store](web/src/hooks/portalSnapshots.mjs) saves a [limited summary](web/src/model/portal.mjs) when offline access is enabled and the applicable cache lifetime is positive. It includes workspace and profile identity, service names, titles, state, health, kind and dependencies. Endpoints, credentials and launch values stay out of the summary. The [offline view](web/src/portal/OfflinePortal/) displays saved state without issuing operations.
