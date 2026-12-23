use serde_json::Value;
use std::fs;

use super::fixture::Fixture;
#[test]
fn network_publication_requires_valid_addresses_and_tls() {
    let check = |settings: &str| {
        Fixture::new(&format!(
            "server: {{{settings}}}\nservices: {{api: {{control: {{command: echo}}}}}}\n"
        ))
        .run(&["check"])
        .status
        .success()
    };
    for bad in [
        "port: 0",
        "port: 65536",
        "host: 'https://bad'",
        "host: 192.0.2.12",
        "tls: {cert: file}",
        "host: 0.0.0.0, tls: {cert: cert.pem, key: key.pem}",
    ] {
        assert!(!check(bad), "{bad}");
    }
    assert!(check(
        "host: 0.0.0.0, public_host: dev.example.org, port: 8443, tls: {cert: cert.pem, key: key.pem}"
    ));
    assert!(check("host: '::1', port: 7311"));
}

#[test]
fn nested_yaml_includes_resolve_before_overrides_and_validation() {
    let f = Fixture::new("services: !include parts/apps.yaml\n");
    fs::create_dir(f.0.join("parts")).unwrap();
    for (path, body) in [
        (
            "parts/apps.yaml",
            "api: !include service.yaml\nworker: !include ./service.yaml\n",
        ),
        (
            "parts/service.yaml",
            "<<: !include base.yaml\ntags: [!include tag.yaml]\n",
        ),
        (
            "parts/base.yaml",
            "control: {command: demo}\nname: Original\n",
        ),
        ("parts/tag.yaml", "example\n"),
        (
            "workspace.local.yaml",
            "services: !include parts/overrides.yaml\n",
        ),
        ("parts/overrides.yaml", "api: {name: Updated}\n"),
    ] {
        fs::write(f.0.join(path), body).unwrap();
    }
    f.ok(&["check"]);
    let data: Value = serde_json::from_str(&f.ok(&["status", "--format=json"])).unwrap();
    let rows = data["services"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    for row in rows {
        assert_eq!(
            row["title"],
            if row["name"] == "api" {
                "Updated"
            } else {
                "Original"
            }
        );
        assert_eq!(row["tags"][0], "example");
    }
}

#[test]
fn invalid_includes_fail_with_context() {
    let f = Fixture::new("services: !include apps.yaml\n");
    for (body, expected) in [
        ("!include ./workspace.yaml", "cyclic !include"),
        ("!include missing.yaml", "missing.yaml"),
        ("!include [api]", "expects a file path"),
        ("!include ''", "empty !include"),
        ("api: {}\napi: {}", "duplicate key"),
        ("api: {unknown: true}", "violates"),
    ] {
        fs::write(f.0.join("apps.yaml"), body).unwrap();
        let out = f.run(&["check"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(expected),
            "{body}: {err}"
        );
    }
}
