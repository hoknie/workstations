use serde_json::Value;
use std::fs;

use super::fixture::Fixture;
#[test]
fn network_publication_requires_valid_addresses_and_tls() {
    let check = |settings: &str| {
        Fixture::new(&format!(
            "server: {{{settings}}}\nservices: {{api: {{control: {{command: echo}}}}}}\n"
        ))
        .run(&["config", "check"])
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
    f.ok(&["config", "check"]);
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
        (
            "api: {unknown: true}",
            "/services/api/unknown: unknown field",
        ),
    ] {
        fs::write(f.0.join("apps.yaml"), body).unwrap();
        let out = f.run(&["config", "check"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(expected),
            "{body}: {err}"
        );
    }
}

#[test]
fn schema_errors_follow_nested_sources_and_local_overrides() {
    let f = Fixture::new("services: !include apps.yaml\n");
    for (file, body) in [
        (
            "apps.yaml",
            "# Services\napi: !include api.yaml\nworker: !include worker.yaml\n",
        ),
        (
            "api.yaml",
            "control: {command: demo}\n\n# Web links\nlinks: {Metrics: hidden}\n",
        ),
        ("worker.yaml", "<<: !include base.yaml\nurls: [true]\n"),
        (
            "base.yaml",
            "# Base\ncontrol: {command: demo}\ninvalid: hidden\n",
        ),
        (
            "workspace.local.yaml",
            "services:\n  worker: !include patch.yaml\n",
        ),
        (
            "patch.yaml",
            "urls:\n  - https://example.invalid\n  - false\n",
        ),
    ] {
        fs::write(f.0.join(file), body).unwrap();
    }
    let out = f.run(&["config", "check"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    for hint in [
        "api.yaml:4: /services/api/links: expected array, got object",
        "base.yaml:3: /services/worker/invalid: unknown field",
        "patch.yaml:3: /services/worker/urls/1: expected string, got boolean",
    ] {
        assert!(err.contains(hint), "{err}");
    }
    assert!(!err.contains("hidden"));
}

#[test]
fn include_errors_identify_the_directive_and_invalid_document() {
    let f = Fixture::new("services: !include apps.yaml\n");
    fs::write(
        f.0.join("apps.yaml"),
        "# list\n\napi: !include missing.yaml\n",
    )
    .unwrap();
    let missing = f.run(&["config", "check"]);
    let err = String::from_utf8_lossy(&missing.stderr);
    assert!(!missing.status.success());
    assert!(
        err.contains("apps.yaml:3: !include") && err.contains("missing.yaml"),
        "{err}"
    );
    fs::write(f.0.join("missing.yaml"), "name: API\ncontrol: ]\n").unwrap();
    let invalid = f.run(&["config", "check"]);
    let err = String::from_utf8_lossy(&invalid.stderr);
    assert!(!invalid.status.success());
    assert!(
        err.contains("missing.yaml:2:") && err.contains("invalid YAML"),
        "{err}"
    );
}

#[test]
fn directory_includes_keep_stems_origins_and_nested_paths() {
    let f =
        Fixture::new("services: !include ./apps/*.yaml\ninfrastructure: !include ./infra/*.yml\n");
    fs::create_dir_all(f.0.join("apps/ignored.yaml")).unwrap();
    fs::create_dir(f.0.join("infra")).unwrap();
    let error = || {
        let out = f.run(&["config", "check"]);
        assert!(!out.status.success());
        String::from_utf8(out.stderr).unwrap()
    };
    assert!(error().contains("No files match"));
    for (path, value) in [
        ("apps/worker.yaml", "control: !include ../control.yml"),
        ("apps/api.v2.yaml", "control: {command: demo}"),
        ("apps/ignored.yml", "invalid: true"),
        ("infra/db.yml", "control: {command: demo}"),
        ("control.yml", "command: demo"),
    ] {
        fs::write(f.0.join(path), value).unwrap();
    }
    f.ok(&["config", "check"]);
    let data = config::load(&f.0.join("workspace.yaml")).unwrap();
    assert_eq!(data["services"].as_object().unwrap().len(), 2);
    assert_eq!(data["services"]["api.v2"]["control"]["command"], "demo");
    assert_eq!(data["infrastructure"]["db"]["control"]["command"], "demo");
    let api = f.0.join("apps/api.v2.yaml");
    fs::write(&api, "control: {command: demo}\nurls: [true]").unwrap();
    let err = error();
    assert!(
        err.contains("api.v2.yaml:2") && err.contains("/services/api.v2/urls"),
        "{err}"
    );
    fs::write(&api, "!include ./*.yaml").unwrap();
    assert!(error().contains("cyclic !include"));
}

#[test]
fn sync_checks_unexpanded_resource_includes_and_follows_directory_changes() {
    let f = Fixture::new("services: !include ./apps/*.yaml\n");
    fs::create_dir(f.0.join("apps")).unwrap();
    let api = f.0.join("apps/api.yaml");
    let raw = "dependencies: !include ../deps.yaml\ncontrol:\n  local:\n    <<: !include ../base.yaml\n    actions:\n      <<: !include ../actions.yaml\n";
    fs::write(&api, raw).unwrap();
    fs::write(f.0.join("deps.yaml"), "- worker\n").unwrap();
    fs::write(f.0.join("base.yaml"), "run: demo\n").unwrap();
    fs::write(f.0.join("actions.yaml"), "test: {command: demo}\n").unwrap();
    fs::write(f.0.join("apps/worker.yaml"), "control: {command: demo}\n").unwrap();
    f.ok(&["init", "--auto-complete=jetbrains"]);
    f.ok(&["config", "check"]);
    let schemas = f.0.join(".schemas");
    let schema: Value =
        serde_json::from_slice(&fs::read(schemas.join("services.api.schema.json")).unwrap())
            .unwrap();
    let validator = jsonschema::draft7::new(&schema).unwrap();
    let mut doc: Value = yaml_serde::from_str(&raw.replace("!include ", "")).unwrap();
    assert!(validator.is_valid(&doc), "{:?}", validator.validate(&doc));
    doc["control"]["local"] = serde_json::json!({});
    assert!(!validator.is_valid(&doc));
    doc["control"]["local"] = serde_json::json!({"run":"demo"});
    doc["dependencies"] = serde_json::json!(42);
    assert!(!validator.is_valid(&doc));
    assert!(
        schemas
            .join("services.api.dependencies.schema.json")
            .is_file()
    );
    assert!(!f.0.join("apps/*.yaml").exists());
    fs::rename(api, f.0.join("apps/new.yaml")).unwrap();
    f.ok(&["config", "sync"]);
    assert!(schemas.join("services.new.schema.json").is_file());
    assert!(!schemas.join("services.api.schema.json").exists());
}
