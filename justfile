set positional-arguments

default:
    @just --list

# Run the Rust CLI
ws *args:
    @./ws "$@"

# Start the local dashboard
ui *args:
    @./ws ui "$@"

alias build := release

# Build and select the dashboard with strict CSP
release:
    @cargo build --locked --release
    @ln -sfn release/ws "${CARGO_TARGET_DIR:-target}/ws-selected"

# Build and select the dashboard with inline styles for annotations
dev:
    @cargo build --locked --bin ws
    @ln -sfn debug/ws "${CARGO_TARGET_DIR:-target}/ws-selected"

# Fix dashboard imports and formatting
web-fix:
    @npm --prefix web run fix

# Check dashboard imports, visible text, translation keys and formatting
web-check:
    @npm --prefix web run check

# Verify the complete workspace
check:
    @cargo fmt --all --check
    @cargo clippy --workspace --locked --all-targets -- -D warnings
    @cargo test --workspace --locked
    @cargo build --locked --bin ws
    @just web-check
    @node --test web/tests/*.test.mjs
    @./ws --example check
    @./ws -c config/config.yaml check
