use super::{
    connection::{connect, receive},
    fixture::Project,
};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    net::TcpStream,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    time::{Duration, Instant},
};
use tungstenite::Message;

fn fixture(config: &str) -> Project {
    let p = Project(PathBuf::from("/tmp").join(format!("ws-{}", uuid::Uuid::new_v4())));
    fs::create_dir(&p.0).unwrap();
    fs::write(p.0.join("workspace.yaml"),format!("version: 1\nscopes: {{default: local, registry: {{local: {{type: local,instance: test}}}}}}\n{config}")).unwrap();
    p
}
fn script(p: &Project, name: &str, code: &str) {
    let path = p.0.join(name);
    fs::write(&path, format!("#!/bin/sh\n{code}")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}
fn launch(p: &Project) -> (String, String) {
    let output = p
        .ws()
        .env("PATH", &p.0)
        .env_remove("WS_PEER_KEY")
        .args(["start", "--port", "0"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let url = String::from_utf8(output.stdout).unwrap();
    let (host, key) = url
        .trim()
        .split_once("http://")
        .map(|(_, address)| address)
        .unwrap()
        .split_once("/#")
        .unwrap();
    (host.to_owned(), key.to_owned())
}
#[test]
fn hosts_stream_independently_across_polls() {
    let mut config = String::from("services:\n");
    for n in 0..9 {
        config += &format!(
            "  a{n}: {{control: {{compose: {{workspace: 'ssh://slow/tmp',file: compose.yml,project: example,services: [api]}}}}}}\n"
        );
    }
    config += "  z: {control: {compose: {file: compose.yml,project: example,services: [api]}}}\n";
    let p = fixture(&config);
    script(
        &p,
        "ssh",
        r#"/bin/cat >/dev/null
echo call >> "$HOME/remote"
n=0
while [ ! -e "$HOME/release" ] && [ "$n" -lt 180 ]; do /bin/sleep 0.1; n=$((n+1)); done
echo '["example","api","False","running","healthy","Up"]'"#,
    );
    script(
        &p,
        "docker",
        r#"echo call >> "$HOME/local"
if [ ! -e "$HOME/second" ]; then echo '["example","api","False","running","healthy","Up"]'; fi"#,
    );
    let (host, key) = launch(&p);
    let mut socket = connect(&host, &key);
    socket
        .get_ref()
        .set_read_timeout(Some(Duration::from_secs(12)))
        .unwrap();
    let start = Instant::now();
    socket
        .send(Message::text(r#"{"id":"open","action":"layout"}"#))
        .unwrap();
    let first = receive(&mut socket, |v| v["type"] == "status");
    let rows = &first["data"]["services"];
    assert_eq!(rows[0]["state"], "unreported", "{first}");
    assert_eq!(rows[9]["state"], "running");
    eprintln!("fast host {:?}", start.elapsed());
    fs::write(p.0.join("second"), "").unwrap();
    let next = receive(&mut socket, |v| {
        v["data"]["services"][9]["state"] == "absent"
    });
    assert_eq!(next["data"]["services"][0]["state"], "unreported");
    eprintln!("fast refreshed {:?}", start.elapsed());
    fs::write(p.0.join("release"), "").unwrap();
    let done = receive(&mut socket, |v| {
        v["data"]["services"][0]["state"] == "running"
    });
    assert_eq!(done["data"]["services"][9]["state"], "absent");
    assert_eq!(fs::read_to_string(p.0.join("remote")).unwrap(), "call\n");
    assert_eq!(
        fs::read_to_string(p.0.join("local")).unwrap(),
        "call\ncall\n"
    );
    eprintln!("slow host {:?}", start.elapsed());
}

#[test]
fn peer_states_return_before_health_and_reuse_result() {
    let p = fixture(
        r#"server: {enabled: true}
services:
  api:
    control: {compose: {file: compose.yml, project: example, services: [api]}}
    healthcheck: {http: {url: 'http://localhost/slow'}}
"#,
    );
    script(
        &p,
        "docker",
        r#"echo '["example","api","False","running","healthy","Up"]'"#,
    );
    script(
        &p,
        "curl",
        r#"echo call >> "$HOME/checks"
n=0
while [ ! -e "$HOME/release" ] && [ "$n" -lt 60 ]; do /bin/sleep 0.1; n=$((n+1)); done
printf 503"#,
    );
    let (host, key) = launch(&p);
    let mut socket = connect(&host, &key);
    socket
        .send(Message::text(
            r#"{"id":"admin","action":"admin","task":"generate"}"#,
        ))
        .unwrap();
    let token = receive(&mut socket, |v| v["id"] == "admin")["data"]["token"]
        .as_str()
        .unwrap()
        .to_owned();
    let get = |extra: &str| {
        let mut tcp = TcpStream::connect(&host).unwrap();
        tcp.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
        write!(tcp,"GET /api/v1/snapshot HTTP/1.1\r\nHost: {host}\r\nAuthorization: Bearer {token}\r\n{extra}Connection: close\r\n\r\n").unwrap();
        let mut response = String::new();
        tcp.read_to_string(&mut response).unwrap();
        assert!(response.starts_with("HTTP/1.1 200"), "{response}");
        let body: Value = serde_json::from_str(response.split_once("\r\n\r\n").unwrap().1).unwrap();
        body["services"][0].clone()
    };
    let header = "X-Workstation-States: 1\r\n";
    let start = Instant::now();
    let first = get(header);
    assert_eq!(first["state"], "running");
    assert_eq!(first["health_pending"], true);
    assert_eq!(get(header)["health_pending"], true);
    eprintln!("two peer state responses {:?}", start.elapsed());
    fs::write(p.0.join("release"), "").unwrap();
    for _ in 0..30 {
        if get(header)["health"] == "unhealthy" {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(get(header)["health"], "unhealthy");
    assert_eq!(fs::read_to_string(p.0.join("checks")).unwrap(), "call\n");
    assert_eq!(get("")["health"], "unhealthy");
}

#[test]
fn peer_scopes_do_not_block_each_other_or_local_docker() {
    let p = fixture(
        r#"default_profile: mixed
profiles:
  mixed:
    scope: local
    overrides:
      services:
        remote: {scope: dev}
        other: {scope: qa}
services:
  remote: {control: {command: dummy}}
  other: {control: {command: dummy}}
  client:
    dependencies: [remote]
    control: {compose: {project: example, file: compose.yml, services: [client]}}
    healthcheck: {http: {url: '${services.remote.endpoints.http.url}'}}
  fast: {control: {compose: {project: example, file: compose.yml, services: [fast]}}}
"#,
    );
    fs::write(
        p.0.join("workspace.local.yaml"),
        r#"scopes:
  registry:
    dev: {type: sandbox, url: 'https://slow.invalid', api_key: fake-key, instance: dev}
    qa: {type: sandbox, url: 'https://fast.invalid', api_key: fake-key, instance: qa}
"#,
    )
    .unwrap();
    script(
        &p,
        "docker",
        r#"echo call >> "$HOME/docker-calls"
echo '["example","client","False","running","healthy","Up"]'
echo '["example","fast","False","running","healthy","Up"]'"#,
    );
    script(
        &p,
        "curl",
        r#"case "$*" in
*http://example.invalid/health*) printf 200; exit 0;;
*"X-Workstation-States: 1"*) ;;
*) exit 2;;
esac
read header
case "$*" in
*slow.invalid*)
echo call >> "$HOME/slow-calls"
n=0
while [ ! -e "$HOME/release" ] && [ "$n" -lt 60 ]; do /bin/sleep 0.1; n=$((n+1)); done
echo '{"instance":"dev","services":[{"name":"remote","kind":"app","state":"running","health":"healthy","endpoints":{"http":"http://example.invalid/health"}}]}' ;;
*fast.invalid*) echo '{"instance":"qa","services":[{"name":"other","kind":"app","state":"running","health_pending":true,"health":"unchecked"}]}' ;;
esac"#,
    );
    let (host, key) = launch(&p);
    let mut socket = connect(&host, &key);
    socket
        .send(Message::text(r#"{"id":"open","action":"layout"}"#))
        .unwrap();
    let frame = receive(&mut socket, |v| {
        v["data"]["services"][1]["state"] == "running"
            && v["data"]["services"][2]["state"] == "running"
    });
    assert_eq!(frame["data"]["services"][3]["state"], "unreported");
    assert_eq!(frame["data"]["services"][2]["health_pending"], true);
    fs::write(p.0.join("release"), "").unwrap();
    let frame = receive(&mut socket, |v| {
        v["data"]["services"][0]["health"] == "healthy"
    });
    assert_eq!(frame["data"]["services"][3]["state"], "running");
    assert_eq!(
        fs::read_to_string(p.0.join("slow-calls")).unwrap(),
        "call\n"
    );
    assert_eq!(
        fs::read_to_string(p.0.join("docker-calls")).unwrap(),
        "call\n"
    );
}
