set positional-arguments

[private]
default:
    @just --list

alias build := release

# Build and select the dashboard with inline styles for annotations
[group('build')]
dev:
    @cargo build --locked --bin ws
    @ln -sfn debug/ws "${CARGO_TARGET_DIR:-target}/ws-selected"
    @if [ ! -e ./ws ] && [ ! -L ./ws ]; then ln -s "${CARGO_TARGET_DIR:-target}/ws-selected" ./ws; fi

# Build and select the dashboard with strict CSP
[group('build')]
release:
    @cargo build --locked --release
    @ln -sfn release/ws "${CARGO_TARGET_DIR:-target}/ws-selected"
    @if [ ! -e ./ws ] && [ ! -L ./ws ]; then ln -s "${CARGO_TARGET_DIR:-target}/ws-selected" ./ws; fi

# Compare CPU workloads and ws size across release opt-levels
[group('tests')]
bench-release *levels:
    @node scripts/bench-release.mjs "$@"

# Run the Rust CLI
[group('run')]
ws *args:
    @./ws "$@"

# Manage the local dashboard
[group('run')]
ui *args:
    @./ws ui "$@"

# Verify sources, fixtures, libraries and documented CLI examples without invoking ws
[group('quality')]
check:
    @node scripts/test-run.mjs check

# Validate local documentation links and YAML schema paths offline
[group('quality')]
docs-check:
    @node scripts/test-run.mjs docs-check

# Check dashboard imports, visible text, translation keys and formatting
[group('quality')]
web-check:
    @node scripts/test-run.mjs web-check

# Fix dashboard imports and formatting
[group('quality')]
web-fix:
    @npm --prefix web run fix

# Test the CLI and dashboard API in isolated workspaces
[group('tests')]
api-check:
    @node scripts/test-run.mjs api-check

# Test the installer with local release fixtures
[group('tests')]
installer-check:
    @node scripts/test-run.mjs installer-check

# Run every Chromium scenario or forward Playwright options
[group('tests')]
browser-check *args:
    @node scripts/test-run.mjs browser-check "$@"

# Run the small Chromium suite used by CI and releases
[group('tests')]
golden-check:
    @just browser-check --grep @golden

# Run all integration checks, including the full browser matrix
[group('tests')]
integration-check:
    @node scripts/test-run.mjs integration-check

# Run the complete nightly suite on one snapshot
[group('tests')]
nightly-check:
    @PLAYWRIGHT_WORKERS="${PLAYWRIGHT_WORKERS:-4}" node scripts/test-run.mjs nightly-check

# Rebuild CHANGELOG.md or print notes for one existing tag
[group('release')]
changelog tag="":
    @if [ -n "$1" ]; then bash scripts/changelog.sh section "$1"; else bash scripts/changelog.sh rebuild; fi

_web-check:
    @npm --prefix web run check

_docs-check:
    @node web/tooling/docs.mjs

_browser-check *args:
    @cargo build --locked --bin ws
    @export WS_TEST_BIN="$(cd "${CARGO_TARGET_DIR:-target}/debug" && pwd)/ws" && \
        cd web && ./node_modules/.bin/playwright test tests/browser \
        --fully-parallel --workers="${PLAYWRIGHT_WORKERS:-1}" --reporter=list "$@"

_api-check:
    @cargo test --locked --test workstation --test dashboard

_installer-check:
    @sh tests/install.sh

_integration-check: _api-check _installer-check _browser-check

_nightly-check: _check _portal-system-check _integration-check

_check:
    @cargo fmt --all --check
    @cargo clippy --workspace --locked --all-targets -- -D warnings
    @cargo test --workspace --locked --lib
    @just _portal-loopback-check
    @just _docs-check
    @just _web-check
    @node --test web/tests/*.test.mjs web/tooling/*.test.mjs
    @node --test tests/nightly.test.mjs tests/release.test.mjs tests/vscode.test.mjs tests/test-run.test.mjs

[group('tests')]
portal-check:
    @node scripts/test-run.mjs portal-check

[group('tests')]
portal-integration-check:
    @node scripts/test-run.mjs portal-integration-check

[group('tests')]
portal-system-check:
    @node scripts/test-run.mjs portal-system-check

[group('tests')]
portal-browser-check:
    @just browser-check --grep "Portal "

_portal-check:
    @cargo test --locked --lib portal::
    @cargo test --locked -p authorization -p portal-domain --lib
    @node --test web/tests/portal.test.mjs

_portal-integration-check: _portal-loopback-check _portal-system-check

_portal-loopback-check:
    @cargo test --locked --lib portal:: -- --ignored

_portal-system-check:
    @cargo build --locked --bin ws
    @bash tests/portal.sh "${CARGO_TARGET_DIR:-target}/debug/ws"
