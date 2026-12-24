#!/usr/bin/env bash
# Package a release build. Keep the executable name identical on all targets.
set -euo pipefail
binary=$1
version=$2
out=$3
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || exit 1
target=${4:?Expected a Rust target triple}
case "$target" in
  aarch64-apple-darwin)
    # The Linux runner cannot execute Mach-O. Check the target before archiving.
    file -b "$binary" | grep -E '^Mach-O 64-bit (arm64 executable|executable arm64)([ ,]|$)'
    platform=macos
    arch=arm64 ;;
  x86_64-unknown-linux-musl|aarch64-unknown-linux-musl)
    [[ "$target" == "$(uname -m)-unknown-linux-musl" ]]
    [[ $("$binary" --version) == "ws $version" ]] || { echo "Unexpected ws version" >&2; exit 1; }
    "$binary" --example config check
    platform=linux
    rpm_arch=$(uname -m)
    if [[ $rpm_arch == x86_64 ]]; then arch=amd64; else arch=arm64; fi ;;
  *) echo "Unsupported target: $target" >&2; exit 1 ;;
esac
mkdir -p "$out"
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

# The per-user installer expects a single executable at the archive root.
archive="$out/workstation-$version-$platform-$arch.tar.gz"
install -m 755 "$binary" "$tmp/ws"
COPYFILE_DISABLE=1 tar -czf "$archive" -C "$tmp" ws
tar -xzOf "$archive" ws | cmp "$binary" -
[[ $platform == linux ]] || exit 0

# Linux uses the static musl build. Both packages install exactly /usr/bin/ws.
if readelf -l "$binary" | grep -q INTERP; then
    echo "Expected a static Linux executable" >&2
    exit 1
fi
mkdir -p "$tmp/deb/DEBIAN" "$tmp/deb/usr/bin" "$tmp/rpm/SOURCES"
install -m 755 "$binary" "$tmp/deb/usr/bin/ws"
cat > "$tmp/deb/DEBIAN/control" <<EOF
Package: workstation
Version: $version
Architecture: $arch
Maintainer: Workstation contributors <noreply@github.com>
Depends: procps
Description: Local development service manager with an embedded dashboard
EOF
deb="$out/workstation_${version}_$arch.deb"
dpkg-deb --root-owner-group --build "$tmp/deb" "$deb"
dpkg-deb --extract "$deb" "$tmp/unpack"
cmp "$binary" "$tmp/unpack/usr/bin/ws"

install -m 755 "$binary" "$tmp/rpm/SOURCES/ws"
cat > "$tmp/workstation.spec" <<EOF
Name: workstation
Version: $version
Release: 1
Summary: Local development service manager with an embedded dashboard
License: LicenseRef-Unspecified
Source0: ws
Requires: procps-ng
%global debug_package %{nil}
%global __os_install_post %{nil}

%description
Run local processes and Docker Compose services from the terminal or a browser.

%install
install -Dm755 %{SOURCE0} %{buildroot}/usr/bin/ws

%files
%attr(0755,root,root) /usr/bin/ws
EOF
rpmbuild -bb --define "_topdir $tmp/rpm" "$tmp/workstation.spec"
rpm="$tmp/rpm/RPMS/$rpm_arch/workstation-$version-1.$rpm_arch.rpm"
rpm -qpl "$rpm" | grep -Fx /usr/bin/ws
cp "$rpm" "$out/"
