# Develop Workstation

[First build](#first-build) | [Choose a check](#choose-a-check) | [Test the API](#test-the-included-service) | [Browser tests](#test-dashboard-recovery) | [Release](#prepare-a-tag)

Run commands from the repository root. Use `./ws` to exercise the checkout.
A bare `ws` runs whichever version your shell finds on `PATH`.

## First build

On macOS or Linux, install Git, a native linker, stable Rust with Cargo,
rustfmt and Clippy, plus `just`, Node.js and npm. Node.js 24+ is recommended.
The supported older lines start at 20.19 and 22.13.

```sh
git clone https://github.com/hoknie/workstations.git
cd workstations
npm --prefix web ci
npm --prefix web exec -- playwright install --only-shell chromium
just dev
./ws --example check
```

The last command should report a valid example and list the resource and
profile counts. To see the dashboard without running project commands,
start the read-only preview on a free port.

```sh
./ws --example ui --port 0
```

Open the full URL printed in the terminal. Keep it private. Try the
[dependency walkthrough](usage/dashboard.md#trace-the-orders-dependencies),
then run `./ws --example ui stop`. To install a binary on your PATH, see
[Build a checkout](getting-started/install.md#build-a-checkout).

## Choose a check

Run `just` to list the available recipes. Use the smallest relevant check
while editing, then run **`just check`** before submitting changes.

| What changed | Command | What it checks |
| --- | --- | --- |
| Rust behavior | `cargo test --workspace --locked` | Unit tests, CLI fixtures and HTTP and WebSocket behavior |
| Dashboard source | `just web-check` | Imports, hardcoded UI text, static translation keys and formatting |
| UI logic and catalogs | `node --test web/tests/*.test.mjs` | Rendering, state, translations, placeholders and server error codes |
| Browser behavior | `just browser-check` | Embedded dashboard, reconnects and profile changes in Chromium |
| Documentation or file locations | `just docs-check` | Local links, heading fragments and YAML schema paths |
| YAML contract | `./ws -c config/config.yaml check` and `./ws --example check` | Both configurations against the schema in the selected binary |

The full check also runs rustfmt, Clippy with warnings denied, tooling tests
and the [offline installer test](../tests/install.sh). It uses temporary
workspaces and fake executables for external tools. Live Docker, SSH and
project integrations require separate environments.

## Build assets

The [Cargo manifest](../Cargo.toml) selects [assets/build.rs](../assets/build.rs).
Cargo runs it from the repository root. The script builds the React app
in `web/` and copies `app.js` and `app.css` into Cargo's `OUT_DIR`. Rust
embeds them in the executable alongside the HTML and preview YAML.

| Command | Build selected by `./ws` | Dashboard policy |
| --- | --- | --- |
| `just dev` | `debug/ws` | Allows inline styles for Annotate |
| `just release` or `just build` | `release/ws` | Strict Content Security Policy |

The [launcher](../ws) follows `ws-selected` in the Cargo target directory.
To see the current selection, run `ls -l "${CARGO_TARGET_DIR:-target}/ws-selected"`.
If no build is selected, the launcher uses the newer available binary.
A plain Cargo build leaves an existing selection in place.

### See a dashboard change

A running dashboard keeps serving the assets it started with. After a UI
edit, let active operations finish, then rebuild and restart the same
workspace. For the preview, use the following sequence.

```sh
./ws --example ui stop
just dev
./ws --example ui --port 0
```

Open the new URL. For a writable workspace, replace `--example` with
`-c PATH` in both dashboard commands. Stopping the dashboard leaves
managed services running.

Use `just web-fix` to apply import and formatting fixes. In VS Code, open
the repository root and install the recommended ESLint and Prettier
extensions. For new UI text, use an English key in `t()` and add Spanish,
Simplified Chinese and Russian translations with matching placeholders.
Escape non-ASCII characters in the catalogs. Register new dynamic key sets
in the [catalog tests](../web/tests/i18n.test.mjs).

### Change the YAML contract

The config crate embeds [workspace.schema.json](../assets/workspace.schema.json)
directly. Update the [annotated example](../config/config.example.yaml),
semantic validation and tests together. Run `just dev` before checking
the new schema with `./ws`. Editing a user's YAML requires restarting the
dashboard but does not require recompiling the manager.

See [Architecture](../ARCHITECTURE.md) for the package boundaries and
[AGENTS.md](../AGENTS.md) for repository conventions.

## Test the included service

Use this smoke test when you need a writable workspace. The
[included configuration](../config/config.yaml) starts a Node.js HTTP
server on loopback. You need curl and a free port. In a fresh checkout,
`init` reads [config/.env.example](../config/.env.example) and creates
`config/.env`. Keep that local file out of Git.

```sh
./ws -c config/config.yaml init
./ws -c config/config.yaml up api
./ws -c config/config.yaml status
curl -fsS http://127.0.0.1:8090
./ws -c config/config.yaml action api version
./ws -c config/config.yaml stop api
```

Expect a healthy API, a response containing `{"status":"ok"}` and a Node.js
version. If a check fails after startup, still run the final stop command.
If you changed `HTTP_PORT`, use that port in the curl URL.

To exercise the `alternate` profile, stop the first instance and repeat the
commands after `init` with `-p alternate` on each `./ws` invocation. Use
port 8091 for curl. The flag applies only to that invocation.

## Test dashboard recovery

Run `just browser-check` to build the debug binary and exercise it in
headless Chromium. The [test harness](../web/tests/browser/stack.mjs)
uses a temporary home directory, disposable local processes and a free
loopback port. It can disconnect the WebSocket while keeping HTTP available
so a tab can reload during an outage.

| Suite | What it exercises |
| --- | --- |
| [Filters](../web/tests/browser/filters.spec.mjs) | Two tabs independently keep, edit or reset filters. The tests reload either, both or neither tab and verify the visible rows after reconnecting, including empty results. |
| [Profiles](../web/tests/browser/profiles.spec.mjs) | A hook pauses startup between dependent processes. Tests reload, disconnect or close tabs during a switch, then verify progress, log order and actual process state after completion or cancellation. |

To reproduce a single failure, copy a distinctive part of its test name
into `--grep`. The fixture changes directories, so pass an absolute path
to the freshly built binary.

```sh
just dev
WS_TEST_BIN="$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)/ws" \
  npm --prefix web run test:browser -- --grep "cancel during shutdown"
```

If Playwright reports a missing executable, repeat the Chromium installation
from [First build](#first-build). Do this after upgrading Playwright too.

## Check documentation after moving files

Run `just docs-check` in a Git checkout with the web dependencies installed.
The [checker](../web/tooling/docs.mjs) scans tracked and unignored Markdown
and YAML files offline. It checks local links, images, reference definitions
and heading fragments. It skips external sites and Markdown code examples.

Open the reported file and line. Resolve relative paths from the directory
containing the link. If a heading changed, update its fragment. Both sample
YAML files must point to `../assets/workspace.schema.json` through their
`yaml-language-server` directive. Rerun `just docs-check` after the fix.

## Prepare a tag

1. Match the workspace version in `Cargo.toml` and `Cargo.lock` to the release.
   Run `just check` and review the files in the release commit.
2. Include the [build script](../assets/build.rs), [schema](../assets/workspace.schema.json),
   [installer](../scripts/install.sh), launcher, both lockfiles, example YAML
   and dashboard sources. Exclude credentials, local overrides and runtime data.
3. Create a local stable tag on that commit. Replace `v1.2.3` below with
   the tag you created. The installer builds the tagged source, so uncommitted
   edits are excluded.

```sh
test_bin=$(mktemp -d)
WS_REPO="$PWD" WS_INSTALL_DIR="$test_bin" sh scripts/install.sh v1.2.3
"$test_bin/ws" --version
"$test_bin/ws" --example check
```

Check the reported version and example validation before publishing the tag.
The [one-line installer](getting-started/install.md#install-the-latest-stable-tag)
downloads the script from `main`, so that branch must contain the installer.
A GitHub Release and prebuilt binaries are optional.
