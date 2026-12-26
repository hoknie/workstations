# Workstation architecture

Workstation resolves a versioned YAML description into a set of resources for each workspace. The Rust binary serves the CLI, a local dashboard and a multi-workspace Portal. Every project uses the same YAML loader, resource graph, runtime and snapshot contract.

[Getting started](README.md) | [Configuration example](config/config.example.yaml) | [Workspace schema](assets/workspace.schema.json)

## 0. Reading guide

| Question | Starting point |
|---|---|
| Which workspace does the CLI open? | [Command line](src/application/cli/run.rs) |
| Which requests may change a resource? | [Axum API](src/application/kernel/router.rs) and [application cases](src/application/cases/workspaces/execution.rs) |
| How do profiles affect dependencies? | [Domain model](src/libs/workspaces/src/entity/workspace.rs) |
| Which variables reach a child process? | [Environment](src/infrastructure/src/environment/context.rs) |
| How does a service stop? | [Runtime](src/infrastructure/src/runtime/lifecycle.rs) |
| What can I test without Docker? | [CLI tests](tests/workstation/) |

## 1. Principles

1. Transports parse arguments or requests and render outcomes. One application case decides which operation to perform.
2. The domain owns resource identities, dependency traversal, profile resolution and access decisions. It operates on validated data without I/O.
3. Infrastructure owns filesystem, process, network and SSH interactions. The application controls their order.
4. Check access on each resource, including dependencies and named actions. Disabled buttons communicate the decision to the user.
5. Keep configuration, process state and browser state separate. Reading the example must work without credentials, Docker or a running project.

## 2. Package topology

The root [Cargo manifest](Cargo.toml) declares the Rust 2024 workspace, shared dependency versions, the `workstation` library and the `ws` binary. Domain crates live in `src/libs`. Cargo enforces their dependency direction.

```text
src/
  application/
    main.rs, lib.rs       Tokio bootstrap and public facade
    cli/                  Clap arguments, output, dashboard startup
    kernel/               Axum routes, request guards
    handlers/             HTTP and WebSocket transport adapters
    cases/                Workspace operations and snapshots
  config/src/             YAML loading, merge and schema validation
  libs/workspaces/src/
    entity/               Resource policy and workspace graph
    dto/                  Selection and binding values
    storage/              SelectionStore contract
  infrastructure/src/
    providers/            Application state assembly
    storage/              Preview and file-backed selections
    environment/          Environment and endpoint substitution
    runtime/              Compose and process lifecycle
    peer/, ssh.rs         Remote snapshots and SSH execution
config/                   Starter workspace and read-only example
web/                      React dashboard and node tests
tests/                    Isolated CLI scenarios
```

```mermaid
flowchart LR
  CLI[Clap] --> Cases
  React --> Axum --> Cases
  CLI --> Config --> Workspaces
  Cases --> Workspaces
  Cases --> Infrastructure --> Workspaces
  Infrastructure --> Config
```

## 3. Modules and files

### Rust

- Keep `lib.rs` and `mod.rs` limited to declarations and re-exports. Bootstrap in `main.rs`. Group related files by responsibility. Keep public facades small and implementation details private to their parent.
- Give each type or trait its own file. Keep its constants and trait implementations together. Split large inherent implementations by concern, as in [runtime](src/infrastructure/src/runtime/). Keep free functions in separate, focused modules.
- Keep Rust files and functions within 300 lines, including fixtures. [The layout check](web/tooling/architecture.test.mjs) runs in `just check`. Review types with more than seven fields for natural groups. Keep flat wire DTOs when grouping would change decoding or unknown-field rejection.
- Keep I/O in adapters and pure rules in domain crates. [Placement](src/libs/workspaces/src/entity/placement.rs) holds resolved controls. [Resource](src/libs/workspaces/src/entity/resource.rs) decides which operations they allow. Cases coordinate preparation, execution and cleanup.
- Use descriptive names. Preserve CLI help, public contracts and safety comments. Cover subtle behavior with named tests. Keep expensive probes out of the socket event loop.

Keep the transport input separate from the resolved resource. The domain uses structured Rust types for the graph and retains validated JSON values for method-specific settings. Project only display fields into snapshots. Adding a YAML property must never automatically expose it over HTTP.

### Dashboard

[main.jsx](web/src/main.jsx) handles the session token and React mounting. Keep the HTML shell and npm manifests at the web root. Cargo watches the entire source tree and embeds the bundled assets.

| Directory under `web/src` | Responsibility |
|---|---|
| `app/` | Navigation, page composition, shared dialogs and global styles |
| `pages/` | Resource list and detail, map and administration screens |
| `features/` | Resource controls, log views, operation progress and activity history |
| `ui/` | Generic components independent of workspace data |
| `hooks/` | React state, subscriptions, browser storage and request orchestration |
| `i18n/` | Dashboard language selection and UTF-8 translation catalogs |
| `model/` | Pure data transformations and display rules |
| `api/` | WebSocket transport, request correlation and reconnection |

Compose pages from features and generic UI. Keep features independent of pages and the app shell. Hooks can use the model and transport without importing views. Keep the model independent of React and browser state.

#### Components and styles

Give each component and page a directory named after its exported component. Keep one component per JSX file. For example, [ResourceList](web/src/pages/resources/ResourceList/) owns `ResourceList.jsx` and `ResourceList.css`. Use `.mjs` for modules without JSX.

Import local styles from the component. Keep media queries with the rules they adapt and put styles shared by siblings in their nearest common directory. Omit the stylesheet if the component has no styles of its own.

The CSS cascade is global. The [esbuild command](web/package.json) injects [global.mjs](web/src/ui/styles/global.mjs) before the component tree. It loads [tokens.css](web/src/ui/styles/tokens.css), `base.css`, `shared.css`, `layout.css`, `forms.css`, `filters.css` and `page-sheet.css` in that order. Cargo embeds the resulting `app.css`. Node rendering tests skip CSS, so check layout changes in the browser.

#### CSS custom properties

Define shared values once on `:root` in [tokens.css](web/src/ui/styles/tokens.css). All pages, features and UI components inherit them, including dialogs and tooltips mounted outside the app root.

- Choose colors by purpose. Use `--surface`, `--ink`, `--sub`, `--accent` and the status pairs such as `--success` and `--success-bg`. Keep literal colors, shadows, borders and focus rings in the shared file. Use `var(...)` for SVG colors passed through JSX too.
- Use `--space-*` for gaps, margins and padding. The suffix gives the nominal pixel step. Prefer shared combinations such as `--control-padding`, `--compact-padding` and `--panel-padding`. Reserve space for hover and keyboard focus in the resting layout so interaction never moves content.
- Reuse `--control-*`, `--icon-*`, `--tile-*` and `--radius-*` by role. Use `--text-*`, `--font-*`, `--weight-*` and `--leading-*` for typography. Derive related sizes with `calc()` so changing one value keeps dependent elements aligned.
- Keep component-specific geometry such as grid tracks and map bounds in the owning stylesheet. Use scoped custom properties for repeated local measurements. Keep zero, relative layout units and media query thresholds inline. CSS custom properties cannot supply media query conditions.

[Style tests](web/tests/styles.test.mjs) check the shared import order, variable references and literal values. Verify compact controls and responsive layouts in a browser after changing the scale.

#### Dashboard theme

The theme selector next to the language selector offers System, Light and Dark. [ThemeProvider](web/src/ui/ThemeProvider/ThemeProvider.jsx) applies the header preference to the entire page and dialogs, writes `ws.theme` to local storage and reflects it on the document root. Missing, invalid or inaccessible preferences use System. The browser follows the OS through `color-scheme: light dark` and updates colors without restarting React or the socket.

Pair light and dark colors with `light-dark()` in [tokens.css](web/src/ui/styles/tokens.css). Keep solid button backgrounds separate from text accents and use `--on-solid` for their content. Native controls, dialogs and the map inherit the root scheme. The log viewer keeps its terminal palette in both modes.

#### Language selection

The app subscribes to the current language with React useSyncExternalStore. Keep message keys and raw values in state and translate them during rendering. Language changes must preserve component identity, the socket and active subscriptions.

#### Import paths

Use the [package imports](web/package.json) in both `web/src` and `web/tests/*.test.mjs`. The [editor configuration](web/jsconfig.json) uses the same aliases.

- Use `#` followed by the layer name for cross-directory imports. Reserve `./` for files in the same directory.
- Import components by directory, such as `#ui/Drawer`. Each component group maps the final name to `Name/Name.jsx`. Add a group pattern when introducing another level of nesting.
- Omit `.mjs` from aliases such as `#hooks/useWorkspace` and `#model/workspace`. Register exact module aliases in groups that also contain components.
- Keep the `.css` extension, including for styles imported through aliases.

#### Import order

Separate nonempty groups with one blank line. Keep imports within each group together and leave one blank line before the module body.

1. Put external dependencies in one group, with Node built-ins first, then React and React DOM, then other packages.
2. Group internal imports by layer, following the directory table from `#app` through `#api`. Use a separate group for each layer. Sort imports within a layer by module path, ignoring case. This order governs formatting only.
3. Group same-directory JavaScript imports after the internal layers.
4. Put all styles in the final group, with vendor CSS first, shared styles next and component CSS last. Preserve cascade order within each category.

```jsx
import React from "react";
import { Filter } from "lucide-react";

import { Select } from "#ui/Select";

import { tagMenu } from "#model/workspace";

import "./Sidebar.css";
```

#### Automatic formatting

Run `just web-fix` to apply [ESLint](web/eslint.config.mjs) fixes first, then [Prettier](web/.prettierrc.json). ESLint sorts imports and named bindings. The [import path rule](web/tooling/import-paths.mjs) converts cross-directory paths and long aliases to short package imports when the target exists. Register new aliases in `web/package.json` before using them. Keep the ESLint layer list in sync with the table above.

Prettier uses two spaces, double quotes, semicolons, trailing commas, LF and a target width of 80. Generated assets, installed dependencies and the npm lockfile are excluded. Run `just web-check` for read-only checks. The [UI text rule](web/tooling/ui-text.mjs) checks visible JSX text, accessibility labels, hints, dialogs and static translation keys. Use stable keys such as `t("portal.rotate")` and named placeholders for variable text. Add matching entries to the English, Spanish, Simplified Chinese and Russian catalogs. Write translated text directly in UTF-8. Keep identifiers, paths and raw logs as data. Register new runtime key sets in the [catalog tests](web/tests/i18n.test.mjs). `just check` also verifies catalog completeness, placeholder names and server diagnostics. The [import tests](web/tests/imports.test.mjs) verify the fixes, CSS order and repeatability.

## 4. Request path

For `ws -p alternate up api`, Clap selects the file, profile and command. The loader expands nested `!include` values relative to each containing file, rejects cycles on the active path, resolves YAML merge keys in each file and merges an optional sibling override. Schema validation catches malformed properties before the domain resolves control references. The application selects roots, verifies permissions, prepares runtimes and starts dependencies before consumers.

The dashboard sends a session token in the first `/ws` frame. Interactive launches of the dashboard and personal Portal open the browser with a single-use pairing code in the fragment. The local control socket can also issue one code for manual entry. Each code expires after two minutes or five failed attempts. The browser stores a non-exportable P-256 private key in IndexedDB. Owner-only state records up to 32 public keys per configuration and port. A fresh signed challenge on the exact loopback origin exchanges proof of possession for the current session token. The challenge expires after 30 seconds and is consumed on use. Neither Team nor peer listeners mount the browser routes. Noninteractive clients can still use a private session URL fragment. With `ui.require_key: false` or `--no-key`, the loopback dashboard issues an in-memory token through same-origin `POST /session` on each connection. The snapshot listener never serves this route. Host and Origin must match the loopback listener. Only authenticated clients receive snapshots or operation events. Requests carry a client ID and the same action fields as the compatibility endpoint `POST /api`. A status or logs request also subscribes to changed snapshots. An explicit unwatch stops the log subscription. Background readers use cloned settings and never acquire the operation file lock.

One operation per server owns a server-generated ID and a cancellation flag. Connected clients receive started, progress and finished events. The initiating request also receives a correlated result. Reconnecting clients receive the active operation, including its full event history in order. The client sends the server-generated operation ID in the resume query parameter on reconnect. An authenticated activity request with a matching operation UUID retrieves just the events for one of the last 15 completed operations from a workspace-specific archive. The dashboard atomically replaces its owner-only activity file in `~/.ws-ui` before broadcasting completion. The archive pairs progress events with operation summaries, excluding command results. Authenticated dashboards receive the shared summary index on connection and completion. Full logs load when a row opens. The server keeps the last completed operation in memory and returns its full event history and result only after authentication and an ID match. Disconnects never replay or cancel mutations. Blocking work runs outside the socket loop. The file lock serializes mutations with the CLI. Cancellation stops the current command group and unwinds newly started stoppable resources in reverse dependency order. A previously running Compose group is preserved. Hook side effects cannot be rolled back.

The CLI resolves the loopback port from `--port`, then `ui.port`, then 7310. Zero requests an ephemeral port. In private-link mode an explicitly configured fixed port keeps a stable URL across restarts. Its bearer token lives in a mode-0600 file under the private control directory keyed by canonical workspace path and port. Other launches use a fresh token.

The root manifest selects [assets/build.rs](assets/build.rs) as the Cargo build script. It bundles the dashboard and copies the JavaScript and CSS into `OUT_DIR`. The server embeds them alongside the HTML and preview YAML. The launcher waits for a private Unix control socket before returning the capability URL. The same socket handles link recovery, cancellation and shutdown. Foreground mode uses the identical server. Closing a dashboard leaves managed services running.

Release builds use a same-origin content security policy. Builds with debug assertions additionally allow inline styles for browser annotations. Both profiles keep scripts restricted to the same origin. The dev and release recipes select the launcher binary via a symlink in the Cargo target directory.

### Peer access

Named bearer keys store independent digests and explicit resource grants or a reference to a YAML policy. The legacy key is status-only. `POST /api/v1/resource` rechecks authorization under the workspace lock for mutations and accepts only one exact local ID. Dependencies are read-only, Compose starts without dependencies, and peers cannot relay requests. The client dashboard streams HTTPS results through its existing WebSocket watches.

The read-only `GET /api/v1/snapshot` endpoint requires an enabled server, a dedicated bearer token and a matching Host. It rejects browser Origin headers and returns only local resources. Preview publication is forbidden. A peer does not forward snapshot requests to other peers.

When network settings are present, a second listener serves only the snapshot and resource routes. The dashboard stays on loopback. The listener starts and stops with the effective mode, with a one-second refresh for CLI changes. An explicit public host determines the accepted HTTP authority when binding a wildcard or an internal interface. Network listeners require a PEM certificate chain and private key. Clients keep HTTPS verification. Each endpoint can specify a public_url for publication while local probes and processes continue to use url. Legacy configurations retain the panel-port route.

The `admin` action and `ws server` CLI share the server case. Mode precedence is the persisted local override, then `server.enabled`, then presence of a nonempty legacy `WS_PEER_KEY`. Reset clears only the override. The environment key supersedes the legacy managed token and blocks rotation and revocation while set. Generation replaces the previous token and returns it only to the requester. The private user control directory stores SHA-256 digests, grants and a mode override per canonical workspace, written atomically under the operation lock. Each peer request reloads these settings and checks expiration so rotation and revocation work without a daemon restart. The dashboard credential is independent.

After a successful admin write, the hub broadcasts `admin_changed`. The CLI notifies a running dashboard over its private control socket without sending token values. Open Admin pages request fresh status and ignore superseded replies. Generation and revocation attach a random, non-secret revision to the notification. A generation reply carries the same revision and only its requester receives the token. The page hides the token on disconnect or revision mismatch and never retries a mutation on reconnect.

```json
{"instance":"test","services":[{"name":"api","kind":"app","state":"running","health":"healthy","endpoints":{"http":"https://api.example.org"}}]}
```

The client checks the configured instance when present and matches the resource by kind and ID. Remote endpoints replace local addresses. Missing required resources, failed probes or incomplete endpoints block the dependent operation. An SSH connection in a Compose control uses the configured remote workspace independently of this protocol.

## 5. Domain and resources

A resource belongs to services or infrastructure. A service uses its ID and infrastructure uses `i:<id>`. An unqualified lookup prefers services. Display names and exact dependency tags are separate from IDs. The UI can search a fragment of a tag. Dependency expansion requires a full match.

Manual bindings take priority over profile overrides, followed by profile scope and workspace defaults. A remote scope never falls back to a local command. A local resource can select a foreground process, a Compose service set or a one-shot command. The resolver checks references, method restrictions, cycles and container targets. A depth-first traversal produces a deduplicated order. Required edges propagate from the requested roots. An unavailable optional branch may be skipped.

## 6. Operational patterns

### 6.1. Composition and validation

The CLI builds a Station from the selected document, path, overrides, mode and profile. An explicit path takes precedence over discovery. The loader reads a sibling such as `workspace.local.yaml` after `workspace.yaml`. Maps merge recursively and other values replace the previous value. The schema is embedded at compile time. Reload the manager after changing a workspace.

### 6.2. Access and execution

Read-only is the default. Scope and control restrictions take priority over action settings. Restart requires stop and start rights. A command action requires exec permission. Built-in actions use the same checks as terminal operations. Read-only dependencies are probed. An unavailable required dependency blocks its consumer.

Local children use their own process group. The runtime records the group leader and start time, checks identity before signaling and observes the configured grace period. Keep the foreground process alive. Compose uses an argument vector with explicit project, file and services. SSH execution quotes arguments and sends the script through standard input. Only trusted YAML may supply shell programs.

The manager evaluates dependency `when_env` and resource `autostart` filters against the selected environment. Explicit start and dependency traversal can include resources excluded from bulk start. Host preparation runs before launch. Controls may request a readiness wait before their post-start hooks.

### 6.3. Environment and secrets

Editor sync follows the include graph independently of runtime validation. JetBrains starts `ws config sync --watch` as a project task. It checks metadata for included files and wildcard directories every half second. VS Code batches file events and serializes sync requests. Both use the same locked schema writer. An empty wildcard is valid during editing so obsolete schemas can be pruned.

The `init` command creates the embedded [starter workspace](assets/workspace.yaml) exclusively in the current directory or, with `--global`, in `~/.config/workstation/`. On an existing workspace, `--schema` only inserts or updates the YAML Language Server directive for the installed release. It preserves the source text without serializing the YAML data. Without `--schema`, initialization preserves the YAML and, when `env.template` is set, creates the dotenv file and fills empty `env.generate` keys. Only list non-sensitive endpoint substitution keys in `env.endpoint_vars`. This list defaults to `env.public`. Private names are excluded from both the endpoint substitution map and workspace name expansion. CLI values override root, profile and control variables in that order. Root dotenv values take precedence over control dotenv values and the manager environment. Child processes receive a small system environment, explicit variables and inherited keys. A direct dependency can expose named variables through `provide`. HTTP snapshots omit raw environment data, command bodies and API keys. Log filtering is best effort. Applications must avoid printing credentials.

### 6.4. Errors and concurrency

The dashboard HTTP and WebSocket protocols use structured diagnostics. The former string fields including `error`, service `detail` and `listen_error` now carry objects such as `{"code":"missing_variable","params":{"variable":"PORT","context":"api"}}`. An optional `cause` contains another diagnostic. Codes and parameter names are stable across locales. Update dashboard clients and the manager together. Unknown failures use `execution_failed` without forwarding arbitrary exception text. The CLI formats English independently.

Progress messages and lifecycle results use the same contract. Raw log lines stay strings. Each `summary` entry pairs a resource with either a diagnostic in `message` or raw command text in `output`. The browser translates at render time, including after reconnects and reloads. History belongs to the workspace. The dashboard does not persist summaries or logs in browser storage. Older archives with only operation IDs and events retain their logs without inventing missing timestamps.

Parser errors identify invalid arguments. Schema errors identify the source file, line and field in the merged document. Source locations follow YAML keys and sequence items through includes, merge keys and local overrides. The position parser provides diagnostics only. The YAML loader remains authoritative for values and syntax. Schema diagnostics omit input values. Runtime failures identify the resource or operation. A file lock serializes YAML mutations across processes in the same workstation. Operations on external processes cannot be rolled back atomically. After a partial failure inspect status and logs before retrying. Stop runs in reverse order and checks for running consumers outside the selection.

## 7. Identity and state

The canonical configuration path selects a state directory under `var/ws/`. Resource IDs identify PID records and logs within it. Keep this directory private. The [selection contract](src/libs/workspaces/src/storage/selection.rs) has a [local implementation](src/infrastructure/src/storage/selection.rs). It writes profile and binding changes to a private sibling file and renames it atomically. Preview keeps selections in memory. An explicit CLI profile takes precedence over the saved selection and then the optional root `default_profile`. The default must reference a declared profile. Selecting it clears the saved override so a new default takes effect on reload. Selection alone leaves existing processes running. The CLI uses `ws profile use NAME` to save a selection and `ws profile reset` to restore the default. The CLI command `ws profile switch NAME` shares the dashboard switch case. The dashboard requests a confirmed `switch` with the current profile and `next_profile`. One cancellable operation holds the file lock across stop, selection and start. A failed stop retains the original selection. A failed start leaves the destination selected for inspection.

## 8. Configuration evolution

Version 1 is the accepted wire format. Change the example and schema together. For an incompatible change define a new version, migration instructions, a fixture for the previous behavior and an explicit rejection or conversion path. Local overlays must remain outside version control.

## 9. Quality and delivery

Run `just check` with Node.js and npm available for compilation. It covers Rust formatting, Clippy with warnings denied, Rust library tests (including Clap parsing of documented commands), the web bundle, ESLint, Prettier, UI tests, [local documentation links and YAML schema paths](docs/development.md#check-documentation-after-moving-files) and validation of both sample configurations. It does not invoke the ws binary. Run `just integration-check` separately for CLI, browser and installer tests. CLI fixtures isolate files, mock Docker and use a short-lived process. Axum tests exercise authentication and the preview boundary. Live SSH, Docker and project integrations require their own environments.

## 10. Compatibility and limits

The CLI uses `-c PATH` when supplied. Otherwise it looks for `./workspace.yaml`, then `~/.config/workstation/workspace.yaml`. Missing configuration is an error. Only `--example` selects the built-in example. Project-specific tools belong to the project and run via configured hooks or actions. They have no dependencies on private manager types. The `down` command stops resources and preserves containers and volumes. Local process tracking requires Unix. Remote API scopes provide discovery plus explicitly granted operations. A remote service must implement the snapshot contract. For network access, configure a dedicated HTTPS listener on the server.

## 11. Recipes

### Add a resource

Define a stable ID, a control and its effective permissions. Add dependency references, endpoints and a readiness check where needed. Run `./ws config check -c PATH`. Verify the resolved graph using `./ws status -c PATH --json` in a controlled workspace.

### Add an operation

Specify the domain rule and cover denial first. Implement the runtime effect, route it through the application case and expose the operation through Clap and Axum. Update dashboard affordances and test the HTTP boundary independently of React.

### Diagnose a startup failure

Check the selected scope and control, workspace path, environment files and permissions. Inspect each dependency in order. A read-only dependency must already be available. For foreground processes inspect logs and confirm the command stays in the foreground.

## 12. Contract changes

Keep [the schema](assets/workspace.schema.json), [example](config/config.example.yaml), [CLI scenarios](tests/workstation/) and dashboard request shape in sync. Record changes to process ownership, authentication or remote execution here with their upgrade consequences.

### Environment selection and resource details

Saving a binding wakes status watchers and broadcasts a `bindings_changed` event to connected dashboards. An open preview of an inactive profile requests its placement again because the active profile's status can remain unchanged. The notification contains no resource data.

The profile picker in the list, map, resource details and environment drawer changes the entire workspace. The resource list and map filters share a searchable environment picker with the manual binding drawer in the list and resource details. Search matches the environment name or ID. Apply saves the scope and control for one resource in the selected profile. Current marks the effective scope until the draft is saved. The list and map share groups, resource types, tags and environment per profile and tab. Search and status apply only to the list and survive a map filter reset. Filter query parameters take precedence over tab storage on initial load and are validated against the active workspace. Browser navigation restores the filters from each URL. The map intersects groups, resource types or tags, and environment to show matching nodes and their internal edges. Filters never change bindings. Tag options keep the complete visible tag set and count matches under the current group, environment, search and status filters. A selected tag can always be removed.

Status includes launch variable names and sources from the resolved child environment. Only explicit `env.public` entries outside `env.private` that pass runtime filtering carry values in CLI and periodic status. Compose receives interpolation inputs and determines container variables itself. Peer snapshots exclude launch metadata.

The dashboard uses a one-shot runtime request for a single managed resource in
the active profile. It is limited to the authenticated loopback dashboard.
Process metadata uses the verified PID record. Compose inspection uses IDs from
the configured services and the same SSH transport as status. Do not include
environment variables, command lines or raw Docker responses in runtime data.
Admin can issue new named keys. Existing named keys are read-only in the
dashboard. Local grants are immutable for an issued key. The CLI can rotate
or revoke it. Rotation issues a new secret and invalidates the old one.
YAML-backed keys continue to use their configured policy.

Opening Launch variables issues a one-shot `variables` request through the authenticated loopback dashboard. Its session has the same authority as Admin. The request accepts one resource in the active profile and excludes preview and peer resources. Without `env.public`, all declared launch names are visible except `env.private`. With both lists, visibility is the set difference. An empty public list masks everything. Rules match exact names, so list aliases and URLs containing passwords separately. Supplying a masked name in `task` returns only that value. Implicit system keys and substitution-only variables are inaccessible. The panel clears a revealed value after 30 seconds, on collapse or when the resource context changes. Never persist these replies or send them through activity history.

A log subscription follows the latest 100 lines. Positive `log_offset` values request a single older page without replacing the subscription. Offsets count lines from the end and fit in an unsigned 16-bit integer. The boundary line guards against a moving tail. The dashboard preserves the viewport on prepend and resets on loss of overlap. Each returned line is limited to 4096 characters.

## Portal

`ws portal` dispatches before workspace discovery. The [Portal application](src/application/portal/)
serves a separate embedded React entry point. Personal and organization servers
use different state directories, identities and listeners. A paired organization
receives only its own credential. Workspace IDs scope operations and subscriptions.

[Authorization](src/libs/authorization/src/) resolves grants with explicit deny
precedence. [Operation rules](src/libs/portal/src/) control confirmation and approval.
The engine validates the selected profile, revision and targets at execution.
Local requests share the workspace lock and execution cases with the CLI.
Direct API peers enforce their own grants. Outbound agents accept structured
commands for one registered workspace. Personal can run one outbound agent per
local entry. It stores the device credential in an encrypted record and resumes
only the registered path and mode. Browser input cannot supply paths or secret
references. Disconnecting stops the agent and forgets the local credential.

[Storage](src/infrastructure/src/portal/) uses SQLx with SQLite or PostgreSQL.
Authenticated encryption binds each value to its record kind and ID. The
in-memory scheduler assumes one active server per database. Pending commands
are never replayed after restart. See [operations](docs/portal/operations.md).
