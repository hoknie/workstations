# Develop Workstation

[First build](#first-build) | [Choose a check](#choose-a-check) | [Test the API](#test-the-included-service) | [Browser tests](#test-dashboard-recovery) | [Release](#publish-a-release)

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
This checks sources and libraries without running the `ws` executable.
Run **`just integration-check`** separately to exercise the built program.

| What changed | Command | What it checks |
| --- | --- | --- |
| Rust libraries | `cargo test --workspace --locked --lib` | Unit tests, request handling and bundled configurations |
| CLI and dashboard | `just integration-check` | CLI fixtures, WebSockets, browser tests and the offline installer |
| CLI and API | `just api-check` | Isolated CLI and dashboard API fixtures |
| Installer | `just installer-check` | Offline installation and upgrades |
| Dashboard source | `just web-check` | Imports, hardcoded UI text, static translation keys and formatting |
| UI logic and catalogs | `node --test web/tests/*.test.mjs` | Rendering, state, translations, placeholders and server error codes |
| Browser behavior | `just browser-check` | Embedded dashboard, reconnects and profile changes in Chromium |
| Documentation or file locations | `just docs-check` | Local links, heading fragments and YAML schema paths |
| YAML contract | `cargo test -p config --lib` | Both bundled configurations, schema and profile resolution |

`just check` also runs rustfmt, Clippy with warnings denied, tooling tests
and [release tests](../tests/release.test.mjs). Integration tests use temporary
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

Both recipes create a local `./ws` link if missing and update `ws-selected` in the Cargo target directory.
To see the current selection, run `ls -l "${CARGO_TARGET_DIR:-target}/ws-selected"`.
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

See [Architecture](../ARCHITECTURE.md) for package boundaries and repository conventions.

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

Before running browser or integration tests, install the matching Chromium
build once and repeat this step after Playwright upgrades.

```sh
npm --prefix web exec -- playwright install --only-shell chromium
```

Run `just browser-check` to build the debug binary and exercise it in
headless Chromium. The [test harness](../web/tests/browser/stack.mjs)
uses a temporary home directory, disposable local processes and a free
loopback port. It can disconnect the WebSocket while keeping HTTP available
so a tab can reload during an outage.

Browser tests use one worker locally by default. Run
`PLAYWRIGHT_WORKERS=4 just browser-check` to match the release workflow.
Playwright distributes individual tests across workers, including tests in
the same file. Use one worker when debugging a timing issue.

The [CI workflow](../.github/workflows/ci.yml) and
[release workflow](../.github/workflows/release.yml) share npm and Rust
dependency caches for checks. Main branch pushes also warm the Chromium
cache for release tags. The cache follows the Playwright version, OS and
architecture. Linux system dependencies are installed on each browser runner.
Native packages use separate Rust caches per runner.

| Suite | What it exercises |
| --- | --- |
| [Custom actions](../web/tests/browser/actions.spec.mjs) | Confirm or decline named actions. Follow stdout and stderr across tabs, reloads and WebSocket outages. Verify cancellation, failures, permissions, command history and the lifetime of child processes. |
| [Activity history](../web/tests/browser/history.spec.mjs) | Cross the 15-entry limit, inspect results and logs, then reload to verify that only summaries remain. Disconnect tabs before completion and recover the matching result without duplicate entries. |
| [Manual bindings](../web/tests/browser/bindings.spec.mjs) | Apply, replace and reset overrides across two tabs, reloads and WebSocket outages. Check draft edits, field inheritance, profile and resource isolation, live previews and continued execution of the original process. |
| [Environments and profiles](../web/tests/browser/environments.spec.mjs) | Check placement groups, inherited controls, manual bindings and resource navigation. Compare independent previews in two tabs across reloads, delayed responses and WebSocket outages. |
| [Filters](../web/tests/browser/filters.spec.mjs) | Two tabs independently keep, edit or reset filters. The tests reload either, both or neither tab and verify the visible rows after reconnecting, including empty results. |
| [Logs](../web/tests/browser/logs.spec.mjs) | Two local processes emit numbered batches on stdout and stderr. Check pagination, filtering, scroll position, delayed replies and independent live streams across disconnects and reloads. |
| [Dependency map](../web/tests/browser/map.spec.mjs) | Check directed edges, environment filters, navigation, highlighting and viewport controls. Use local processes, an HTTP health probe and binding changes to verify live updates and recovery across tabs. |
| [Profiles](../web/tests/browser/profiles.spec.mjs) | A hook pauses startup between dependent processes. Tests reload, disconnect or close tabs during a switch, then verify progress, log order and actual process state after completion or cancellation. |
| [Resource controls](../web/tests/browser/resources.spec.mjs) | Start, stop and restart individual processes and selections. Compare two tabs with CLI state, process IDs and hook order. Exercise reconnects before and after completion, cancellation, failed hooks and retries. |
| [Stack controls](../web/tests/browser/lifecycle.spec.mjs) | Start and stop a dependency chain from the dashboard. Interrupt either tab between hooks, recover progress and logs, cancel startup and verify reverse cleanup. Check manual starts, partial failures and retries against the CLI. |

To reproduce a single failure, copy a distinctive part of its test name
into `--grep`. The fixture changes directories, so pass an absolute path
to the freshly built binary.

```sh
just dev
WS_TEST_BIN="$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)/ws" \
  npm --prefix web run test:browser -- --grep "cancel during shutdown"
```

## Check documentation after moving files

Run `just docs-check` in a Git checkout with the web dependencies installed.
The [checker](../web/tooling/docs.mjs) scans tracked and unignored Markdown
and YAML files offline. It checks local links, images, reference definitions
and heading fragments. It skips external sites and Markdown code examples.

Open the reported file and line. Resolve relative paths from the directory
containing the link. If a heading changed, update its fragment. Both sample
YAML files must point to `../assets/workspace.schema.json` through their
`yaml-language-server` directive. Rerun `just docs-check` after the fix.

## Publish a release

1. Set the workspace version in `Cargo.toml` and refresh `Cargo.lock` with Cargo.
   For example, version `0.1.0` matches tag `v0.1.0`.
2. Run `just check` and `just integration-check`. Review the release commit
   and push it with the [workflow](../.github/workflows/release.yml) to GitHub.
3. Open **Releases > Draft a new release**. Choose **Create new tag**,
   enter `v0.1.0` (or the matching version) and select the release commit.
   Set the release title and add any manual notes. Choose **Publish release**.

GitHub creates the tag during publication. The workflow uses that commit,
checks the version and runs both check suites. After all builds succeed, it attaches
three tar.gz archives (macOS ARM64, Linux AMD64 and Linux ARM64), two Debian
packages, two RPMs and `SHA256SUMS`.
See [package installation](getting-started/install.md#install-a-release-package)
for architectures and filenames. Allow the workflow to finish before sharing
the download links. The release must allow asset uploads after publication.

### Generate release notes

Run `just changelog` with a complete Git history to rebuild
[CHANGELOG.md](../CHANGELOG.md). The [script](../scripts/changelog.sh) groups
commit subjects by type and separates unreleased work from each stable tag.
Use English commit subjects such as `feat(cli): Add JSON output` and
`fix(ui): Restore filters`. Merges and repeated subjects are skipped.

For an existing local tag, `just changelog v0.1.0` prints only that release's
changes. The workflow uses this command with the published tag. It updates
only the generated Changelog block in the description. Rerunning the workflow
replaces that block and same-named assets, preserving the title and manual
text outside the markers. Neither command creates tags or commits.

### Verify the release installer locally

Run `just installer-check` to test the [installer](../scripts/install.sh)
against an offline release mirror. To try a published package without
replacing your installed copy, use a temporary directory.

```sh
test_bin=$(mktemp -d)
WS_INSTALL_DIR="$test_bin" sh scripts/install.sh v0.1.1
"$test_bin/ws" --version
"$test_bin/ws" --example check
```

The [one-line installer](getting-started/install.md#install-the-latest-release)
downloads the script from `main`. It uses the published packages and
`SHA256SUMS`, so a Git tag alone is insufficient.
