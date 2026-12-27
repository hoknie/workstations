# Develop Workstation

## First build

Install the [build tools](getting-started/install.md#build-a-checkout), rustfmt,
Clippy and `just`. From the repository root, run

```sh
npm --prefix web ci
just dev
./ws --example config check
./ws --example ui process restart --port 0
```

Expect a valid configuration and a private preview URL. Use `./ws` for the
checkout. Close the preview with `./ws --example ui process stop`.

Cargo embeds the dashboard. Rebuild after edits and restart the panel.
`just dev` selects a debug binary allowing inline styles for Annotate.
`just release` selects the release binary with strict CSP.

## Choose a check

Run `just check` before submission. It covers formatting, Clippy, Rust
libraries, Rust architecture, dashboard checks, release scripts and documentation.
The Portal integration tests run on loopback in a separate step after the
library tests. They cover OIDC, agents and the Medium workload without Docker.
CI and releases run the Chromium golden set. Run `just nightly-check` locally
for the [full suite](../.github/workflows/nightly.yml) scheduled at 02:17 UTC.

Local Just checks and `npm --prefix web run test:browser` use a temporary
copy of the working tree, including uncommitted changes and new non-ignored
files. Each run builds its own binary. Failed browser runs keep reports in
`web/test-results/run-*/`. GitHub Actions uses its own checkout.

| Integration subset | Coverage |
| --- | --- |
| `just portal-check` | Portal domain, application and browser model tests |
| `just portal-browser-check` | Chromium with temporary Portal workspaces |
| `just portal-integration-check` | Portal loopback tests and the full Portal system check |
| `just portal-system-check` | TLS and disposable Docker PostgreSQL |
| `just api-check` | CLI, HTTP and WebSocket fixtures |
| `just installer-check` | Offline installation and upgrades |
| `just golden-check` | Fast Chromium tests marked `@golden` |
| `just browser-check` | [Chromium scenarios](../web/tests/browser/) on temporary stacks |

Install Chromium once with `npm --prefix web exec -- playwright install --only-shell chromium`.
Limit parallelism with `PLAYWRIGHT_WORKERS=4 just browser-check`.
Live Docker, SSH and project services require separate environments.

## Check Rust architecture

Run `cargo test --locked --lib architecture::` for the syntax and dependency tests. The standard CI job includes them in `just check`. The checks cover Rust file sizes, signatures, field counts, directory sizes, module roots, domain imports and application dependency cycles. Use up to three inputs for free and associated functions and four for methods, excluding the receiver. Do not pack arguments into tuples or artificial containers. Split the work or use a domain type with named fields. The syntax check rejects tuple parameters, including references, optional tuples and local type aliases. Collections of records and tuple results remain valid. The flat dashboard request keeps its existing wire shape.

## Check documentation after moving files

Run `just docs-check` for local links, heading fragments and schema paths.
Both repository samples reference `../assets/workspace.schema.json` relative
to their YAML file. The link checker skips external URLs and code blocks.

Run `cargo test --locked --lib cli::documentation` to check command syntax
alone. This runs in `just check`. Write inline commands in backticks or start
a shell example line with `ws` or `./ws`. In YAML comments and schema
descriptions, use backticks or end the sentence with the command.
Clap parses the examples without running them or resolving resource IDs.

## Publish a release

1. Update the workspace version in `Cargo.toml` and refresh `Cargo.lock`.
2. Run `just check` and `just golden-check`, then push the reviewed release commit.
3. Publish a GitHub release with the matching `vX.Y.Z` tag on that commit.
   Allow asset uploads and wait for the [workflow](../.github/workflows/release.yml)
   to attach the archives, Debian and RPM packages and `SHA256SUMS`.

With full Git history, `just changelog` rebuilds [CHANGELOG.md](../CHANGELOG.md).
Use English commit subjects such as `feat(cli): Add JSON output`.
`just changelog vX.Y.Z` prints notes for an existing tag. Workflow reruns
replace the generated notes and matching assets, preserving manual text outside the markers.
