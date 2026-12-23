#!/bin/sh
# Install a prebuilt Workstation release without modifying system packages.
# curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | sh
set -eu
export LC_ALL=C

fail() {
    printf 'Error: %s\n' "$*" >&2
    exit 1
}

download() {
    case "$repo" in
        /*) cp "$repo/releases/$1" "$2" ;;
        *) curl -fsSL --proto '=https' --retry 2 "$repo/releases/$1" -o "$2" ;;
    esac || fail "Cannot download $1. Check the release and its assets."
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
    repo=${WS_REPO:-https://github.com/hoknie/workstations}
    repo=${repo%/}
    repo=${repo%.git}
    dest=${WS_INSTALL_DIR:-"$HOME/.local/bin"}
    case "$dest" in /*) ;; *) fail 'WS_INSTALL_DIR must be an absolute path.' ;; esac
    case "$repo" in https://*|/*) ;; *) fail 'Use an HTTPS URL or an absolute mirror path for WS_REPO.' ;; esac
    [ ! -d "$dest/ws" ] || fail "$dest/ws is a directory."
    stable='^(0|[1-9][0-9]*)[.](0|[1-9][0-9]*)[.](0|[1-9][0-9]*)$'
    if [ "$version" = latest ]; then
        release=latest/download
    else
        version=${version#v}
        case "$version" in *[!0-9.]*) fail 'Expected latest or a stable version such as v1.2.3.' ;; esac
        printf '%s\n' "$version" | grep -Eq "$stable" || fail 'Invalid version. Try v1.2.3.'
        release=download/v$version
    fi

    case "$(uname -m)" in
        x86_64|amd64) arch=amd64 ;;
        arm64|aarch64) arch=arm64 ;;
        *) fail 'Expected an AMD64 or ARM64 machine.' ;;
    esac
    prefix=workstation-
    case "$(uname -s)" in
        Darwin) platform=macos ;;
        Linux) platform=linux ;;
        *) fail 'Workstation supports macOS and Linux.' ;;
    esac
    suffix="-$platform-$arch.tar.gz"

    work=$(mktemp -d "${TMPDIR:-/tmp}/ws-install.XXXXXXXX")
    stage=
    trap 'rm -rf "$work"; if [ -n "$stage" ]; then rm -rf "$stage"; fi' EXIT
    trap 'exit 1' HUP INT TERM

    # Resolve latest once. Pin the archive URL to the version in the manifest.
    download "$release/SHA256SUMS" "$work/sums"
    match=$(awk -v p="$prefix" -v s="$suffix" -v re="$stable" -v want="$version" '
        NF == 2 && length($1) == 64 && $1 ~ /^[0-9a-f]+$/ && index($2,p) == 1 {
            v=substr($2,length(p)+1,length($2)-length(p)-length(s))
            if (v ~ re && (want=="latest" || v==want) && $2==p v s) {
                print v, $1
                count++
            }
        }
        END { if (count != 1) exit 1 }
    ' "$work/sums") || {
        if [ "$platform-$arch" = macos-amd64 ]; then
            fail 'No Intel Mac archive in this release. Current macOS builds require Apple Silicon.'
        fi
        fail "Expected one $platform-$arch archive in SHA256SUMS for $version. Check the release assets."
    }
    version=${match% *}
    expected=${match#* }
    asset=$prefix$version$suffix
    echo "Downloading $asset..."
    download "download/v$version/$asset" "$work/archive"
    if command -v sha256sum >/dev/null; then
        actual=$(sha256sum < "$work/archive")
    else
        actual=$(shasum -a 256 < "$work/archive")
    fi
    [ "${actual%% *}" = "$expected" ] || fail "SHA-256 mismatch for $asset."

    tar -xzOf "$work/archive" ws > "$work/ws"
    [ -s "$work/ws" ] || fail "Missing executable in $asset."
    mkdir -p "$dest"
    stage=$(mktemp -d "$dest/.ws-install.XXXXXXXX")
    install -m 755 "$work/ws" "$stage/ws"
    mv -f "$stage/ws" "$dest/ws"
    echo "Installed Workstation v$version in $dest/ws"
    if [ "$(command -v ws || :)" != "$dest/ws" ]; then
        printf 'Put %s first in PATH to use this copy.\n' "$dest"
    fi
}

# A partial download must not start an installation.
main "$@"
