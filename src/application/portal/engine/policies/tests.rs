use super::target::{after_view, allowed};
use crate::portal::Actor;
use authorization::{Action, AuthorizationRule, AuthorizationTarget};
use serde_json::json;

#[test]
fn view_is_not_rechecked_and_force_stop_still_requires_stop() {
    assert!(after_view(Action::View.as_ref(), |_| panic!(
        "duplicate View"
    )));
    assert!(!after_view(Action::ForceStop.as_ref(), |permission| {
        permission != Action::Stop.as_ref()
    }));
}

#[test]
fn resource_visibility_does_not_grant_workspace_or_sibling_access() {
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"allow":["start"]})).unwrap(),
        AuthorizationRule::decode(&json!({"resource":"app","allow":["view"]})).unwrap(),
    ]);
    let hidden = AuthorizationTarget {
        workspace: "lab",
        profile: "dev",
        resource: "db",
    };
    assert!(!allowed(&actor, hidden, Action::Start.as_ref()));
    let mut status = json!({"profile":"dev","services":[
        {"name":"app","dependencies":["db"],"allowed":["start","stop"]},
        {"name":"db","allowed":["start"]}
    ]});
    actor.project_workspace("lab", &mut status, false).unwrap();
    assert_eq!(status["services"].as_array().unwrap().len(), 1);
    let app = &status["services"][0];
    assert_eq!(app["name"], "app");
    assert_eq!(app["dependencies"], json!([]));
    assert_eq!(app["allowed"], json!(["start", "up"]));
    assert_eq!(status["allowed"], json!([]));
}

#[test]
fn legacy_projection_respects_denials_in_any_profile() {
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"allow":["view","start"]})).unwrap(),
        AuthorizationRule::decode(&json!({"profile":"prod","resource":"db","deny":["view"]}))
            .unwrap(),
        AuthorizationRule::decode(&json!({"profile":"prod","resource":"app","deny":["start"]}))
            .unwrap(),
    ]);
    let mut status = json!({"services":[{"name":"db"},{"name":"app","allowed":["start"]}]});
    actor.project_workspace("lab", &mut status, true).unwrap();
    assert_eq!(status["services"].as_array().unwrap().len(), 1);
    assert_eq!(status["services"][0]["name"], "app");
    assert_eq!(status["services"][0]["allowed"], json!([]));
}

#[test]
fn summary_requires_visibility_and_separate_output_permission() {
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"resource":"db","allow":["output"]})).unwrap(),
        AuthorizationRule::decode(&json!({"resource":"app","allow":["view"]})).unwrap(),
        AuthorizationRule::decode(&json!({"resource":"api","allow":["view","output"]})).unwrap(),
    ]);
    let response = json!({"output":"all","summary":[
        {"resource":"db","output":"hidden"},
        {"resource":"app","output":"private"},
        {"resource":"api","output":"visible"}
    ]});
    let result = actor.limit_output("lab", &json!({"profile":"dev"}), response);
    assert_eq!(
        result,
        json!({"summary":[{"resource":"app"},{"resource":"api","output":"visible"}]})
    );
}

#[test]
fn switching_profiles_checks_every_destination_resource() {
    let actor = Actor::with_rules(vec![
        AuthorizationRule::decode(&json!({"allow":["view","start","stop","switch"]})).unwrap(),
        AuthorizationRule::decode(&json!({"resource":"db","profile":"prod","deny":["start"]}))
            .unwrap(),
    ]);
    let meta = json!({"profile":"dev","profiles":["dev","prod"],"services":[{"name":"api"},{"name":"db"}]});
    let request = json!({"action":"switch","next_profile":"prod"});
    assert!(actor.authorize_command("demo", &request, &meta).is_err());
    let approved = Actor::root()
        .authorize_command("demo", &request, &meta)
        .unwrap();
    assert_eq!(approved["next_profile"], "prod");
}

#[test]
fn stack_selection_excludes_opt_out_and_ignores_forged_grants() {
    let meta = json!({"profile":"","services":[
        {"name":"api","stack":true,"allowed":["start"]},
        {"name":"worker","stack":true,"allowed":["start"],"autostart":false}
    ]});
    let request = json!({"action":"start","startable":["foreign"],"path":"/tmp/untrusted"});
    let command = Actor::root()
        .authorize_command("demo", &request, &meta)
        .unwrap();
    assert_eq!(command["stack"], true);
    assert_eq!(command["resources"], json!(["api"]));
    assert_eq!(command["startable"], json!(["api", "worker"]));
    assert!(command.get("path").is_none());
}
