#!/usr/bin/env bash
# Run against a disposable database and a private HTTPS listener.
set -eu
bin=$1
tmp=$(mktemp -d /tmp/ws-portal.XXXXXXXX)
docker_home=$HOME
db=
cleanup() {
    HOME="$tmp" "$bin" portal --team process stop >/dev/null 2>&1 || true
    if [ -n "$db" ]; then HOME="$docker_home" docker rm -fv "$db" >/dev/null; fi
    rm -rf "$tmp"
}
trap cleanup EXIT
password=$(openssl rand -hex 24)
db=$(docker run --rm -d -e POSTGRES_PASSWORD="$password" -p 127.0.0.1::5432 postgres:17-alpine)
for _ in {1..60}; do
    if docker exec "$db" pg_isready -h 127.0.0.1 -U postgres >/dev/null; then break; fi
    sleep 1
done
port=$(docker port "$db" 5432/tcp | cut -d: -f2)
export HOME="$tmp"
unset WS_PORTAL_KEY WS_PORTAL_KEY_FILE
export TEST_DATABASE="postgres://postgres:$password@127.0.0.1:$port/postgres"
printf '%s\n' '[req]' 'distinguished_name=dn' 'x509_extensions=ext' '[dn]' '[ext]' 'subjectAltName=IP:127.0.0.1' 'basicConstraints=CA:TRUE' > "$tmp/openssl.cnf"
openssl req -config "$tmp/openssl.cnf" -newkey rsa:2048 -nodes -x509 -days 1 -subj /CN=localhost \
    -keyout "$tmp/key.pem" -out "$tmp/cert.pem" 2>/dev/null
portal() { "$bin" portal --team "$@"; }
portal config init
cfg=$tmp/.config/workstation/portal-server.yaml
cat >> "$cfg" <<EOF
port: 0
tls: {cert: "$tmp/cert.pem", key: "$tmp/key.pem"}
database: env:TEST_DATABASE
api_docs: true
backups: {enabled: false}
EOF
portal config check
portal config render | grep -q env:TEST_DATABASE
portal config sync
origin=$(portal process start)
curl --cacert "$tmp/cert.pem" -fsS "${origin}health/ready" | grep -q true
curl --cacert "$tmp/cert.pem" -fsS "${origin}docs" | grep -q 'Portal API'
test "$(curl --cacert "$tmp/cert.pem" -s -H 'Host: wrong.test' -o /dev/null -w '%{http_code}' "${origin}metrics")" = 403
portal process stop
portal maintenance backup
snapshot=$(find "$tmp" -name '*.wsb' | head -1)
portal maintenance restore "$snapshot" --confirm
if WS_PORTAL_KEY=$(openssl rand -base64 32) portal maintenance audit >/dev/null 2>&1; then
    echo "A different master key must fail" >&2
    exit 1
fi
portal maintenance audit >/dev/null
echo "Portal PostgreSQL, HTTPS and restore passed"
node tests/portal-backup.mjs "$bin" "$tmp"
