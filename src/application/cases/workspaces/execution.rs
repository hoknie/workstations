use super::{access::Access, permissions::operation, report::Report, session::Session};
use anyhow::{Context, Result, bail, ensure};
use infrastructure::peer::PeerSnapshot;
use infrastructure::{
    environment::{ContextEnv, Vars, expand},
    providers::application_state::ApplicationState,
};
use serde_json::{Value, json};

use workspaces::Diagnostic;
use workspaces::{Workspace, fields, storage::selection::SelectionStore, strings, text};

pub(super) fn execute_locked(
    station: &mut ApplicationState,
    profile: &str,
    action: &str,
    names: &[String],
    task: Option<&str>,
    access: Access<'_>,
    log_offset: u16,
) -> Result<Value> {
    let (binding, peer) = match access {
        Access::Local(binding) => (binding, None),
        Access::Peer(instance) => (None, Some(instance)),
    };
    let observing = action == "observe";
    let action = if observing { "status" } else { action };
    match action {
        "status" | "down" | "profile" | "inspect" | "placement" => {
            ensure!(names.is_empty(), Diagnostic::unexpected_resources())
        }
        "logs" | "action" | "bind" | "variables" | "runtime" => {
            ensure!(names.len() == 1, Diagnostic::expected_resource())
        }
        "up" | "restart" | "stop" => {}
        "up_only" | "restart_only" | "force_stop" => ensure!(
            peer.is_none() && !names.is_empty(),
            Diagnostic::invalid_request()
        ),
        _ => bail!(Diagnostic::unknown_action()),
    }
    ensure!(
        (action == "bind") == binding.is_some(),
        Diagnostic::invalid_binding()
    );
    ensure!(
        action == "variables" || (action == "action") == task.is_some(),
        Diagnostic::invalid_task()
    );
    let mut selection = station.store.load()?;
    let doc = &station.config;
    if let Some(binding) = binding {
        let base = Workspace::resolve(doc, profile, &station.mode)?;
        let name = base.get(&names[0])?.name.clone();
        selection.bind(profile, name, binding);
    }
    let mut ws = Workspace::selected(doc, profile, &station.mode, &selection)?;
    if matches!(action, "up_only" | "restart_only") {
        for name in names {
            let id = ws.get(name)?.name.clone();
            let resource = ws
                .resources
                .get_mut(&id)
                .context(Diagnostic::expected_resource())?;
            ensure!(!resource.placement.remote, Diagnostic::access_denied());
            if resource.placement.method == "compose" {
                resource.placement.control["include_dependencies"] = json!(false);
            }
        }
    }
    if peer.is_some() {
        let id = &names[0];
        ensure!(
            ws.resources.get(id).is_some_and(|r| !r.placement.remote
                && r.placement.method != "command"
                && r.permits(operation(action))),
            Diagnostic::access_denied()
        );
        // A grant covers one resource only. Dependencies must already be running.
        for r in ws.resources.values_mut() {
            if r.name != *id {
                r.placement.readonly = true;
            } else if r.placement.method == "compose" {
                r.placement.control["include_dependencies"] = json!(false);
            }
        }
    }
    if matches!(action, "variables" | "runtime") {
        ensure!(
            !station.preview && profile == station.profile,
            Diagnostic::access_denied()
        );
        ensure!(
            !ws.get(&names[0])?.placement.remote,
            Diagnostic::access_denied()
        );
    }
    if action == "placement" {
        // Resolve bindings without probing endpoints or changing the saved selection.
        let resources = ws
            .resources
            .values()
            .map(|r| {
                json!({
                    "name":r.name, "scope":r.placement.scope, "binding":r.binding.is_some(),
                    "control":if r.placement.remote {"api"} else {&r.placement.method},
                })
            })
            .collect::<Vec<_>>();
        return Ok(json!({"profile":profile,"resources":resources}));
    }
    // Keep the configured default implicit so future YAML changes take effect.
    let remembered = if profile == text(&doc["default_profile"]) {
        ""
    } else {
        profile
    };
    if matches!(action, "bind" | "profile")
        || (!observing && action == "status" && selection.profile != remembered)
    {
        selection.profile = remembered.into();
        station.store.save(selection)?;
        station.profile = profile.into();
    }
    if action == "profile" {
        return Ok(
            json!({"output":format!("Profile - {}",if profile.is_empty(){"default"}else{profile})}),
        );
    }
    let empty = PeerSnapshot::default();
    let mut vars = Vars::new();
    if !station.preview {
        let env = ContextEnv {
            root: &station.paths.root,
            doc,
            ws: &ws,
            cli: &station.vars,
            peers: &empty,
        };
        vars = env.global()?;
        for r in ws.resources.values_mut() {
            if r.raw["autostart"].is_object() {
                let enabled = fields(&r.raw["autostart"])
                    .all(|(key, expected)| vars.get(key).map(String::as_str) == expected.as_str());
                r.raw["autostart"] = Value::Bool(enabled);
            }
            r.dependencies.retain(|dep| {
                dep.when_env
                    .iter()
                    .all(|(key, expected)| vars.get(key) == Some(expected))
            });
        }
    }
    let mut public = Vars::new();
    for (k, v) in fields(&doc["env"]["vars"]) {
        public.insert(k.clone(), text(v).to_owned());
    }
    // Configuring local visibility must never publish the manager environment.
    let global = &doc["env"];
    for key in strings(global.get("endpoint_vars").unwrap_or(&global["public"])) {
        if let Some(v) = vars.get(key) {
            public.insert(key.into(), v.clone());
        }
    }
    for key in strings(&global["private"]) {
        public.remove(key);
    }
    let base = ContextEnv {
        root: &station.paths.root,
        doc,
        ws: &ws,
        cli: &station.vars,
        peers: &empty,
    };
    if let Some(expected) = peer {
        let scope = &doc["scopes"]["registry"][&ws.scope];
        ensure!(
            expected.is_empty() || expand(text(&scope["instance"]), &vars)? == expected,
            Diagnostic::access_denied()
        );
    } else if let [name] = names
        && matches!(action, "up" | "stop" | "restart" | "logs")
        && let Ok(r) = ws.get(name)
        && r.placement.remote
    {
        ensure!(
            !station.preview && r.permits_remote(base.doc, operation(action)),
            Diagnostic::operation_denied(action).at(name)
        );
        let result = infrastructure::peer::operate(&base, r, operation(action), log_offset)?;
        if action == "logs" {
            return Ok(result);
        }
        let mut report = Report::default();
        report.record(&r.name, Diagnostic::command_completed());
        return Ok(report.finish());
    }
    let peers = if peer.is_some()
        || station.preview
        || matches!(action, "inspect" | "stop" | "force_stop" | "down" | "logs")
    {
        PeerSnapshot::default()
    } else {
        let targets = if matches!(action, "status" | "bind") {
            ws.resources.keys().cloned().collect()
        } else {
            let roots = if names.is_empty() {
                ws.resources
                    .values()
                    .filter(|r| {
                        !r.placement.readonly
                            && r.placement.method != "command"
                            && r.raw["autostart"] != false
                    })
                    .map(|r| r.name.clone())
                    .collect()
            } else {
                names.to_vec()
            };
            ws.order(&roots)?
        };
        PeerSnapshot::collect(&base, &targets)
    };
    let env = ContextEnv {
        peers: &peers,
        ..base
    };
    let context = Session {
        env,
        station,
        public,
    };
    if action == "runtime" {
        let resource = ws.get(&names[0])?;
        ensure!(
            matches!(resource.placement.method.as_str(), "local" | "compose"),
            Diagnostic::access_denied()
        );
        return context.runtime(resource)?.details();
    }
    if action == "variables" {
        return context.variables(ws.get(&names[0])?, task);
    }
    if action == "inspect" {
        return context.publication();
    }
    if matches!(action, "bind" | "status") {
        return Ok(context.status(profile));
    }
    ensure!(!station.preview, Diagnostic::preview_read_only());
    context.run(action, names, task, log_offset)
}
