#!/bin/sh
# Offline release mirror and a minimal PATH without Git, compilers or Node.
set -eu
root=$(mktemp -d "${TMPDIR:-/tmp}/ws-test.XXXXXXXX")
trap 'rm -rf "$root"' EXIT
export WS_REPO="$root/mirror" WS_INSTALL_DIR="$root/bin with spaces"
unset WS_VERSION
tools="$root/tools"
releases="$WS_REPO/releases"
mkdir -p "$tools" "$releases/latest/download" "$root/src"
for cmd in sh awk cp grep gzip mkdir mktemp mv rm install tar; do
    ln -s "$(command -v "$cmd")" "$tools/$cmd"
done
if command -v sha256sum >/dev/null; then
    ln -s "$(command -v sha256sum)" "$tools/sha256sum"
    digest() { sha256sum < "$1"; }
else
    ln -s "$(command -v shasum)" "$tools/shasum"
    digest() { shasum -a 256 < "$1"; }
fi
cat > "$tools/uname" <<'FAKE'
#!/bin/sh
case "$1" in -m) echo "$ARCH" ;; -s) echo "$OS" ;; esac
FAKE
chmod +x "$tools/uname"
release() {
    dir="$releases/download/v$1"
    mkdir -p "$dir"
    for target in macos-arm64 linux-amd64 linux-arm64; do
        asset="workstation-$1-$target.tar.gz"
        printf 'fixture %s %s\n' "$1" "$target" > "$root/src/ws"
        COPYFILE_DISABLE=1 tar -czf "$dir/$asset" -C "$root/src" ws
        checksum=$(digest "$dir/$asset")
        printf '%s  %s\n' "${checksum%% *}" "$asset" >> "$dir/SHA256SUMS"
    done
}
run() { PATH="$tools" sh scripts/install.sh "$@"; }
reject() {
    if run "$@" > "$root/log" 2>&1; then
        echo "Unexpected success installing $*" >&2
        exit 1
    fi
}
verify() {
    [ -x "$WS_INSTALL_DIR/ws" ]
    [ "$(cat "$WS_INSTALL_DIR/ws")" = "fixture $1 $2" ]
}
export OS=Darwin ARCH=arm64
reject
[ ! -e "$WS_INSTALL_DIR/ws" ]
release 1.10.0
release 1.9.9
cp "$releases/download/v1.10.0/SHA256SUMS" "$releases/latest/download/"
run
verify 1.10.0 macos-arm64
(WS_VERSION=v1.9.9 run)
verify 1.9.9 macos-arm64
reject v9.9.9
reject --help-me
reject v3.0.0-rc.1
(ARCH=unknown reject)
printf 'corrupt' >> "$releases/download/v1.10.0/workstation-1.10.0-macos-arm64.tar.gz"
reject latest
grep -q 'SHA-256 mismatch' "$root/log"
verify 1.9.9 macos-arm64

export ARCH=x86_64
reject latest
grep -q "Apple Silicon" "$root/log"
verify 1.9.9 macos-arm64
export OS=Linux
(WS_VERSION=v1.9.9 run 1.10.0)
verify 1.10.0 linux-amd64
export ARCH=aarch64
run latest
verify 1.10.0 linux-arm64

# An older release with system packages only must leave the current ws intact.
printf '%064d  workstation_1.9.9_arm64.deb\n' 0 > "$releases/download/v1.9.9/SHA256SUMS"
reject v1.9.9
grep -q 'linux-arm64 archive' "$root/log"
verify 1.10.0 linux-arm64
