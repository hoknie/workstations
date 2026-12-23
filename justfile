set positional-arguments

default:
    @just --list

# Run the Rust CLI
ws *args:
    @./ws "$@"

# Start the local dashboard
ui *args:
    @./ws ui "$@"

# Rebuild CHANGELOG.md or print notes for one existing tag
changelog tag="":
    @if [ -n "$1" ]; then bash scripts/changelog.sh section "$1"; else bash scripts/changelog.sh rebuild; fi

alias build := release

# Build and select the dashboard with strict CSP
release:
    @cargo build --locked --release
    @ln -sfn release/ws "${CARGO_TARGET_DIR:-target}/ws-selected"
    @if [ ! -e ./ws ] && [ ! -L ./ws ]; then ln -s "${CARGO_TARGET_DIR:-target}/ws-selected" ./ws; fi

# Build and select the dashboard with inline styles for annotations
dev:
    @cargo build --locked --bin ws
    @ln -sfn debug/ws "${CARGO_TARGET_DIR:-target}/ws-selected"
    @if [ ! -e ./ws ] && [ ! -L ./ws ]; then ln -s "${CARGO_TARGET_DIR:-target}/ws-selected" ./ws; fi

# Fix dashboard imports and formatting
web-fix:
    @npm --prefix web run fix

# Check dashboard imports, visible text, translation keys and formatting
web-check:
    @npm --prefix web run check

# Validate local documentation links and YAML schema paths offline
docs-check:
    @node web/tooling/docs.mjs

# Exercise two dashboard tabs against an isolated stack
browser-check:
    @cargo build --locked --bin ws
    @WS_TEST_BIN="$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)/ws" npm --prefix web run test:browser

# Test the CLI and dashboard API in isolated workspaces
api-check:
    @cargo test --locked --test workstation --test dashboard

# Test the installer with local release fixtures
installer-check:
    @sh tests/install.sh

# Run the same integration checks as the release workflow
integration-check: api-check installer-check browser-check

# Verify sources, fixtures and libraries without invoking ws
check:
    @cargo fmt --all --check
    @cargo clippy --workspace --locked --all-targets -- -D warnings
    @cargo test --workspace --locked --lib
    @just docs-check
    @just web-check
    @node --test web/tests/*.test.mjs web/tooling/*.test.mjs
    @node --test tests/release.test.mjs
