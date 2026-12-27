# Install and update Workstation

## Install the latest release

Follow the [quick install](../../README.md#install). The [installer](../../scripts/install.sh)
requires curl, tar with gzip and either sha256sum or shasum. It verifies the
archive and installs a single binary with the dashboard included.

To pin a version or change the destination, set options on the receiving shell.
Replace the example tag with a published version.

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh |
  WS_INSTALL_DIR="$HOME/bin" sh -s -- v0.1.1
```

A tag argument overrides `WS_VERSION`. Set `WS_REPO` only for a trusted HTTPS
repository or absolute local mirror with the same layout.

## Install a release package

Download the file for your system (`uname -m`) and `SHA256SUMS` from
[Releases](https://github.com/hoknie/workstations/releases). Compare the
checksum with `shasum -a 256 FILE` on macOS or `sha256sum FILE` on Linux.

| System | Install |
| --- | --- |
| macOS ARM64 or Linux AMD64/ARM64 | `mkdir -p ~/.local/bin` then `tar -xzf FILE -C ~/.local/bin ws` |
| Debian or Ubuntu | `sudo apt install ./FILE.deb` |
| Fedora or RHEL | `sudo dnf install ./FILE.rpm` |

macOS archives are unsigned and unnotarized. Linux packages install `/usr/bin/ws`.
Check `command -v ws` and `ws --version` for older copies on your PATH.

## Build a checkout

Install Git, a native linker, Rust and Cargo 1.101 or later, Node.js 24+ and npm.

```sh
git clone https://github.com/hoknie/workstations.git
cd workstations
cargo build --locked --release --bin ws
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/ws "$HOME/.local/bin/ws"
```

## Update, roll back or remove

Rerun the installer for the latest release or specify an older tag.
Run [`ws ui process restart`](../usage/cli.md#control-the-dashboard) in each open workspace.

Before uninstalling, run `ws down` if you want to stop managed resources,
then `ws ui process stop`. Remove the verified executable or uninstall `workstation`
with your package manager. Workspace files, state and tokens remain on disk.
