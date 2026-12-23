# Install and update Workstation

## Install the latest release

Use the [installer](../../scripts/install.sh) on macOS or Linux (AMD64 or
ARM64). It needs `curl`, `tar` with gzip support and either `sha256sum` or
`shasum`. Both platforms use a tar.gz archive containing only `ws`.

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
ws --version
ws --example check
```

Add the export line to your shell profile if needed. Run `command -v ws` to
check which executable your shell finds. The script does not use sudo or
change shell settings. It replaces an existing file named `ws` in the
destination. Choose another directory if you use that name for another tool.

The script reads `SHA256SUMS` from the latest GitHub release, downloads
the matching archive and checks its SHA-256 before extracting `ws`.
A failed download, checksum or extraction leaves the previous version
in place. If a new release is still building, wait for the assets or pin
a previous version with an archive for your platform. For older Linux
releases without tar.gz archives, install the DEB or RPM manually.

Install tools your workspace calls separately, such as Docker Compose v2,
curl for HTTP probes, SSH or your application runtime.

## Review or pin a version

Download the installer and inspect it before running it. Replace `v1.2.3`
with an [existing release](https://github.com/hoknie/workstations/releases).

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh -o install.sh
less install.sh
sh install.sh v1.2.3
```

| Option | Default | Purpose |
| --- | --- | --- |
| `WS_VERSION` | `latest` | Select a stable `vX.Y.Z` or `X.Y.Z`. A command argument takes priority. |
| `WS_INSTALL_DIR` | `$HOME/.local/bin` | Absolute path to the directory for `ws`. |
| `WS_REPO` | `https://github.com/hoknie/workstations` | Trusted HTTPS repository or absolute local mirror with the same release layout. |

To pass settings through a pipeline, set them on the shell running the script.

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | WS_VERSION=v1.2.3 WS_INSTALL_DIR="$HOME/bin" sh
```

## Install a release package

Download the matching file and `SHA256SUMS` from the
[GitHub release](https://github.com/hoknie/workstations/releases).
Replace `0.1.1` in the examples with the published version. The CLI and
dashboard are bundled together. No build tools are needed for these files.

| System | Intel or AMD 64-bit | ARM64 |
| --- | --- | --- |
| macOS | `workstation-0.1.1-macos-amd64.tar.gz` | `workstation-0.1.1-macos-arm64.tar.gz` |
| Linux | `workstation-0.1.1-linux-amd64.tar.gz` | `workstation-0.1.1-linux-arm64.tar.gz` |
| Debian or Ubuntu | `workstation_0.1.1_amd64.deb` | `workstation_0.1.1_arm64.deb` |
| Fedora or RHEL | `workstation-0.1.1-1.x86_64.rpm` | `workstation-0.1.1-1.aarch64.rpm` |

Check `uname -m` for the architecture. Compare the file's SHA-256 with
its entry in `SHA256SUMS` before installing. For example, on Apple Silicon run the following commands.

```sh
shasum -a 256 workstation-0.1.1-macos-arm64.tar.gz
mkdir -p "$HOME/.local/bin"
tar -xzf workstation-0.1.1-macos-arm64.tar.gz -C "$HOME/.local/bin" ws
export PATH="$HOME/.local/bin:$PATH"
```

The macOS archives are not signed with an Apple Developer ID or notarized.
On Linux, use `sha256sum FILE` and extract the matching Linux archive as
above. For a system-wide installation, choose a package manager instead.
The following commands show the x86-64 variants.

| Distribution | Install | Remove |
| --- | --- | --- |
| Debian or Ubuntu | `sudo apt install ./workstation_0.1.1_amd64.deb` | `sudo apt remove workstation` |
| Fedora or RHEL | `sudo dnf install ./workstation-0.1.1-1.x86_64.rpm` | `sudo dnf remove workstation` |

Linux packages install `/usr/bin/ws`. Check `command -v ws` and `ws --version`
if an older user installation takes precedence.

## Build a checkout

To build from source, install Git, a native linker, stable Rust with Cargo,
Node.js 24+ and npm.
If you already have the repository, start at the build command in its root.

```sh
git clone https://github.com/hoknie/workstations.git
cd workstations
cargo build --locked --release --bin ws
mkdir -p "$HOME/.local/bin"
install -m 755 target/release/ws "$HOME/.local/bin/ws"
export PATH="$HOME/.local/bin:$PATH"
ws --example check
```

Cargo installs the locked dashboard dependencies through npm. Use the
[development guide](../development.md) for the optional `just` recipes.

## Update, roll back or remove

Run the installer again to update. Pass a previous tag to roll back.
Let any running operation finish. In each workspace with an open panel,
run `ws ui stop` and then `ws ui` to load the new version. Reuse the original
configuration and port options. Updating the binary leaves project files
and running services alone.

To uninstall, stop any managed services you want to shut down with `ws down`
before stopping the panel. Verify the path with `command -v ws`, then remove
the installed executable for a script or source installation. For a system
package, use the package manager. The workspace,
its environment files, local state and dashboard tokens remain on disk.

Next, [run a service](first-service.md).
