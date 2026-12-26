# Run your first service

Use an empty directory and a free local port. This example needs Node.js
and curl. It serves a single response on loopback and does not use Docker.

## 1. Create a workspace

```sh
mkdir ws-demo
cd ws-demo
```

Save the following as `workspace.yaml`. Workstation runs YAML commands with
your user permissions. Review unfamiliar configurations before using them.

```yaml
version: 1
name: Hello
scopes:
  default: local
  registry:
    local: {type: local, read_only: false}
services:
  api:
    name: Hello API
    endpoints:
      http: {url: 'http://127.0.0.1:8090'}
    healthcheck:
      http: {url: 'http://127.0.0.1:8090'}
      interval: 250ms
      retries: 20
    control:
      local:
        read_only: false
        wait_healthy: true
        run: |
          exec node -e '
            const http = require("node:http")
            http.createServer((req, res) => res.end("hello\n"))
              .listen(8090, "127.0.0.1", () => console.log("Ready"))
          '
        actions:
          version: {name: Node.js version, command: node --version}
```

If port 8090 is busy, change it in all three places. The endpoint is the
address shown in the panel. The health check verifies that the app responds.
The launch command starts the actual server.

## 2. Validate and start

```sh
ws config check
ws up api
ws status
curl -fsS http://127.0.0.1:8090
```

Check that `ws config check` reports your file and one resource. After startup,
`ws status` should show a running, healthy API and curl should print `hello`.

## 3. Inspect it

```sh
ws logs api
ws action api version
ws ui process start --port 0
```

Look for `Ready` in the logs. The action prints the Node.js version. The
dashboard opens in your browser. Select **Hello API** to see its endpoint,
health and actions. To use [another browser](../usage/dashboard.md), run
`ws ui browser pair` in the same directory.

## 4. Clean up

```sh
ws stop api
ws status
ws ui process stop
```

The API should now be stopped. You can start it again with `ws up api`.
To use your own app, change `run`, the endpoint and the health check together.
See [workspace configuration](../configuration/README.md).
