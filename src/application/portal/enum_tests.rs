use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use strum::VariantArray;

type Catalog = BTreeMap<String, BTreeSet<String>>;

fn check<T: VariantArray + AsRef<str>>(web: &Catalog, name: &str, client_only: &[&str]) {
    let mut expected: BTreeSet<_> = T::VARIANTS
        .iter()
        .map(|v| v.as_ref().to_owned())
        .filter(|v| !v.is_empty())
        .collect();
    expected.extend(client_only.iter().map(|v| v.to_string()));
    assert_eq!(web[name], expected, "{name}");
}

#[test]
fn dashboard_and_manager_share_wire_values() {
    let output = Command::new("node")
        .current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/web"))
        .args(["--input-type=module", "-e", r#"
            const catalog = {};
            for (const file of ["operations", "resources", "accessTypes", "portalTypes", "appearance"]) {
                const model = await import("./src/model/" + file + ".mjs");
                for (const [name, members] of Object.entries(model)) {
                    const values = Object.values(members);
                    if (name in catalog || !Object.isFrozen(members) || new Set(values).size !== values.length)
                        throw new Error(name);
                    catalog[name] = values;
                }
            }
            console.log(JSON.stringify(catalog));
        "#]).output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let web: Catalog = serde_json::from_slice(&output.stdout).unwrap();
    check::<workspaces::Operation>(&web, "Op", &[]);
    check::<workspaces::SocketEvent>(&web, "SocketEvent", &["disconnected"]);
    check::<infrastructure::progress::WaitKind>(&web, "WaitKind", &[]);
    check::<workspaces::Stage>(&web, "JobStage", &["skipped"]);
    check::<workspaces::ResourceState>(&web, "ResourceState", &[]);
    check::<workspaces::ControlMethod>(&web, "Control", &[workspaces::ControlMethod::API]);
    check::<workspaces::DisplayKind>(&web, "ResourceKind", &[]);
    check::<workspaces::ResourceKind>(&web, "ResourceGroup", &[]);
    check::<workspaces::ScopeType>(&web, "ScopeType", &[]);
    check::<workspaces::Health>(&web, "Health", &[]);
    check::<workspaces::Readiness>(&web, "Readiness", &[]);
    check::<portal_domain::NotificationFilter>(&web, "NotificationFilter", &[]);
    check::<portal_domain::OperationStatus>(&web, "JobStatus", &[]);
    check::<super::audit_event::AuditEvent>(&web, "AuditEvent", &[]);
    check::<super::audit_outcome::AuditOutcome>(&web, "AuditOutcome", &["rejected"]);
    check::<super::system_metric::SystemMetric>(&web, "SystemMetric", &[]);
    check::<portal_domain::ConnectionKind>(&web, "ConnectionKind", &["edit"]);
    check::<portal_domain::PortalPage>(&web, "PortalPage", &["resources"]);
    check::<portal_domain::Risk>(&web, "Risk", &[]);
    check::<portal_domain::BulkStrategy>(&web, "BulkStrategy", &[]);
    check::<crate::cases::servers::ServerAction>(&web, "ServerAction", &[]);
    check::<crate::handlers::request::PortalTask>(&web, "PortalTask", &[]);
    check::<authorization::Action>(&web, "PermissionAction", &[]);
    check::<authorization::BuiltinRole>(&web, "BuiltinRole", &[]);
    check::<authorization::GrantKey>(&web, "GrantKey", &[]);
    check::<super::access::AdminAction>(&web, "AdminAction", &[]);
}

#[test]
fn operation_wire_values_round_trip_and_reject_unknown_commands() {
    use workspaces::Operation;
    for op in Operation::VARIANTS {
        let value = serde_json::to_value(op).unwrap();
        assert_eq!(value, op.as_ref());
        assert_eq!(serde_json::from_value::<Operation>(value).unwrap(), *op);
    }
    assert!(serde_json::from_str::<Operation>(r#""not_an_operation""#).is_err());
}
