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
    @node scripts/test-run.mjs web-check

_web-check:
    @npm --prefix web run check

# Validate local documentation links and YAML schema paths offline
docs-check:
    @node scripts/test-run.mjs docs-check

_docs-check:
    @node web/tooling/docs.mjs

# Run the small Chromium suite used by CI and releases
golden-check:
    @just browser-check --grep @golden

# Run every Chromium scenario or forward Playwright options
browser-check *args:
    @node scripts/test-run.mjs browser-check "$@"

_browser-check *args:
    @cargo build --locked --bin ws
    @export WS_TEST_BIN="$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)/ws" && \
        cd web && ./node_modules/.bin/playwright test tests/browser \
        --fully-parallel --workers="${PLAYWRIGHT_WORKERS:-1}" --reporter=list "$@"

# Test the CLI and dashboard API in isolated workspaces
api-check:
    @node scripts/test-run.mjs api-check

_api-check:
    @cargo test --locked --test workstation --test dashboard

# Test the installer with local release fixtures
installer-check:
    @node scripts/test-run.mjs installer-check

_installer-check:
    @sh tests/install.sh

# Run all integration checks, including the full browser matrix
integration-check:
    @node scripts/test-run.mjs integration-check

_integration-check: _api-check _installer-check _browser-check

# Run the complete nightly suite on one snapshot
nightly-check:
    @PLAYWRIGHT_WORKERS="${PLAYWRIGHT_WORKERS:-4}" node scripts/test-run.mjs nightly-check

_nightly-check: _check _integration-check

# Verify sources, fixtures, libraries and documented CLI examples without invoking ws
check:
    @node scripts/test-run.mjs check

_check:
    @cargo fmt --all --check
    @cargo clippy --workspace --locked --all-targets -- -D warnings
    @cargo test --workspace --locked --lib
    @just _docs-check
    @just _web-check
    @node --test web/tests/*.test.mjs web/tooling/*.test.mjs
    @node --test tests/release.test.mjs tests/vscode.test.mjs tests/test-run.test.mjs
