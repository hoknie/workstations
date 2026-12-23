#!/bin/sh
# Install the newest stable Workstation tag, or pass a specific tag.
# curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | sh
set -eu

fail() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

main() {
    case ${1:-} in
        -h|--help)
            echo 'Usage: sh install.sh [latest|vX.Y.Z]'
            echo 'Options: WS_VERSION, WS_INSTALL_DIR, WS_REPO'
            return ;;
    esac
    [ "$#" -le 1 ] || fail 'Expected at most one version. Try --help.'
    version=${1:-${WS_VERSION:-latest}}
    repo=${WS_REPO:-https://github.com/hoknie/workstations.git}
    dest=${WS_INSTALL_DIR:-"$HOME/.local/bin"}
    case "$dest" in /*) ;; *) fail 'WS_INSTALL_DIR must be an absolute path.' ;; esac
    case "$repo" in -*) fail 'Invalid WS_REPO.' ;; esac
    case "$repo" in ./*|../*) repo=$PWD/$repo ;; esac
    export LC_ALL=C
    stable='^v?(0|[1-9][0-9]*)[.](0|[1-9][0-9]*)[.](0|[1-9][0-9]*)$'
    if [ "$version" != latest ]; then
        case "$version" in *[!0-9v.]*) fail 'Expected latest or a stable version such as v1.2.3.' ;; esac
        printf '%s\n' "$version" | grep -Eq "$stable" || fail 'Invalid version. Try v1.2.3.'
    fi
    for tool in git cargo rustc node npm; do
        command -v "$tool" >/dev/null 2>&1 || fail "Missing $tool. Install Git, stable Rust with Cargo, Node.js and npm."
    done
    node -e 'const [m,n]=process.versions.node.split(".").map(Number);process.exit((m===20&&n>=19)||(m===22&&n>=13)||m>=24?0:1)' ||
        fail 'Use Node.js 20.19+, 22.13+ or 24+.'
    [ ! -d "$dest/ws" ] || fail "$dest/ws is a directory."
    mkdir -p "$dest"
    temp_root=$(CDPATH= cd "${TMPDIR:-/tmp}" && pwd)
    work=$(mktemp -d "$temp_root/ws-install.XXXXXXXX")
    stage=
    trap 'rm -rf "$work"; if [ -n "$stage" ]; then rm -rf "$stage"; fi' EXIT
    trap 'exit 1' HUP INT TERM

    git ls-remote --tags --refs "$repo" > "$work/refs" || fail 'Cannot list Workstation tags. Check repository access.'
    # Keep the original tag spelling. Sort its three numeric fields, not dates.
    awk -v re="$stable" '{ sub(/^refs\/tags\//, "", $2); if ($2 ~ re) {
        tag=$2; sub(/^v/, "", $2); print $2, tag, $1
    }}' "$work/refs" > "$work/stable"
    if [ "$version" = latest ]; then
        tag=$(sort -t. -k1,1n -k2,2n -k3,3n "$work/stable" | tail -1 | awk '{print $2}')
        [ -n "$tag" ] || fail 'No stable Workstation tag found. Build a checkout with just release.'
    else
        tag=$(awk -v v="$version" '$2==v {print $2; exit}' "$work/stable")
        if [ -z "$tag" ]; then
            tag=$(awk -v v="${version#v}" '$1==v {print $2; exit}' "$work/stable")
        fi
        [ -n "$tag" ] || fail "No stable tag for $version."
    fi
    oid=$(awk -v tag="$tag" '$2==tag {print $3}' "$work/stable")
    echo "Building Workstation $tag..."
    git init -q "$work/source"
    (
        cd "$work/source"
        ref="refs/tags/$tag"
        git fetch -q --depth=1 --no-tags -- "$repo" "$ref:$ref"
        [ "$(git rev-parse "$ref")" = "$oid" ] || fail 'Tag changed during download. Try again.'
        git checkout -q --detach "$ref"
        npm_config_include=dev cargo build --locked --release --bin ws --target-dir "$work/target"
    )
    stage=$(mktemp -d "$dest/.ws-install.XXXXXXXX")
    install -m 755 "$work/target/release/ws" "$stage/ws"
    "$stage/ws" --example check >/dev/null
    mv -f "$stage/ws" "$dest/ws"
    echo "Installed Workstation $tag in $dest/ws"
    if [ "$(command -v ws || :)" != "$dest/ws" ]; then
        printf 'Put %s first in PATH to use this copy.\n' "$dest"
    fi
    echo "Try: $dest/ws --example ui --port 0"
}

# A partial download must not start an installation.
main "$@"
