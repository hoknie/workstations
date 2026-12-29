use anyhow::Result;
use infrastructure::{
    environment::ContextEnv, peer::PeerSnapshot, providers::application_state::ApplicationState,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use workspaces::ControlMethod;
use workspaces::Operation as Op;

use workspaces::{fields, storage::selection::SelectionStore};

/// A command is checked against a cheap description of the active graph.
/// Its revision also covers included YAML and persistent bindings.
pub(in crate::portal::engine) fn describe(station: &ApplicationState) -> Result<Value> {
    describe_target(station, None)
}

pub(in crate::portal::engine) fn describe_target(
    station: &ApplicationState,
    target: Option<String>,
) -> Result<Value> {
    let selection = station.store.load()?;
    let ws = selection.resolve_workspace(&station.config, &station.profile, station.mode)?;
    let revision = Sha256::digest(serde_json::to_vec(&(
        &station.paths.root,
        &station.config,
        &station.profile,
        station.mode,
        selection,
    ))?);
    let env = ContextEnv {
        root: &station.paths.root,
        doc: &station.config,
        ws: &ws,
        cli: &station.vars,
        peers: &PeerSnapshot::default(),
    };
    let variables = if !station.preview
        && ws
            .resources
            .values()
            .any(|r| r.raw["autostart"].is_object())
    {
        env.global()?
    } else {
        Default::default()
    };
    let mut services = Vec::new();
    for r in ws.resources.values() {
        let allowed = [Op::Start, Op::Restart, Op::Stop, Op::Logs]
            .into_iter()
            .filter(|op| {
                r.permits(*op) || (r.placement.remote && r.permits_remote(&station.config, *op))
            })
            .collect::<Vec<_>>();
        let tasks = fields(&r.placement.control["actions"])
            .filter(|(_, task)| r.permits_task(task))
            .map(|(key, task)| json!({"id":key,"operation":task["operation"]}))
            .collect::<Vec<_>>();
        let auto = &r.raw["autostart"];
        let autostart = auto != false
            && fields(auto)
                .all(|(key, expected)| variables.get(key).map(String::as_str) == expected.as_str());
        services.push(json!({
            "name":r.name, "allowed":allowed, "tasks":tasks,
            "stack": !r.placement.remote && r.placement.method!=ControlMethod::Command,
            "remote":r.placement.remote, "autostart":autostart
        }));
    }
    let profiles = fields(&station.config["profiles"])
        .map(|(key, _)| key)
        .collect::<Vec<_>>();
    let mut info = json!({"profile":station.profile,"profiles":profiles,"default_profile":station.config["default_profile"],
        "services":services,"revision":format!("{revision:x}"),"preview":station.preview});
    if let Some(resource) = target {
        let root = ws.get(&resource)?;
        anyhow::ensure!(
            root.name == resource && !root.placement.remote,
            "invalid target"
        );
        let mut deps = ws.order(&[resource])?;
        deps.pop();
        info["dependencies"] = json!(deps);
    }
    Ok(info)
}
