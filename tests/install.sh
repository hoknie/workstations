#!/bin/sh
# Real local Git tags and a fake compiler. No network or user installation.
set -eu
root=$(mktemp -d "${TMPDIR:-/tmp}/ws-test.XXXXXXXX")
trap 'rm -rf "$root"' EXIT
export WS_REPO="$root/source" WS_INSTALL_DIR="$root/bin with spaces"
export GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
unset WS_VERSION
git init -q "$WS_REPO"
fixture_git() {
    git -C "$WS_REPO" -c user.email=test@example.invalid -c user.name=fixture "$@"
}
mkdir "$root/tools"
export PATH="$root/tools:$PATH"
cat > "$root/tools/cargo" <<'FAKE'
#!/bin/sh
set -eu
[ "$*" = "build --locked --release --bin ws --target-dir $7" ]
[ "${FAIL_BUILD:-0}" = 0 ] || exit 1
mkdir -p "$7/release"
cp binary "$7/release/ws"
FAKE
chmod +x "$root/tools/cargo"
release() {
    printf '#!/bin/sh\necho "%s"\n' "$1" > "$WS_REPO/binary"
    fixture_git add binary
    fixture_git commit -qm "$1"
}
reject() {
    if sh scripts/install.sh "$@" > "$root/log" 2>&1; then
        echo "Unexpected success installing $*" >&2
        exit 1
    fi
}
release preview
fixture_git tag v3.0.0-rc.1
fixture_git tag v4x0x1
reject
[ ! -e "$WS_INSTALL_DIR/ws" ]
release new
fixture_git tag -a v1.10.0 -m stable
release old
fixture_git tag 1.9.9
release untagged
sh scripts/install.sh
[ "$("$WS_INSTALL_DIR/ws")" = new ]
WS_VERSION=v1.9.9 sh scripts/install.sh
[ "$("$WS_INSTALL_DIR/ws")" = old ]
reject v9.9.9
reject --help-me
reject v3.0.0-rc.1
export FAIL_BUILD=1
reject latest
[ "$("$WS_INSTALL_DIR/ws")" = old ]
unset FAIL_BUILD
sh scripts/install.sh 1.10.0
[ "$("$WS_INSTALL_DIR/ws")" = new ]
