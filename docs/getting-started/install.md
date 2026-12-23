# Install and update Workstation

## Requirements

Use macOS or Linux with Git, a native linker, stable Rust with Cargo, Node.js
and npm. Node.js 24+ is recommended. The installer also accepts 20.19+ on
the 20 line and 22.13+ on the 22 line. Downloading source and dependencies
requires network access unless you use a local mirror and cached packages.

After installation, the CLI, dashboard and read-only example run from one
binary. Install tools your workspace calls separately, such as Docker
Compose v2, curl for HTTP probes, SSH or your application runtime.

## Install the latest stable tag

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

The [installer](../../scripts/install.sh) lists Git tags, selects the highest
stable version and builds it in a temporary directory. It compares version
numbers, so 1.10.0 wins over 1.9.9. It ignores preview tags, branches and
release dates. It checks the embedded example before replacing the executable.
A failed download or build leaves the previous version in place.

## Review or pin a version

Download the installer and inspect it before running it. Replace `v1.2.3`
with an [existing stable tag](https://github.com/hoknie/workstations/tags).

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh -o install.sh
less install.sh
sh install.sh v1.2.3
```

| Option | Default | Purpose |
| --- | --- | --- |
| `WS_VERSION` | `latest` | Select a stable `vX.Y.Z` or `X.Y.Z`. A command argument takes priority. |
| `WS_INSTALL_DIR` | `$HOME/.local/bin` | Absolute path to the directory for `ws`. |
| `WS_REPO` | `https://github.com/hoknie/workstations.git` | Trusted Git URL or absolute local repository path. The build executes code from this repository. |

To pass settings through a pipeline, set them on the shell running the script.

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | WS_VERSION=v1.2.3 WS_INSTALL_DIR="$HOME/bin" sh
```

## Build a checkout

Use this path before the first stable tag or to try the current branch.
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
only the installed executable, normally `~/.local/bin/ws`. The workspace,
its environment files, local state and dashboard tokens remain on disk.

Next, [run a service](first-service.md).
