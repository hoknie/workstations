# Workstation

Start a development stack with one command. Workstation runs local processes
and Docker Compose services in dependency order. Use the same YAML file to
inspect health, read logs and switch between local and shared resources from
the terminal or a browser.

## Install

Download a [release package](docs/getting-started/install.md#install-a-release-package)
for macOS or Linux. See the [changelog](CHANGELOG.md) for recent changes.

To build from source, install Git, stable Rust with Cargo, Node.js 24+ and npm.
The installer builds the latest stable Git tag and puts the single `ws`
executable in `~/.local/bin`. The dashboard is built in.

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
ws --version
```

Before the first tag, use the [checkout instructions](docs/getting-started/install.md#build-a-checkout).
See [installation and updates](docs/getting-started/install.md) to select a version or change the destination.

## Try it without starting services

```sh
ws --example ui --port 0
```

Open the full link printed in your terminal. Keep it private. Select **Map**
to see dependencies or **Environments** to compare profiles. The example
does not run commands or probe endpoints. Stop it with `ws --example ui stop`.

## Run your first service

Follow the [five-minute walkthrough](docs/getting-started/first-service.md)
to run a local HTTP server, check its health and stop it. If you already
have a trusted `workspace.yaml`, start in its directory.

```sh
ws check
ws status
ws ui
```

Use **Start** on one resource or **Start stack** for the whole profile.
Run `ws ui stop` to close the panel. Run `ws down` to stop managed resources.

## Guides

- [User guide and troubleshooting](docs/README.md)
- [Daily commands](docs/usage/cli.md) and [dashboard](docs/usage/dashboard.md)
- [Configure a workspace](docs/configuration/README.md) and [connect to shared infrastructure](docs/configuration/sharing.md)
- [Annotated YAML](config/config.example.yaml) and [JSON Schema](assets/workspace.schema.json)
- [Development](docs/development.md) and [architecture](ARCHITECTURE.md)
