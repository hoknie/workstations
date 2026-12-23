# Develop Workstation

## First build

Install the [build tools](getting-started/install.md#build-a-checkout), rustfmt,
Clippy and `just`. From the repository root, run

```sh
npm --prefix web ci
just dev
./ws --example check
./ws --example ui restart --port 0
```

Expect a valid configuration and a private preview URL. Use `./ws` for the
checkout. Close the preview with `./ws --example ui stop`.

Cargo embeds the dashboard. Rebuild after edits and restart the panel.
`just dev` selects a debug binary allowing inline styles for Annotate.
`just release` selects the release binary with strict CSP.

## Choose a check

Run `just check` before submission. It covers formatting, Clippy, Rust
libraries, dashboard checks, tests, release scripts and documentation.
Run `just integration-check` separately to exercise the executable.

| Integration subset | Coverage |
| --- | --- |
| `just api-check` | CLI, HTTP and WebSocket fixtures |
| `just installer-check` | Offline installation and upgrades |
| `just browser-check` | [Chromium scenarios](../web/tests/browser/) on temporary stacks |

Install Chromium once with `npm --prefix web exec -- playwright install --only-shell chromium`.
Limit parallelism with `PLAYWRIGHT_WORKERS=4 just browser-check`.
Live Docker, SSH and project services require separate environments.

## Check documentation after moving files

Run `just docs-check` for local links, heading fragments and schema paths.
Both repository samples reference `../assets/workspace.schema.json` relative
to their YAML file. External URLs and code blocks are skipped.

## Publish a release

1. Update the workspace version in `Cargo.toml` and refresh `Cargo.lock`.
2. Run both check suites and push the reviewed release commit.
3. Publish a GitHub release with the matching `vX.Y.Z` tag on that commit.
   Allow asset uploads and wait for the [workflow](../.github/workflows/release.yml)
   to attach the archives, Debian and RPM packages and `SHA256SUMS`.

With full Git history, `just changelog` rebuilds [CHANGELOG.md](../CHANGELOG.md).
Use English commit subjects such as `feat(cli): Add JSON output`.
`just changelog vX.Y.Z` prints notes for an existing tag. Workflow reruns
replace the generated notes and matching assets, preserving manual text outside the markers.
