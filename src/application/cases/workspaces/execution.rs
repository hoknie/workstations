use super::{access::Access, report::Report, session::Session};
use crate::cases::workspaces::WorkspaceCommand;
use anyhow::{Context, Result, bail, ensure};
use infrastructure::peer::PeerSnapshot;

use infrastructure::{
    environment::{ContextEnv, Vars, expand},
    providers::application_state::ApplicationState,
};
use serde_json::{Value, json};
use workspaces::ControlMethod;

use workspaces::{Diagnostic, Operation as Op};
use workspaces::{Workspace, fields, storage::selection::SelectionStore, strings, text};

pub(crate) fn execute_locked(
    station: &mut ApplicationState,
    WorkspaceCommand {
        profile,
        operation: requested,
        names,
        task,
        log_offset,
    }: WorkspaceCommand<'_>,
    access: Access<'_>,
) -> Result<Value> {
    let partial = match &access {
        Access::Watch { partial, .. } => Some(*partial),
        _ => None,
    };
    let (binding, peer, startable, parallelism) = match access {
        Access::Local(binding) => (binding, None, None, None),
        Access::Watch { permitted, .. } => (None, None, permitted, None),
        Access::Peer(instance) => (None, Some(instance), None, None),
        Access::Portal(binding, permitted, limit) => (binding, None, Some(permitted), limit),
    };
    let observing = matches!(requested, Op::Observe | Op::Layout);
    let probe = !matches!(requested, Op::Layout | Op::InspectLayout);
    let action = match requested {
        Op::Observe | Op::Layout => Op::Status,
        Op::InspectLayout => Op::Inspect,
        other => other,
    };
    match action {
        Op::Status | Op::Down | Op::Profile | Op::Inspect | Op::Placement => {
            ensure!(names.is_empty(), Diagnostic::unexpected_resources())
        }
        Op::Logs | Op::Action | Op::Bind | Op::Variables | Op::Runtime => {
            ensure!(names.len() == 1, Diagnostic::expected_resource())
        }
        Op::Up | Op::Restart | Op::Stop => {}
        Op::UpOnly | Op::RestartOnly | Op::ForceStop => ensure!(
            peer.is_none() && !names.is_empty(),
            Diagnostic::invalid_request()
        ),
        _ => bail!(Diagnostic::unknown_action()),
    }
    ensure!(
        (action == Op::Bind) == binding.is_some(),
        Diagnostic::invalid_binding()
    );
    ensure!(
        action == Op::Variables || (action == Op::Action) == task.is_some(),
        Diagnostic::invalid_task()
    );
    let mut selection = station.store.load()?;
    let doc = &station.config;
    if let Some(binding) = binding {
        let base = Workspace::resolve(doc, profile, station.mode)?;
        let name = base.get(&names[0])?.name.clone();
        selection.bind(profile, name, binding);
    }
    let mut ws = selection.resolve_workspace(doc, profile, station.mode)?;
    if !observing && let Some(startable) = startable {
        // An operator may use an existing prerequisite without permission to start it.
        // Compose must never start unapproved dependencies on the operator's behalf.
        for r in ws.resources.values_mut() {
            if !names.contains(&r.name) && !startable.contains(&r.name) {
                r.placement.readonly = true;
            }
            if r.placement.method == ControlMethod::Compose {
                r.placement.control["include_dependencies"] = json!(false);
            }
        }
    }
    if matches!(action, Op::UpOnly | Op::RestartOnly) {
        for name in names {
            let id = ws.get(name)?.name.clone();
            let resource = ws
                .resources
                .get_mut(&id)
                .context(Diagnostic::expected_resource())?;
            ensure!(!resource.placement.remote, Diagnostic::access_denied());
            if resource.placement.method == ControlMethod::Compose {
                resource.placement.control["include_dependencies"] = json!(false);
            }
        }
    }
    if peer.is_some() {
        let id = &names[0];
        ensure!(
            ws.resources.get(id).is_some_and(|r| !r.placement.remote
                && r.placement.method != ControlMethod::Command
                && r.permits(action.permission())),
            Diagnostic::access_denied()
        );
        // A grant covers one resource only. Dependencies must already be running.
        for r in ws.resources.values_mut() {
            if r.name != *id {
                r.placement.readonly = true;
            } else if r.placement.method == ControlMethod::Compose {
                r.placement.control["include_dependencies"] = json!(false);
            }
        }
    }
    if matches!(action, Op::Variables | Op::Runtime) {
        ensure!(
            !station.preview && profile == station.profile,
            Diagnostic::access_denied()
        );
        ensure!(
            !ws.get(&names[0])?.placement.remote,
            Diagnostic::access_denied()
        );
    }
    if action == Op::Placement {
        // Resolve bindings without probing endpoints or changing the saved selection.
        let resources = ws
            .resources
            .values()
            .map(|r| {
                json!({
                    "name":r.name, "scope":r.placement.scope, "binding":r.binding.is_some(),
                    "control":r.placement.method.published(r.placement.remote),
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
    if matches!(action, Op::Bind | Op::Profile)
        || (!observing && action == Op::Status && selection.profile != remembered)
    {
        selection.profile = remembered.into();
        station.store.save(selection)?;
        station.profile = profile.into();
    }
    if action == Op::Profile {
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
        && matches!(action, Op::Up | Op::Stop | Op::Restart | Op::Logs)
        && let Ok(r) = ws.get(name)
        && r.placement.remote
    {
        ensure!(
            !station.preview && r.permits_remote(base.doc, action.permission()),
            Diagnostic::operation_denied(action.as_ref()).at(name)
        );
        let result = base.operate_peer(r, action.permission(), log_offset)?;
        if action == Op::Logs {
            return Ok(result);
        }
        let mut report = Report::default();
        report.record(&r.name, Diagnostic::command_completed());
        return Ok(report.finish());
    }
    let peers = if !probe
        || peer.is_some()
        || station.preview
        || matches!(
            action,
            Op::Inspect | Op::Stop | Op::ForceStop | Op::Down | Op::Logs
        ) {
        PeerSnapshot::default()
    } else {
        let targets = if matches!(action, Op::Status | Op::Bind) {
            ws.resources.keys().cloned().collect()
        } else {
            let roots = if names.is_empty() {
                ws.resources
                    .values()
                    .filter(|r| {
                        !r.placement.readonly
                            && r.placement.method != ControlMethod::Command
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
        parallelism,
        env,
        station,
        public,
    };
    if action == Op::Runtime {
        let resource = ws.get(&names[0])?;
        ensure!(
            matches!(
                resource.placement.method,
                ControlMethod::Local | ControlMethod::Compose
            ),
            Diagnostic::access_denied()
        );
        return context.runtime(resource)?.details();
    }
    if action == Op::Variables {
        return context.variables(ws.get(&names[0])?, task);
    }
    if action == Op::Inspect {
        return context.publication(probe);
    }
    if matches!(action, Op::Bind | Op::Status) {
        let mut status = context.status(profile, probe, partial.is_some());
        if observing && startable.is_some() {
            for row in status["services"].as_array_mut().into_iter().flatten() {
                let r = ws.get(text(&row["name"]))?;
                let tasks = &r.placement.control["actions"];
                for task in row["actions"].as_array_mut().into_iter().flatten() {
                    task["operation"] = tasks[text(&task["id"])]["operation"].clone();
                }
            }
        }
        if let Some(send) = partial {
            context.health_updates(&mut status, send);
        }
        return Ok(status);
    }
    ensure!(!station.preview, Diagnostic::preview_read_only());
    context.run(action, names, task, log_offset)
}
