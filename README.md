# Workstation

Run local processes and Docker Compose services in dependency order.
Use the CLI or built-in dashboard to check health, follow logs and switch profiles.

## Install

On Apple Silicon or Linux (AMD64 or ARM64), run `brew install hoknie/formula/workstations`
or install `ws` in `~/.local/bin` with the script below.

```sh
curl -fsSL https://raw.githubusercontent.com/hoknie/workstations/main/scripts/install.sh | sh
export PATH="$HOME/.local/bin:$PATH"
ws --version
```

[Packages, source builds and updates](docs/getting-started/install.md)

## Try it without starting services

Run `ws --example ui process start --port 0` in a terminal to open the dashboard in your browser.
Explore **Map** in read-only mode. Close the panel with `ws --example ui process stop`.

## Manage several projects

Run `ws portal catalog workspace add ./workspace.yaml` in each trusted project.
Then run `ws portal process start` anywhere to open your [personal or team catalog](docs/portal/README.md).

## Run a project

In a directory with a trusted `workspace.yaml`, run `ws config check`, then `ws ui process start`.
Choose **Start** for one service or **Start stack** for the selected profile.
For a new project, [run your first service](docs/getting-started/first-service.md).

[Guides](docs/README.md) | [CLI](docs/usage/cli.md) | [Dashboard](docs/usage/dashboard.md) | [Configuration](docs/configuration/README.md) | [Development](docs/development.md) | [Roadmap](ROADMAP.md) | [Changelog](CHANGELOG.md)
